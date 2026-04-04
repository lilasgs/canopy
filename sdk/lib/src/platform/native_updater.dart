import 'dart:ffi';
import 'dart:io' show Platform;

import 'package:ffi/ffi.dart';

import '../canopy_config.dart';
import '../update_status.dart';
import 'updater_platform.dart';

// ---------------------------------------------------------------------------
// C function typedefs (Rust exports with `extern "C"`)
// ---------------------------------------------------------------------------

/// `CanopyHandle* canopy_init(const char* server_url, const char* app_id, const char* channel, const char* public_key)`
typedef _CanopyInitC = Pointer<Void> Function(
  Pointer<Utf8> serverUrl,
  Pointer<Utf8> appId,
  Pointer<Utf8> channel,
  Pointer<Utf8> publicKey,
);
typedef _CanopyInitDart = Pointer<Void> Function(
  Pointer<Utf8> serverUrl,
  Pointer<Utf8> appId,
  Pointer<Utf8> channel,
  Pointer<Utf8> publicKey,
);

/// `int32_t canopy_check_update(CanopyHandle* handle, const char* channel, CanopyUpdateInfo* out)`
typedef _CanopyCheckUpdateC = Int32 Function(
  Pointer<Void> handle,
  Pointer<Utf8> channel,
  Pointer<_CanopyUpdateInfo> out,
);
typedef _CanopyCheckUpdateDart = int Function(
  Pointer<Void> handle,
  Pointer<Utf8> channel,
  Pointer<_CanopyUpdateInfo> out,
);

/// `int32_t canopy_update(CanopyHandle* handle, const char* channel, void (*progress_cb)(double))`
typedef _CanopyUpdateC = Int32 Function(
  Pointer<Void> handle,
  Pointer<Utf8> channel,
  Pointer<NativeFunction<Void Function(Double)>> progressCb,
);
typedef _CanopyUpdateDart = int Function(
  Pointer<Void> handle,
  Pointer<Utf8> channel,
  Pointer<NativeFunction<Void Function(Double)>> progressCb,
);

/// `int32_t canopy_current_patch(CanopyHandle* handle)`
typedef _CanopyCurrentPatchC = Int32 Function(Pointer<Void> handle);
typedef _CanopyCurrentPatchDart = int Function(Pointer<Void> handle);

/// `void canopy_report_boot_success(CanopyHandle* handle)`
typedef _CanopyReportBootSuccessC = Void Function(Pointer<Void> handle);
typedef _CanopyReportBootSuccessDart = void Function(Pointer<Void> handle);

/// `void canopy_destroy(CanopyHandle* handle)`
typedef _CanopyDestroyC = Void Function(Pointer<Void> handle);
typedef _CanopyDestroyDart = void Function(Pointer<Void> handle);

// ---------------------------------------------------------------------------
// C struct mirrored in Dart
// ---------------------------------------------------------------------------

/// Mirrors the C `CanopyUpdateInfo` struct returned by `canopy_check_update`.
final class _CanopyUpdateInfo extends Struct {
  /// 0 = up-to-date, 1 = update available, -1 = error
  @Int32()
  external int status;

  @Int32()
  external int patchNumber;

  @Int64()
  external int sizeBytes;

  /// Pointer to a NUL-terminated URL string (owned by native side).
  external Pointer<Utf8> downloadUrl;

  /// Pointer to hex-encoded hash string.
  external Pointer<Utf8> hash;

  /// Pointer to hex-encoded signature string.
  external Pointer<Utf8> signature;
}

// ---------------------------------------------------------------------------
// Progress callback trampoline
// ---------------------------------------------------------------------------

/// Static callback so it can be passed as a native function pointer.
void _onProgressTrampoline(double progress) {
  NativeUpdater._activeProgressCallback?.call(progress);
}

// ---------------------------------------------------------------------------
// NativeUpdater
// ---------------------------------------------------------------------------

/// [UpdaterPlatform] implementation that calls into the Rust `libcanopy`
/// shared library via `dart:ffi`.
class NativeUpdater implements UpdaterPlatform {
  NativeUpdater(CanopyConfig config) : _config = config {
    _lib = _openLibrary();
    _lookupFunctions();
  }

  final CanopyConfig _config;
  late final DynamicLibrary _lib;

  Pointer<Void> _handle = nullptr;

  // Resolved native functions.
  late final _CanopyInitDart _nativeInit;
  late final _CanopyCheckUpdateDart _nativeCheckUpdate;
  late final _CanopyUpdateDart _nativeUpdate;
  late final _CanopyCurrentPatchDart _nativeCurrentPatch;
  late final _CanopyReportBootSuccessDart _nativeReportBootSuccess;
  late final _CanopyDestroyDart _nativeDestroy;

