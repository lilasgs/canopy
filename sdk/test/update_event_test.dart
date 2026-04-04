import 'package:flutter_test/flutter_test.dart';

import 'package:canopy/src/update_event.dart';

void main() {
  group('UpdateCheckingEvent', () {
    test('is an UpdateEvent', () {
      const event = UpdateCheckingEvent();
      expect(event, isA<UpdateEvent>());
    });
  });

  group('UpdateAvailableEvent', () {
    test('stores patchNumber and sizeBytes', () {
      const event = UpdateAvailableEvent(patchNumber: 5, sizeBytes: 4096);
      expect(event.patchNumber, equals(5));
      expect(event.sizeBytes, equals(4096));
    });

    test('is an UpdateEvent', () {
      const event = UpdateAvailableEvent(patchNumber: 1, sizeBytes: 0);
      expect(event, isA<UpdateEvent>());
    });
  });

  group('UpdateDownloadingEvent', () {
    test('stores progress', () {
      const event = UpdateDownloadingEvent(progress: 0.5);
      expect(event.progress, equals(0.5));
    });

    test('progress can be 0.0 and 1.0', () {
      const start = UpdateDownloadingEvent(progress: 0.0);
      const end = UpdateDownloadingEvent(progress: 1.0);
      expect(start.progress, equals(0.0));
      expect(end.progress, equals(1.0));
    });

    test('is an UpdateEvent', () {
      const event = UpdateDownloadingEvent(progress: 0.75);
      expect(event, isA<UpdateEvent>());
    });
  });

  group('UpdateAppliedEvent', () {
    test('stores patchNumber', () {
      const event = UpdateAppliedEvent(patchNumber: 3);
      expect(event.patchNumber, equals(3));
    });

    test('is an UpdateEvent', () {
      const event = UpdateAppliedEvent(patchNumber: 1);
      expect(event, isA<UpdateEvent>());
    });
  });

  group('UpdateFailedEvent', () {
    test('stores error message', () {
      const event = UpdateFailedEvent(error: 'network timeout');
      expect(event.error, equals('network timeout'));
    });

    test('is an UpdateEvent', () {
      const event = UpdateFailedEvent(error: 'fail');
      expect(event, isA<UpdateEvent>());
    });
  });

  group('UpdateUpToDateEvent', () {
    test('is an UpdateEvent', () {
      const event = UpdateUpToDateEvent();
      expect(event, isA<UpdateEvent>());
    });
  });

  group('sealed class exhaustiveness', () {
    test('can pattern-match all subclasses', () {
      final events = <UpdateEvent>[
        const UpdateCheckingEvent(),
        const UpdateAvailableEvent(patchNumber: 1, sizeBytes: 100),
        const UpdateDownloadingEvent(progress: 0.5),
        const UpdateAppliedEvent(patchNumber: 1),
        const UpdateFailedEvent(error: 'err'),
        const UpdateUpToDateEvent(),
      ];

      for (final event in events) {
        final description = switch (event) {
          UpdateCheckingEvent() => 'checking',
          UpdateAvailableEvent() => 'available',
          UpdateDownloadingEvent() => 'downloading',
          UpdateAppliedEvent() => 'applied',
          UpdateFailedEvent() => 'failed',
          UpdateUpToDateEvent() => 'up to date',
        };
        expect(description, isNotEmpty);
      }
    });
  });
}
