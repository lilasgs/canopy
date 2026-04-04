import 'dart:convert';
import 'dart:typed_data';

import 'package:http/http.dart' as http;
import 'package:package_info_plus/package_info_plus.dart';

import '../analytics/analytics_reporter.dart';
import '../canopy_config.dart';
import '../crypto/verifier.dart';
import '../state/boot_tracker.dart';
import '../storage/patch_storage.dart';
import '../update_status.dart';
import 'updater_platform.dart';

/// Pure-Dart [UpdaterPlatform] that talks to the Canopy server over HTTP.
///
/// This is used as:
/// - A fallback when the native Rust library cannot be loaded.
/// - The **primary** implementation on platforms where FFI is not available.
///
/// It stores downloaded patches via [PatchStorage] and tracks boot health via
/// [BootTracker].
class HttpUpdater implements UpdaterPlatform {
  HttpUpdater(this._config);

  final CanopyConfig _config;
  final http.Client _client = http.Client();

  int? _currentPatch;

  @override
  Future<void> init(CanopyConfig config) async {
    _currentPatch = await BootTracker.instance.getActivePatch();

    // If the boot tracker detects too many failed boots, roll back.
    final isBad = await BootTracker.instance.recordBoot();
    if (isBad && _currentPatch != null) {
      final rolledBackPatch = _currentPatch!;
      await PatchStorage.instance.delete(_currentPatch!);
      await BootTracker.instance.markPatchBad();
      _currentPatch = null;
      AnalyticsReporter.instance.reportPatchRollback(rolledBackPatch);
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
        '&platform=${_config.platform.name}'
        '&release_version=${Uri.encodeComponent(info.version)}'
        '&device_id=${Uri.encodeComponent(info.packageName)}'
        '&patch_number=${_currentPatch ?? 0}',
      );

      final response = await _client.get(uri);
      if (response.statusCode != 200) {
        return UpdateCheckResult(
          status: UpdateStatus.error,
          error: 'Server returned ${response.statusCode}',
        );
      }

      final body = jsonDecode(response.body) as Map<String, dynamic>;
      final hasUpdate = body['patch_available'] as bool? ?? false;

      if (!hasUpdate) {
        return const UpdateCheckResult(status: UpdateStatus.upToDate);
      }

      // download_url from server is relative, make it absolute
      final rawUrl = body['download_url'] as String?;
      final downloadUrl = rawUrl != null && !rawUrl.startsWith('http')
          ? '${_config.baseUrl}$rawUrl'
          : rawUrl;

      return UpdateCheckResult(
        status: UpdateStatus.updateAvailable,
        patchNumber: body['patch_number'] as int?,
        sizeBytes: body['size_bytes'] as int?,
        downloadUrl: downloadUrl,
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
    // 1. Check what's available.
    final check = await checkUpdate(channel: channel);
    if (check.status != UpdateStatus.updateAvailable) {
      throw StateError('No update available (status: ${check.status})');
    }

    final downloadUrl = check.downloadUrl;
    if (downloadUrl == null) {
      throw StateError('Server did not provide a download URL');
    }

    // 2. Download the patch artifact with progress tracking.
    final patchData = await _download(downloadUrl, onProgress);

    // 3. Verify SHA-256 hash.
    if (check.hash != null) {
      final valid = PatchVerifier.verifySha256(patchData, check.hash!);
      if (!valid) {
        throw StateError('SHA-256 hash mismatch for patch ${check.patchNumber}');
      }
    }

    // 4. Verify Ed25519 signature (if public key configured).
    if (_config.publicKey != null && check.signature != null) {
      final valid = PatchVerifier.verifyEd25519(
        data: patchData,
        signatureHex: check.signature!,
        publicKeyHex: _config.publicKey!,
      );
      if (!valid) {
        throw StateError('Ed25519 signature verification failed for patch ${check.patchNumber}');
      }
    }

    // 5. Persist to disk.
    final patchNumber = check.patchNumber!;
    await PatchStorage.instance.save(patchNumber, patchData);

    // 6. Update boot tracker.
    await BootTracker.instance.setActivePatch(patchNumber);
    _currentPatch = patchNumber;

    // 7. Clean up old patches.
    await PatchStorage.instance.cleanup(keepPatch: patchNumber);

    return patchNumber;
  }

  /// Downloads a file from [url] with optional [onProgress] callback.
  Future<Uint8List> _download(
    String url,
    void Function(double)? onProgress,
  ) async {
    final request = http.Request('GET', Uri.parse(url));
    final response = await _client.send(request);

    if (response.statusCode != 200) {
      throw StateError('Download failed with status ${response.statusCode}');
    }

    final totalBytes = response.contentLength ?? -1;
    final chunks = <List<int>>[];
    int received = 0;

    await for (final chunk in response.stream) {
      chunks.add(chunk);
      received += chunk.length;
      if (onProgress != null && totalBytes > 0) {
        onProgress(received / totalBytes);
      }
    }

    final builder = BytesBuilder(copy: false);
    for (final chunk in chunks) {
      builder.add(chunk);
    }
    return builder.takeBytes();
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
  }
}
