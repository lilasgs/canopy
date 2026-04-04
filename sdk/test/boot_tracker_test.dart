import 'package:flutter_test/flutter_test.dart';
import 'package:shared_preferences/shared_preferences.dart';

import 'package:canopy/src/state/boot_tracker.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUp(() {
    // Reset singleton and SharedPreferences mock for each test.
    BootTracker.resetInstance();
    SharedPreferences.setMockInitialValues({});
  });

  group('BootTracker.recordBoot', () {
    test('increments boot count', () async {
      final tracker = BootTracker.instance;

      await tracker.recordBoot();
      expect(await tracker.bootCount, equals(1));

      await tracker.recordBoot();
      expect(await tracker.bootCount, equals(2));
    });

    test('returns false while under threshold', () async {
      final tracker = BootTracker.instance;

      for (var i = 0; i < BootTracker.maxFailedBoots; i++) {
        final isBad = await tracker.recordBoot();
        expect(isBad, isFalse, reason: 'boot ${i + 1} should not be bad');
      }
    });

    test('returns true when threshold exceeded', () async {
      final tracker = BootTracker.instance;

      // Boot up to and including the threshold (3 times -> not bad yet).
      for (var i = 0; i < BootTracker.maxFailedBoots; i++) {
        await tracker.recordBoot();
      }

      // One more should trigger bad patch detection.
      final isBad = await tracker.recordBoot();
      expect(isBad, isTrue);
    });
  });

  group('BootTracker.reportBootSuccess', () {
    test('resets boot count to zero', () async {
      final tracker = BootTracker.instance;

      await tracker.recordBoot();
      await tracker.recordBoot();
      expect(await tracker.bootCount, equals(2));

      await tracker.reportBootSuccess();
      expect(await tracker.bootCount, equals(0));
    });

    test('subsequent boots start from zero', () async {
      final tracker = BootTracker.instance;

      await tracker.recordBoot();
      await tracker.recordBoot();
      await tracker.reportBootSuccess();

      // Should not be bad after 3 more boots.
      for (var i = 0; i < BootTracker.maxFailedBoots; i++) {
        final isBad = await tracker.recordBoot();
        expect(isBad, isFalse);
      }
    });
  });

  group('BootTracker.activePatch', () {
    test('initially returns null', () async {
      final tracker = BootTracker.instance;
      expect(await tracker.getActivePatch(), isNull);
    });

    test('stores and retrieves a patch number', () async {
      final tracker = BootTracker.instance;

      await tracker.setActivePatch(5);
      expect(await tracker.getActivePatch(), equals(5));
    });

    test('setting null removes the active patch', () async {
      final tracker = BootTracker.instance;

      await tracker.setActivePatch(3);
      expect(await tracker.getActivePatch(), equals(3));

      await tracker.setActivePatch(null);
      expect(await tracker.getActivePatch(), isNull);
    });
  });

  group('BootTracker.markPatchBad', () {
    test('clears active patch and resets boot count', () async {
      final tracker = BootTracker.instance;

      await tracker.setActivePatch(7);
      await tracker.recordBoot();
      await tracker.recordBoot();

      await tracker.markPatchBad();

      expect(await tracker.getActivePatch(), isNull);
      expect(await tracker.bootCount, equals(0));
    });
  });

  group('BootTracker crash loop detection', () {
    test('3 boots without success is not yet a crash loop', () async {
      final tracker = BootTracker.instance;

      bool isBad = false;
      for (var i = 0; i < 3; i++) {
        isBad = await tracker.recordBoot();
      }
      expect(isBad, isFalse);
      expect(await tracker.bootCount, equals(3));
    });

    test('4th boot without success triggers crash loop', () async {
      final tracker = BootTracker.instance;

      for (var i = 0; i < 3; i++) {
        await tracker.recordBoot();
      }
      final isBad = await tracker.recordBoot();
      expect(isBad, isTrue);
      expect(await tracker.bootCount, equals(4));
    });

    test('success between boots prevents crash loop', () async {
      final tracker = BootTracker.instance;

      await tracker.recordBoot(); // 1
      await tracker.recordBoot(); // 2
      await tracker.reportBootSuccess(); // reset

      await tracker.recordBoot(); // 1
      await tracker.recordBoot(); // 2
      await tracker.recordBoot(); // 3
      final isBad = await tracker.recordBoot(); // 4 from last reset
      expect(isBad, isTrue);
    });
  });
}
