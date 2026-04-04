import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';

import 'package:canopy/src/crypto/verifier.dart';

void main() {
  group('PatchVerifier.verifySha256', () {
    test('returns true for matching hash', () {
      // SHA-256("hello") = 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
      final data = Uint8List.fromList(utf8.encode('hello'));
      const expectedHash =
          '2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824';

      expect(PatchVerifier.verifySha256(data, expectedHash), isTrue);
    });

    test('returns false for non-matching hash', () {
      final data = Uint8List.fromList(utf8.encode('hello'));
      const wrongHash =
          '0000000000000000000000000000000000000000000000000000000000000000';

      expect(PatchVerifier.verifySha256(data, wrongHash), isFalse);
    });

    test('verifies empty data', () {
      // SHA-256("") = e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855
      final data = Uint8List(0);
      const expectedHash =
          'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855';

      expect(PatchVerifier.verifySha256(data, expectedHash), isTrue);
    });

    test('comparison is case-insensitive', () {
      final data = Uint8List.fromList(utf8.encode('hello'));
      const upperHash =
          '2CF24DBA5FB0A30E26E83B2AC5B9E29E1B161E5C1FA7425E73043362938B9824';

      expect(PatchVerifier.verifySha256(data, upperHash), isTrue);
    });

    test('verifies known SHA-256 values', () {
      // SHA-256("abc") = ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
      final data = Uint8List.fromList(utf8.encode('abc'));
      const expectedHash =
          'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad';

      expect(PatchVerifier.verifySha256(data, expectedHash), isTrue);
    });

    test('rejects partial match', () {
      final data = Uint8List.fromList(utf8.encode('hello'));
      // Only the first 32 chars match.
      const partialHash =
          '2cf24dba5fb0a30e26e83b2ac5b9e29e0000000000000000000000000000000';

      expect(PatchVerifier.verifySha256(data, partialHash), isFalse);
    });
  });

  group('PatchVerifier.verifyEd25519', () {
    test('rejects invalid signature length', () {
      final data = Uint8List.fromList(utf8.encode('test'));
      // 63 bytes instead of 64.
      final shortSig = 'aa' * 63;
      final validPk = 'bb' * 32;

      expect(
        PatchVerifier.verifyEd25519(
          data: data,
          signatureHex: shortSig,
          publicKeyHex: validPk,
        ),
        isFalse,
      );
    });

    test('rejects invalid public key length', () {
      final data = Uint8List.fromList(utf8.encode('test'));
      final validSig = 'aa' * 64;
      // 31 bytes instead of 32.
      final shortPk = 'bb' * 31;

      expect(
        PatchVerifier.verifyEd25519(
          data: data,
          signatureHex: validSig,
          publicKeyHex: shortPk,
        ),
        isFalse,
      );
    });

    test('rejects garbage signature gracefully', () {
      final data = Uint8List.fromList(utf8.encode('test'));
      final garbageSig = '00' * 64;
      final garbagePk = '00' * 32;

      // Should return false, not throw.
      expect(
        PatchVerifier.verifyEd25519(
          data: data,
          signatureHex: garbageSig,
          publicKeyHex: garbagePk,
        ),
        isFalse,
      );
    });

    test('handles malformed hex gracefully', () {
      final data = Uint8List.fromList(utf8.encode('test'));

      // Non-hex characters should cause a graceful false, not an exception.
      expect(
        PatchVerifier.verifyEd25519(
          data: data,
          signatureHex: 'zz' * 64,
          publicKeyHex: 'aa' * 32,
        ),
        isFalse,
      );
    });
  });
}
