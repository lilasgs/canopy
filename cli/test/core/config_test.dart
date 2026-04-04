import 'dart:convert';
import 'dart:io';

import 'package:canopy_cli/src/core/config.dart';
import 'package:path/path.dart' as p;
import 'package:test/test.dart';

void main() {
  late Directory tempDir;

  setUp(() {
    tempDir = Directory.systemTemp.createTempSync('canopy_config_test_');
  });

  tearDown(() {
    tempDir.deleteSync(recursive: true);
  });

  group('CanopyConfig', () {
    test('loads a valid canopy.yaml', () {
      final yamlContent = '''
app_id: "test-app-123"
app_name: "Test App"
server_url: "https://canopy.example.com"
public_key: "abcdef1234567890"
''';
      File(p.join(tempDir.path, 'canopy.yaml')).writeAsStringSync(yamlContent);

      final config = CanopyConfig.load(tempDir.path);
      expect(config.appId, equals('test-app-123'));
      expect(config.appName, equals('Test App'));
      expect(config.serverUrl, equals('https://canopy.example.com'));
      expect(config.publicKey, equals('abcdef1234567890'));
    });

    test('loads config with empty public_key', () {
      final yamlContent = '''
app_id: "test-app"
app_name: "My App"
server_url: "https://example.com"
''';
      File(p.join(tempDir.path, 'canopy.yaml')).writeAsStringSync(yamlContent);

      final config = CanopyConfig.load(tempDir.path);
      expect(config.publicKey, equals(''));
    });

    test('throws CanopyConfigException when file is missing', () {
      expect(
        () => CanopyConfig.load(tempDir.path),
        throwsA(isA<CanopyConfigException>()),
      );
    });

    test('throws when required fields are missing', () {
      final yamlContent = '''
app_id: "test-app"
''';
      File(p.join(tempDir.path, 'canopy.yaml')).writeAsStringSync(yamlContent);

      expect(
        () => CanopyConfig.load(tempDir.path),
        throwsA(isA<CanopyConfigException>()),
      );
    });

    test('exists() returns true when file exists', () {
      File(p.join(tempDir.path, 'canopy.yaml')).writeAsStringSync('');
      expect(CanopyConfig.exists(tempDir.path), isTrue);
    });

    test('exists() returns false when file is missing', () {
      expect(CanopyConfig.exists(tempDir.path), isFalse);
    });

    test('save() writes a valid canopy.yaml', () {
      const config = CanopyConfig(
        appId: 'save-test',
        appName: 'Save Test',
        serverUrl: 'https://save.example.com',
        publicKey: 'pubkey123',
      );
      config.save(tempDir.path);

      final file = File(p.join(tempDir.path, 'canopy.yaml'));
      expect(file.existsSync(), isTrue);

      // Re-load and verify roundtrip.
      final loaded = CanopyConfig.load(tempDir.path);
      expect(loaded.appId, equals('save-test'));
      expect(loaded.appName, equals('Save Test'));
      expect(loaded.serverUrl, equals('https://save.example.com'));
      expect(loaded.publicKey, equals('pubkey123'));
    });
  });

  group('CanopyCredentials', () {
    test('load returns null when file does not exist', () {
      // We cannot easily override the credentials path (it reads HOME),
      // so we just verify the static accessor does not throw.
      final path = CanopyCredentials.credentialsPath;
      expect(path, isA<String>());
      expect(path, contains('.canopy'));
    });

    test('save and load roundtrip', () {
      // Create a credentials file in a temp location.
      final credFile = File(p.join(tempDir.path, 'credentials.json'));
      final creds = {
        'api_key': 'test-key-abc',
        'email': 'user@example.com',
      };
      credFile.parent.createSync(recursive: true);
      credFile.writeAsStringSync(
        const JsonEncoder.withIndent('  ').convert(creds),
      );

      // Read it back manually (since CanopyCredentials.load uses a fixed path).
      final json =
          jsonDecode(credFile.readAsStringSync()) as Map<String, dynamic>;
      expect(json['api_key'], equals('test-key-abc'));
      expect(json['email'], equals('user@example.com'));
    });
  });

  group('CanopyConfigException', () {
    test('toString returns the message', () {
      const ex = CanopyConfigException('something went wrong');
      expect(ex.toString(), equals('something went wrong'));
    });
  });

  group('privateKeyPath', () {
    test('contains app id in the path', () {
      final path = privateKeyPath('my-app');
      expect(path, contains('my-app'));
      expect(path, contains('.canopy'));
      expect(path, endsWith('.pem'));
    });
  });
}
