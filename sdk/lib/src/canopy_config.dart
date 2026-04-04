import 'dart:io' show Platform;

import 'package:flutter/foundation.dart' show kIsWeb;

/// Holds the configuration used to initialise [CanopyUpdater].
class CanopyConfig {
  CanopyConfig({
    required this.serverUrl,
    required this.appId,
    this.publicKey,
    this.channel = 'stable',
    this.autoCheck = true,
  }) : platform = _detectPlatform();

  /// URL of the Canopy server (e.g. `https://canopy.example.com`).
  final String serverUrl;

  /// Unique application identifier registered on the Canopy server.
  final String appId;

  /// Optional Ed25519 public key (hex-encoded) used to verify patch signatures.
  final String? publicKey;

  /// The release channel to track (default: `stable`).
  final String channel;

  /// Whether to automatically check for updates on init.
  final bool autoCheck;

  /// The platform this SDK is running on.
  final CanopyPlatform platform;

  /// Normalised server URL with trailing slash removed.
  String get baseUrl {
    final url = serverUrl.endsWith('/') ? serverUrl.substring(0, serverUrl.length - 1) : serverUrl;
    return url;
  }

  static CanopyPlatform _detectPlatform() {
    if (kIsWeb) return CanopyPlatform.web;
    if (Platform.isAndroid) return CanopyPlatform.android;
    if (Platform.isIOS) return CanopyPlatform.ios;
    if (Platform.isMacOS) return CanopyPlatform.macos;
    if (Platform.isWindows) return CanopyPlatform.windows;
    if (Platform.isLinux) return CanopyPlatform.linux;
    return CanopyPlatform.unknown;
  }
}

/// Platforms supported by the Canopy SDK.
enum CanopyPlatform {
  android,
  ios,
  macos,
  windows,
  linux,
  web,
  unknown;

  /// Whether this platform uses the native FFI updater.
  bool get isNative => switch (this) {
    android || ios || macos || windows || linux => true,
    _ => false,
  };
}
