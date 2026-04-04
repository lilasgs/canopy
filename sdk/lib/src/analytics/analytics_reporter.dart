import 'dart:convert';
import 'dart:io' show Platform;

import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:flutter/services.dart';
import 'package:http/http.dart' as http;
import 'package:package_info_plus/package_info_plus.dart';

import '../canopy_config.dart';

/// Reports device events to the Canopy server for analytics tracking.
///
/// Events reported:
/// - `boot_success` — app booted successfully with a patch
/// - `update_applied` — a patch was downloaded and staged
/// - `update_failed` — patch download/staging failed
/// - `app_open` — app was opened
/// - `patch_downloaded` — patch binary was downloaded (before apply)
/// - `patch_rollback` — automatic rollback triggered by boot tracker
class AnalyticsReporter {
  AnalyticsReporter._();
  static final instance = AnalyticsReporter._();

  final http.Client _client = http.Client();
  CanopyConfig? _config;
  String? _deviceId;
  String? _releaseVersion;
  String? _arch;
  String? _osVersion;
  String? _deviceModel;

  /// Initialize with config. Call once after SDK init.
  Future<void> init(CanopyConfig config) async {
    _config = config;
    try {
      final info = await PackageInfo.fromPlatform();
      _releaseVersion = info.version;
      _deviceId = info.packageName;
    } catch (_) {
      _releaseVersion = 'unknown';
      _deviceId = 'unknown';
    }

    await _collectDeviceInfo();
  }

  Future<void> _collectDeviceInfo() async {
    if (kIsWeb) {
      _deviceId = 'web-${_config?.appId ?? "unknown"}';
      _arch = 'web';
      _osVersion = 'web';
      _deviceModel = 'browser';
      return;
    }

    try {
      _osVersion = '${Platform.operatingSystem} ${Platform.operatingSystemVersion}';

      if (Platform.isAndroid) {
        // Use the existing Canopy MethodChannel to get device ABI
        try {
          const channel = MethodChannel('dev.canopy/updater');
          final config = await channel.invokeMapMethod<String, dynamic>('getConfig');
          if (config != null) {
            _arch = config['deviceAbi'] as String? ?? 'arm64-v8a';
          }
        } catch (_) {
          _arch = 'arm64-v8a';
        }
        _deviceModel = 'Android';
        _osVersion = 'Android ${Platform.operatingSystemVersion}';
      } else if (Platform.isIOS) {
        _arch = 'arm64';
        _deviceModel = 'iPhone';
        _osVersion = 'iOS ${Platform.operatingSystemVersion}';
      } else if (Platform.isMacOS) {
        _arch = 'arm64';
        _deviceModel = 'Mac';
        _osVersion = 'macOS ${Platform.operatingSystemVersion}';
      } else if (Platform.isLinux) {
        _arch = 'x86_64';
        _deviceModel = 'Linux';
      } else if (Platform.isWindows) {
        _arch = 'x86_64';
        _deviceModel = 'Windows';
      } else {
        _arch = 'unknown';
        _deviceModel = 'unknown';
      }
    } catch (_) {
      _arch ??= 'unknown';
      _osVersion ??= 'unknown';
      _deviceModel ??= 'unknown';
    }
  }

  /// Report a successful boot.
  void reportBootSuccess(int? patchNumber) {
    _send('boot_success', patchNumber);
  }

  /// Report that a patch was applied.
  void reportUpdateApplied(int patchNumber) {
    _send('update_applied', patchNumber);
  }

  /// Report that a patch update failed.
  void reportUpdateFailed(int? patchNumber, String error) {
    _send('update_failed', patchNumber, metadata: {'error': error});
  }

  /// Report that the app was opened.
  void reportAppOpen(int? patchNumber) {
    _send('app_open', patchNumber);
  }

  /// Report that a patch was downloaded (before apply).
  void reportPatchDownloaded(int patchNumber) {
    _send('patch_downloaded', patchNumber);
  }

  /// Report that a patch was rolled back due to boot failures.
  void reportPatchRollback(int patchNumber) {
    _send('patch_rollback', patchNumber);
  }

  /// Fire and forget — don't block the app for analytics.
  void _send(String eventType, int? patchNumber,
      {Map<String, dynamic>? metadata}) {
    if (_config == null) return;

    final body = jsonEncode({
      'app_id': _config!.appId,
      'device_id': _deviceId ?? 'unknown',
      'platform': _config!.platform.name,
      'release_version': _releaseVersion ?? 'unknown',
      'patch_number': patchNumber,
      'event_type': eventType,
      'arch': _arch ?? '',
      'os_version': _osVersion ?? '',
      'device_model': _deviceModel ?? '',
      'flutter_engine': _config!.channel,
      if (metadata != null) 'metadata': metadata,
    });

    // Fire and forget
    _client
        .post(
          Uri.parse('${_config!.baseUrl}/api/v1/analytics'),
          headers: {'Content-Type': 'application/json'},
          body: body,
        )
        .catchError((_) => http.Response('', 500)); // Silently ignore failures
  }

  void dispose() {
    _client.close();
  }
}
