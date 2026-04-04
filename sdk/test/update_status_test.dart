import 'package:flutter_test/flutter_test.dart';

import 'package:canopy/src/update_status.dart';

void main() {
  group('UpdateStatus', () {
    test('has exactly three values', () {
      expect(UpdateStatus.values.length, equals(3));
    });

    test('contains upToDate', () {
      expect(UpdateStatus.values, contains(UpdateStatus.upToDate));
    });

    test('contains updateAvailable', () {
      expect(UpdateStatus.values, contains(UpdateStatus.updateAvailable));
    });

    test('contains error', () {
      expect(UpdateStatus.values, contains(UpdateStatus.error));
    });

    test('each value has a distinct index', () {
      final indices = UpdateStatus.values.map((v) => v.index).toSet();
      expect(indices.length, equals(3));
    });

    test('name property returns correct strings', () {
      expect(UpdateStatus.upToDate.name, equals('upToDate'));
      expect(UpdateStatus.updateAvailable.name, equals('updateAvailable'));
      expect(UpdateStatus.error.name, equals('error'));
    });
  });
}
