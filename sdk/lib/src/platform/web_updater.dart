import 'dart:convert';
import 'dart:js_interop';

import 'package:http/http.dart' as http;
import 'package:web/web.dart' as web;

import '../canopy_config.dart';
import '../update_status.dart';
import 'updater_platform.dart';

/// [UpdaterPlatform] implementation for Flutter web.
///
/// On the web there is no filesystem to stage patches into. Instead, the
/// strategy is:
///
/// 1. Check the Canopy server for a new patch via HTTP.
/// 2. If an update is available, set a flag in `localStorage` and trigger a
///    page reload so the browser fetches the updated `main.dart.js` (or the
///    Service Worker picks up the new assets).
///
/// This assumes that the Canopy server rewrites / serves the correct
/// `main.dart.js` for each patch version, or that a Service Worker is
/// configured to fetch the latest version on activation.
class WebUpdater implements UpdaterPlatform {
  WebUpdater(this._config);

  final CanopyConfig _config;
  final http.Client _client = http.Client();

  static const _patchKey = 'canopy_current_patch';
  static const _pendingKey = 'canopy_pending_patch';

  int? _currentPatch;

  @override
  Future<void> init(CanopyConfig config) async {
    final stored = web.window.localStorage.getItem(_patchKey);
    _currentPatch = stored != null ? int.tryParse(stored) : null;

    // If we just reloaded after staging an update, clear the pending flag.
    final pending = web.window.localStorage.getItem(_pendingKey);
    if (pending != null) {
      web.window.localStorage.setItem(_patchKey, pending);
      web.window.localStorage.removeItem(_pendingKey);
      _currentPatch = int.tryParse(pending);
    }
  }

  @override
  Future<UpdateCheckResult> checkUpdate({String? channel}) async {
    try {
      final uri = Uri.parse(
        '${_config.baseUrl}/api/v1/check'
        '?app_id=${Uri.encodeComponent(_config.appId)}'
        '&channel=${Uri.encodeComponent(channel ?? _config.channel)}'
        '&platform=web'
        '&current_patch=${_currentPatch ?? 0}',
      );

      final response = await _client.get(uri);
      if (response.statusCode != 200) {
        return UpdateCheckResult(
          status: UpdateStatus.error,
          error: 'Server returned ${response.statusCode}',
        );
      }

      final body = jsonDecode(response.body) as Map<String, dynamic>;
      final hasUpdate = body['update_available'] as bool? ?? false;

      if (!hasUpdate) {
        return const UpdateCheckResult(status: UpdateStatus.upToDate);
      }

      return UpdateCheckResult(
        status: UpdateStatus.updateAvailable,
        patchNumber: body['patch_number'] as int?,
        sizeBytes: body['size_bytes'] as int?,
        downloadUrl: body['download_url'] as String?,
        hash: body['hash'] as String?,
        signature: body['signature'] as String?,
      );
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
    final check = await checkUpdate(channel: channel);
    if (check.status != UpdateStatus.updateAvailable) {
      throw StateError('No update available (status: ${check.status})');
    }

    final patchNumber = check.patchNumber!;

    // Signal progress as immediate (no file to download for web -- the
    // browser fetches the new assets on reload).
    onProgress?.call(1.0);

    // Store the pending patch so we know what version to expect after reload.
    web.window.localStorage.setItem(_pendingKey, patchNumber.toString());

    // Ask the Service Worker to update (if registered), then reload the page.
    _triggerServiceWorkerUpdate();
    web.window.location.reload();

    // The reload will kill this isolate, so we won't actually return. But the
    // signature requires it, so:
    return patchNumber;
  }

  /// Tells the active Service Worker (if any) to check for new content.
  void _triggerServiceWorkerUpdate() {
    try {
      final sw = web.window.navigator.serviceWorker;
      // ignore: unnecessary_null_comparison
      if (sw != null) {
        sw.ready.toDart.then((registration) {
          registration.update();
        });
      }
    } catch (_) {
      // Service Worker API may not be available.
    }
  }

  @override
  int? get currentPatch => _currentPatch;

  @override
  void reportBootSuccess() {
    // On web, boot tracking is not critical because there's no rollback
    // mechanism -- the server always serves the latest assets.
  }

  @override
  void dispose() {
    _client.close();
  }
}

/// Factory function used by the conditional import in updater_platform.dart.
UpdaterPlatform createWebUpdater(CanopyConfig config) => WebUpdater(config);
