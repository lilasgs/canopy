import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:http/http.dart' as http;
import 'package:package_info_plus/package_info_plus.dart';

import '../canopy_config.dart';
import '../update_status.dart';
import 'updater_platform.dart';

/// [UpdaterPlatform] implementation for Android.
///
/// Combines a Dart-side HTTP check to the Canopy server with native-side
/// download, staging, and activation via [MethodChannel].
///
/// Flow:
/// 1. [checkUpdate] — Dart HTTP call to `/api/v1/check` → returns availability
/// 2. [update] — sends downloadUrl/hash/version to native side via MethodChannel
///    → native [PatchDownloader] downloads the `libapp.so`
///    → native [SnapshotManager] stages then activates it
/// 3. On next cold start → [CanopyInitProvider] detects active snapshot
///    → [CanopyFlutterActivity] loads it via `--aot-shared-library-name`
class AndroidUpdater implements UpdaterPlatform {
  AndroidUpdater(this._config);

  final CanopyConfig _config;
  final http.Client _httpClient = http.Client();

  static const MethodChannel _channel = MethodChannel('dev.canopy/updater');

  int? _currentPatch;
  UpdateCheckResult? _lastCheck;

  @override
  Future<void> init(CanopyConfig config) async {
    // Set up native callback handler
    _channel.setMethodCallHandler(_handleNativeCall);

    // Get current native state
    try {
      final result =
          await _channel.invokeMapMethod<String, dynamic>('getConfig');
      if (result != null) {
        final patchVersion = result['currentPatchVersion'] as String?;
        if (patchVersion != null) {
          _currentPatch = int.tryParse(patchVersion);
        }
      }
    } catch (_) {
      // Native side not available, continue without
    }
  }

  Future<dynamic> _handleNativeCall(MethodCall call) async {
    // Native → Dart callbacks (e.g. progress) are handled here
    return null;
  }

  @override
  Future<UpdateCheckResult> checkUpdate({String? channel}) async {
    try {
      final info = await PackageInfo.fromPlatform();
      final uri = Uri.parse(
        '${_config.baseUrl}/api/v1/check'
        '?app_id=${Uri.encodeComponent(_config.appId)}'
        '&channel=${Uri.encodeComponent(channel ?? _config.channel)}'
        '&platform=${_config.platform.name}'
        '&release_version=${Uri.encodeComponent(info.version)}'
        '&device_id=${Uri.encodeComponent(info.packageName)}'
        '&patch_number=${_currentPatch ?? 0}',
      );

      final response = await _httpClient.get(uri);
      if (response.statusCode != 200) {
        return UpdateCheckResult(
          status: UpdateStatus.error,
          error: 'Server returned ${response.statusCode}',
        );
      }

      final body = jsonDecode(response.body) as Map<String, dynamic>;
      final hasUpdate = body['patch_available'] as bool? ?? false;

      if (!hasUpdate) {
        _lastCheck = const UpdateCheckResult(status: UpdateStatus.upToDate);
        return _lastCheck!;
      }

      // Make download URL absolute
      final rawUrl = body['download_url'] as String?;
      final downloadUrl = rawUrl != null && !rawUrl.startsWith('http')
          ? '${_config.baseUrl}$rawUrl'
          : rawUrl;

      _lastCheck = UpdateCheckResult(
        status: UpdateStatus.updateAvailable,
        patchNumber: body['patch_number'] as int?,
        sizeBytes: body['size_bytes'] as int?,
        downloadUrl: downloadUrl,
        hash: body['hash'] as String?,
      );
      return _lastCheck!;
    } catch (e) {
      return UpdateCheckResult(
        status: UpdateStatus.error,
        error: e.toString(),
      );
    }
  }

  @override
  Future<int> update({
    String? channel,
    void Function(double progress)? onProgress,
  }) async {
    // If we haven't checked yet, check now
    if (_lastCheck == null || _lastCheck!.status != UpdateStatus.updateAvailable) {
      final check = await checkUpdate(channel: channel);
      if (check.status != UpdateStatus.updateAvailable) {
        throw StateError('No update available (status: ${check.status})');
      }
    }

    final downloadUrl = _lastCheck!.downloadUrl;
    if (downloadUrl == null) {
      throw StateError('Server did not provide a download URL');
    }

    final patchNumber = _lastCheck!.patchNumber ?? 0;

    // Set up progress handler from native side
    _channel.setMethodCallHandler((call) async {
      if (call.method == 'onProgress') {
        final progress = call.arguments as double;
        onProgress?.call(progress);
      }
      return null;
    });

    try {
      // Delegate download + staging + activation to native side
      final result = await _channel.invokeMapMethod<String, dynamic>(
        'update',
        <String, dynamic>{
          'downloadUrl': downloadUrl,
          'sha256': _lastCheck!.hash,
          'patchVersion': patchNumber.toString(),
          'engineVersion': 'unknown',
        },
      );

      if (result == null) {
        throw StateError('Native update returned null');
      }

      final success = result['success'] as bool? ?? false;
      if (!success) {
        throw StateError('Native update failed');
      }

      _currentPatch = patchNumber;
      _lastCheck = null;

      return patchNumber;
    } catch (e) {
      _lastCheck = null;
      rethrow;
    }
  }

  @override
  int? get currentPatch => _currentPatch;

  @override
  void reportBootSuccess() {
    try {
      _channel.invokeMethod<void>('reportBootSuccess');
    } catch (_) {
      // Ignore if native side not available
    }
  }

  @override
  void dispose() {
    _channel.setMethodCallHandler(null);
    _httpClient.close();
  }
}
