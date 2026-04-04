import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:canopy_cli/src/core/signer.dart';
import 'package:test/test.dart';

void main() {
  group('Signer key generation', () {
    test('generates a keypair with correct sizes', () {
      final kp = Signer.generateKeypair();
      // Ed25519 seed is 32 bytes, public key is 32 bytes.
      expect(kp.privateKey.length, equals(32));
      expect(kp.publicKey.length, equals(32));
    });

    test('generates different keypairs each time', () {
      final kp1 = Signer.generateKeypair();
      final kp2 = Signer.generateKeypair();
      expect(kp1.privateKey, isNot(equals(kp2.privateKey)));
      expect(kp1.publicKey, isNot(equals(kp2.publicKey)));
    });
  });

  group('Signer sign and verify', () {
    test('sign + verify roundtrip succeeds', () {
      final kp = Signer.generateKeypair();
      final data = Uint8List.fromList(utf8.encode('hello canopy'));
      final signature = Signer.sign(data, kp.privateKey);

      expect(signature, isA<String>());
      // Ed25519 signature is 64 bytes = 128 hex chars.
      expect(signature.length, equals(128));

      final valid = Signer.verify(data, signature, kp.publicKey);
      expect(valid, isTrue);
    });

    test('verify fails with wrong data', () {
      final kp = Signer.generateKeypair();
      final data = Uint8List.fromList(utf8.encode('original'));
      final signature = Signer.sign(data, kp.privateKey);

      final tampered = Uint8List.fromList(utf8.encode('tampered'));
      final valid = Signer.verify(tampered, signature, kp.publicKey);
      expect(valid, isFalse);
    });

    test('verify fails with wrong public key', () {
      final kp1 = Signer.generateKeypair();
      final kp2 = Signer.generateKeypair();
      final data = Uint8List.fromList(utf8.encode('data'));
      final signature = Signer.sign(data, kp1.privateKey);

      final valid = Signer.verify(data, signature, kp2.publicKey);
      expect(valid, isFalse);
    });
  });

  group('Signer hashing', () {
    test('hashBytes produces consistent SHA-256', () {
      final data = Uint8List.fromList(utf8.encode('test'));
      final hash1 = Signer.hashBytes(data);
      final hash2 = Signer.hashBytes(data);
      expect(hash1, equals(hash2));
      // SHA-256 produces a 64-char hex string.
      expect(hash1.length, equals(64));
    });

    test('hashBytes matches known SHA-256 value', () {
      // SHA-256("") = e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
      final empty = Uint8List(0);
      final hash = Signer.hashBytes(empty);
      expect(
        hash,
        equals(
          'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
        ),
      );
    });

    test('hashFile computes SHA-256 of a file', () {
      final tempDir = Directory.systemTemp.createTempSync('signer_test_');
      try {
        final file = File('${tempDir.path}/test.txt');
        file.writeAsStringSync('hello');
        final hash = Signer.hashFile(file);
        // SHA-256("hello") = 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
        expect(
          hash,
          equals(
            '2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824',
          ),
        );
      } finally {
        tempDir.deleteSync(recursive: true);
      }
    });
  });

  group('Signer key persistence', () {
    test('savePrivateKey and loadPrivateKey roundtrip', () {
      final tempDir = Directory.systemTemp.createTempSync('signer_key_test_');
      try {
        final kp = Signer.generateKeypair();
        final keyPath = '${tempDir.path}/test.pem';

        Signer.savePrivateKey(kp.privateKey, keyPath);
        final loaded = Signer.loadPrivateKey(keyPath);

        expect(loaded, equals(kp.privateKey));
      } finally {
        tempDir.deleteSync(recursive: true);
      }
    });

    test('loadPrivateKey throws for missing file', () {
      expect(
        () => Signer.loadPrivateKey('/tmp/nonexistent_canopy_key.pem'),
        throwsA(isA<SignerException>()),
      );
    });

    test('saved PEM file has correct format', () {
      final tempDir = Directory.systemTemp.createTempSync('signer_pem_test_');
      try {
        final kp = Signer.generateKeypair();
        final keyPath = '${tempDir.path}/test.pem';
        Signer.savePrivateKey(kp.privateKey, keyPath);

        final content = File(keyPath).readAsStringSync();
        expect(content, contains('-----BEGIN CANOPY PRIVATE KEY-----'));
        expect(content, contains('-----END CANOPY PRIVATE KEY-----'));
      } finally {
        tempDir.deleteSync(recursive: true);
      }
    });
  });

  group('Signer hex utilities', () {
    test('publicKeyToHex produces 64-char hex string', () {
      final kp = Signer.generateKeypair();
      final hex = Signer.publicKeyToHex(kp.publicKey);
      expect(hex.length, equals(64));
      // All chars are hex digits.
      expect(RegExp(r'^[0-9a-f]+$').hasMatch(hex), isTrue);
    });

    test('hexToBytes and publicKeyToHex roundtrip', () {
      final kp = Signer.generateKeypair();
      final hex = Signer.publicKeyToHex(kp.publicKey);
      final bytes = Signer.hexToBytes(hex);
      expect(bytes, equals(kp.publicKey));
    });
  });
}
