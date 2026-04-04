import 'dart:convert';
import 'dart:typed_data';

import 'package:dart_eval/dart_eval.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_eval/flutter_eval.dart';
import 'package:http/http.dart' as http;
import 'package:package_info_plus/package_info_plus.dart';

import '../analytics/analytics_reporter.dart';
import '../canopy_config.dart';
import '../crypto/verifier.dart';
import '../state/boot_tracker.dart';
import '../storage/patch_storage.dart';
import '../update_status.dart';
import 'updater_platform.dart';

/// iOS [UpdaterPlatform] that uses dart_eval to interpret downloaded
/// Dart bytecode (.evc) at runtime.
///
/// On iOS, Apple's W^X policy prevents loading downloaded native code.
/// Instead, we download compiled dart_eval bytecode and interpret it
/// using the bundled dart_eval VM. This is compliant with Apple's
/// guideline 3.3.2 (interpreted code with a bundled interpreter).
class IosUpdater implements UpdaterPlatform {
  IosUpdater(this._config);

  final CanopyConfig _config;
  final http.Client _client = http.Client();

  int? _currentPatch;
  UpdateCheckResult? _lastCheck;

  /// The loaded dart_eval runtime, if a patch has been loaded.
  Runtime? _runtime;

  /// Cached .evc bytecode bytes for the active patch.
  Uint8List? _activePatchBytes;

  @override
  Future<void> init(CanopyConfig config) async {
    _currentPatch = await BootTracker.instance.getActivePatch();

    // Check for boot failure rollback
    final isBad = await BootTracker.instance.recordBoot();
    if (isBad && _currentPatch != null) {
      final rolledBackPatch = _currentPatch!;
      await PatchStorage.instance.delete(_currentPatch!);
      await BootTracker.instance.markPatchBad();
      _currentPatch = null;
      _runtime = null;
      _activePatchBytes = null;
      AnalyticsReporter.instance.reportPatchRollback(rolledBackPatch);
      return;
    }

    // Load existing patch if available
    if (_currentPatch != null) {
      await _loadPatchRuntime(_currentPatch!);
    }
  }

  @override
  Future<UpdateCheckResult> checkUpdate({String? channel}) async {
    try {
      final info = await PackageInfo.fromPlatform();
      final uri = Uri.parse(
        '${_config.baseUrl}/api/v1/check'
        '?app_id=${Uri.encodeComponent(_config.appId)}'
        '&channel=${Uri.encodeComponent(channel ?? _config.channel)}'
        '&platform=ios'
        '&release_version=${Uri.encodeComponent(info.version)}'
        '&device_id=${Uri.encodeComponent(info.packageName)}'
        '&patch_number=${_currentPatch ?? 0}',
      );

      final response = await _client.get(uri);
      if (response.statusCode != 200) {
        return _lastCheck = const UpdateCheckResult(status: UpdateStatus.error, error: 'Server error');
      }

      final json = jsonDecode(response.body) as Map<String, dynamic>;
      final available = json['patch_available'] == true;

      if (!available) {
        return _lastCheck = const UpdateCheckResult(status: UpdateStatus.upToDate);
      }

      var downloadUrl = json['download_url'] as String? ?? '';
      if (downloadUrl.startsWith('/')) {
        downloadUrl = '${_config.baseUrl}$downloadUrl';
      }

      return _lastCheck = UpdateCheckResult(
        status: UpdateStatus.updateAvailable,
        patchNumber: json['patch_number'] as int?,
        sizeBytes: json['size_bytes'] as int?,
        downloadUrl: downloadUrl,
        hash: json['hash'] as String?,
        signature: json['signature'] as String?,
      );
    } catch (e) {
      return _lastCheck = UpdateCheckResult(status: UpdateStatus.error, error: e.toString());
    }
  }

