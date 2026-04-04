import 'dart:io' show Platform;

import 'package:flutter/foundation.dart' show kIsWeb;

import '../canopy_config.dart';
import '../update_status.dart';
import 'android_updater.dart';
import 'http_updater.dart';
import 'native_updater.dart';

// Conditional import: loads web_updater.dart only when dart:js_interop exists,
// otherwise loads the stub that falls back to HttpUpdater.
import 'updater_stub.dart'
    if (dart.library.js_interop) 'web_updater.dart' as web_impl;

/// Abstract interface for the platform-specific update engine.
abstract class UpdaterPlatform {
  /// Creates the appropriate [UpdaterPlatform] for the current runtime.
  factory UpdaterPlatform.create(CanopyConfig config) {
    if (kIsWeb) {
      return web_impl.createWebUpdater(config);
    }

    // Android: use native download/staging via MethodChannel
    if (Platform.isAndroid) {
      return AndroidUpdater(config);
    }

    if (config.platform.isNative) {
      try {
        return NativeUpdater(config);
      } catch (_) {
        return HttpUpdater(config);
      }
    }
    return HttpUpdater(config);
  }

  Future<void> init(CanopyConfig config);
  Future<UpdateCheckResult> checkUpdate({String? channel});
  Future<int> update({
    String? channel,
    void Function(double progress)? onProgress,
  });
  int? get currentPatch;
  void reportBootSuccess();
  void dispose();
}

/// The result of a check-update call.
class UpdateCheckResult {
  const UpdateCheckResult({
    required this.status,
    this.patchNumber,
    this.sizeBytes,
    this.downloadUrl,
    this.hash,
    this.signature,
    this.error,
  });

  final UpdateStatus status;
  final int? patchNumber;
  final int? sizeBytes;
  final String? downloadUrl;
  final String? hash;
  final String? signature;
  final String? error;
}