  /// Temporarily stored so the static trampoline can forward calls.
  static void Function(double)? _activeProgressCallback;

  // ---- Library loading ----

  static DynamicLibrary _openLibrary() {
    if (Platform.isAndroid || Platform.isLinux) {
      return DynamicLibrary.open('libcanopy.so');
    }
    if (Platform.isIOS || Platform.isMacOS) {
      return DynamicLibrary.open('libcanopy.dylib');
    }
    if (Platform.isWindows) {
      return DynamicLibrary.open('canopy.dll');
    }
    throw UnsupportedError(
      'Canopy native updater is not supported on ${Platform.operatingSystem}',
    );
  }

  void _lookupFunctions() {
    _nativeInit = _lib
        .lookupFunction<_CanopyInitC, _CanopyInitDart>('canopy_init');
    _nativeCheckUpdate = _lib
        .lookupFunction<_CanopyCheckUpdateC, _CanopyCheckUpdateDart>('canopy_check_update');
    _nativeUpdate = _lib
        .lookupFunction<_CanopyUpdateC, _CanopyUpdateDart>('canopy_update');
    _nativeCurrentPatch = _lib
        .lookupFunction<_CanopyCurrentPatchC, _CanopyCurrentPatchDart>('canopy_current_patch');
    _nativeReportBootSuccess = _lib
        .lookupFunction<_CanopyReportBootSuccessC, _CanopyReportBootSuccessDart>(
      'canopy_report_boot_success',
    );
    _nativeDestroy = _lib
        .lookupFunction<_CanopyDestroyC, _CanopyDestroyDart>('canopy_destroy');
  }

  // ---- UpdaterPlatform interface ----

  @override
  Future<void> init(CanopyConfig config) async {
    final serverUrl = config.baseUrl.toNativeUtf8();
    final appId = config.appId.toNativeUtf8();
    final channel = config.channel.toNativeUtf8();
    final publicKey = (config.publicKey ?? '').toNativeUtf8();

    _handle = _nativeInit(serverUrl, appId, channel, publicKey);

    calloc.free(serverUrl);
    calloc.free(appId);
    calloc.free(channel);
    calloc.free(publicKey);

    if (_handle == nullptr) {
      throw StateError('canopy_init returned null handle');
    }
  }

  @override
  Future<UpdateCheckResult> checkUpdate({String? channel}) async {
    final ch = (channel ?? _config.channel).toNativeUtf8();
    final info = calloc<_CanopyUpdateInfo>();

    try {
      final rc = _nativeCheckUpdate(_handle, ch, info);
      if (rc != 0) {
        return UpdateCheckResult(
          status: UpdateStatus.error,
          error: 'canopy_check_update returned error code $rc',
        );
      }

      final ref = info.ref;
      switch (ref.status) {
        case 0:
          return const UpdateCheckResult(status: UpdateStatus.upToDate);
        case 1:
          return UpdateCheckResult(
            status: UpdateStatus.updateAvailable,
            patchNumber: ref.patchNumber,
            sizeBytes: ref.sizeBytes,
            downloadUrl: ref.downloadUrl != nullptr ? ref.downloadUrl.toDartString() : null,
            hash: ref.hash != nullptr ? ref.hash.toDartString() : null,
            signature: ref.signature != nullptr ? ref.signature.toDartString() : null,
          );
        default:
          return const UpdateCheckResult(
            status: UpdateStatus.error,
            error: 'Unknown status from native layer',
          );
      }
    } finally {
      calloc.free(ch);
      calloc.free(info);
    }
  }

  @override
  Future<int> update({
    String? channel,
    void Function(double progress)? onProgress,
  }) async {
    final ch = (channel ?? _config.channel).toNativeUtf8();

    _activeProgressCallback = onProgress;
    final callbackPointer = onProgress != null
        ? Pointer.fromFunction<Void Function(Double)>(_onProgressTrampoline)
        : nullptr.cast<NativeFunction<Void Function(Double)>>();

    try {
      final patchNumber = _nativeUpdate(_handle, ch, callbackPointer);
      if (patchNumber < 0) {
        throw StateError('canopy_update failed with code $patchNumber');
      }
      return patchNumber;
    } finally {
      _activeProgressCallback = null;
      calloc.free(ch);
    }
  }

  @override
  int? get currentPatch {
    if (_handle == nullptr) return null;
    final patch = _nativeCurrentPatch(_handle);
    return patch <= 0 ? null : patch;
  }

  @override
  void reportBootSuccess() {
    if (_handle != nullptr) {
      _nativeReportBootSuccess(_handle);
    }
  }

  @override
  void dispose() {
    if (_handle != nullptr) {
      _nativeDestroy(_handle);
      _handle = nullptr;
    }
  }
}