  @override
  Future<int> update({
    String? channel,
    void Function(double progress)? onProgress,
  }) async {
    if (_lastCheck == null || _lastCheck!.status != UpdateStatus.updateAvailable) {
      _lastCheck = await checkUpdate(channel: channel);
    }

    if (_lastCheck!.status != UpdateStatus.updateAvailable) {
      throw StateError('No update available');
    }

    final check = _lastCheck!;
    final patchNumber = check.patchNumber!;

    // Download the .evc bytecode
    final data = await _download(check.downloadUrl!, onProgress);

    // Verify hash
    if (check.hash != null) {
      PatchVerifier.verifySha256(data, check.hash!);
    }

    // Verify signature
    if (check.signature != null && _config.publicKey != null) {
      PatchVerifier.verifyEd25519(
        data: data,
        signatureHex: check.signature!,
        publicKeyHex: _config.publicKey!,
      );
    }

    // Store patch
    await PatchStorage.instance.save(patchNumber, data);
    await BootTracker.instance.setActivePatch(patchNumber);
    _currentPatch = patchNumber;

    // Load the runtime immediately
    await _loadPatchRuntime(patchNumber);

    // Cleanup old patches
    await PatchStorage.instance.cleanup(keepPatch: patchNumber);

    return patchNumber;
  }

  @override
  int? get currentPatch => _currentPatch;

  @override
  void reportBootSuccess() {
    BootTracker.instance.reportBootSuccess();
  }

  @override
  void dispose() {
    _client.close();
    _runtime = null;
    _activePatchBytes = null;
  }

  // ---------------------------------------------------------------------------
  // iOS-specific: dart_eval runtime
  // ---------------------------------------------------------------------------

  /// Returns true if a patch runtime is loaded and ready.
  bool get hasPatchRuntime => _runtime != null;

  /// Executes a function from the loaded patch and returns the result.
  ///
  /// [library] is the dart_eval library URI (e.g., 'package:myapp/screens/home.dart').
  /// [function] is the function name with trailing dot for constructors (e.g., 'MyWidget.').
  Widget? loadPatchWidget(String library, String function) {
    if (_runtime == null) return null;

    try {
      final result = _runtime!.executeLib(library, function);
      if (result is $Value) {
        final value = result.$value;
        if (value is Widget) return value;
      }
      return null;
    } catch (_) {
      return null;
    }
  }

  /// Checks if the loaded patch contains an override for the given [id].
  bool hasOverride(String id) {
    if (_runtime == null || _activePatchBytes == null) return false;
    // The override is registered via @RuntimeOverride('#id') annotation
    // in the .evc bytecode. We check by attempting to execute it.
    try {
      final result = _runtime!.executeLib(
        'package:canopy_patch/overrides.dart',
        'getOverride',
        [$String(id)],
      );
      return result != null && result.$value != null;
    } catch (_) {
      return false;
    }
  }

  // ---------------------------------------------------------------------------
  // Private helpers
  // ---------------------------------------------------------------------------

  Future<void> _loadPatchRuntime(int patchNumber) async {
    try {
      final data = await PatchStorage.instance.load(patchNumber);
      if (data == null) return;

      _activePatchBytes = data;
      final program = EvcBytecode.read(data.buffer.asByteData());
      _runtime = Runtime.ofProgram(program);

      // Register Flutter eval plugins
      _runtime!.addPlugin(flutterEvalPlugin);
    } catch (e) {
      // If the patch can't be loaded, fall back to native code
      _runtime = null;
      _activePatchBytes = null;
    }
  }

  Future<Uint8List> _download(String url, void Function(double)? onProgress) async {
    final request = http.Request('GET', Uri.parse(url));
    final response = await _client.send(request);

    final contentLength = response.contentLength ?? 0;
    final bytes = <int>[];
    var received = 0;

    await for (final chunk in response.stream) {
      bytes.addAll(chunk);
      received += chunk.length;
      if (contentLength > 0 && onProgress != null) {
        onProgress(received / contentLength);
      }
    }

    return Uint8List.fromList(bytes);
  }
}

/// Global accessor for the iOS updater instance.
/// Used by [CanopyPatch] widget to check for overrides.
IosUpdater? _iosUpdaterInstance;

/// Sets the global iOS updater reference.
void setIosUpdaterInstance(IosUpdater updater) {
  _iosUpdaterInstance = updater;
}

/// Gets the global iOS updater reference.
IosUpdater? getIosUpdaterInstance() => _iosUpdaterInstance;
