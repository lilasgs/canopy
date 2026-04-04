import 'package:flutter_test/flutter_test.dart';

import 'package:canopy/src/canopy_config.dart';

void main() {
  group('CanopyConfig construction', () {
    test('stores required fields', () {
      final config = CanopyConfig(
        serverUrl: 'https://canopy.example.com',
        appId: 'app-123',
      );
      expect(config.serverUrl, equals('https://canopy.example.com'));
      expect(config.appId, equals('app-123'));
    });

    test('defaults channel to stable', () {
      final config = CanopyConfig(
        serverUrl: 'https://canopy.example.com',
        appId: 'app-123',
      );
      expect(config.channel, equals('stable'));
    });

    test('defaults autoCheck to true', () {
      final config = CanopyConfig(
        serverUrl: 'https://canopy.example.com',
        appId: 'app-123',
      );
      expect(config.autoCheck, isTrue);
    });

    test('allows overriding channel and autoCheck', () {
      final config = CanopyConfig(
        serverUrl: 'https://canopy.example.com',
        appId: 'app-123',
        channel: 'beta',
        autoCheck: false,
      );
      expect(config.channel, equals('beta'));
      expect(config.autoCheck, isFalse);
    });

    test('accepts optional publicKey', () {
      final config = CanopyConfig(
        serverUrl: 'https://canopy.example.com',
        appId: 'app-123',
        publicKey: 'deadbeef',
      );
      expect(config.publicKey, equals('deadbeef'));
    });

    test('publicKey defaults to null', () {
      final config = CanopyConfig(
        serverUrl: 'https://canopy.example.com',
        appId: 'app-123',
      );
      expect(config.publicKey, isNull);
    });
  });

  group('CanopyConfig baseUrl', () {
    test('strips trailing slash', () {
      final config = CanopyConfig(
        serverUrl: 'https://canopy.example.com/',
        appId: 'app-123',
      );
      expect(config.baseUrl, equals('https://canopy.example.com'));
    });

    test('leaves URL without trailing slash unchanged', () {
      final config = CanopyConfig(
        serverUrl: 'https://canopy.example.com',
        appId: 'app-123',
      );
      expect(config.baseUrl, equals('https://canopy.example.com'));
    });
  });

  group('CanopyPlatform', () {
    test('isNative returns true for mobile and desktop', () {
      expect(CanopyPlatform.android.isNative, isTrue);
      expect(CanopyPlatform.ios.isNative, isTrue);
      expect(CanopyPlatform.macos.isNative, isTrue);
      expect(CanopyPlatform.windows.isNative, isTrue);
      expect(CanopyPlatform.linux.isNative, isTrue);
    });

    test('isNative returns false for web and unknown', () {
      expect(CanopyPlatform.web.isNative, isFalse);
      expect(CanopyPlatform.unknown.isNative, isFalse);
    });

    test('has all expected values', () {
      expect(
        CanopyPlatform.values,
        containsAll([
          CanopyPlatform.android,
          CanopyPlatform.ios,
          CanopyPlatform.macos,
          CanopyPlatform.windows,
          CanopyPlatform.linux,
          CanopyPlatform.web,
          CanopyPlatform.unknown,
        ]),
      );
    });
  });

  group('CanopyConfig platform detection', () {
    // Platform detection calls dart:io Platform, so in a test environment
    // it will resolve to the host OS (macOS/Linux/Windows).
    // We just verify the field is populated and is native (since tests
    // run on a desktop OS, not web).
    test('detects a platform', () {
      final config = CanopyConfig(
        serverUrl: 'https://example.com',
        appId: 'app-1',
      );
      expect(config.platform, isA<CanopyPlatform>());
      expect(config.platform, isNot(equals(CanopyPlatform.unknown)));
    });
  });
}
