import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';
import 'package:ed25519_edwards/ed25519_edwards.dart' as ed;

/// Handles Ed25519 key generation, signing, and verification.
class Signer {
  /// Generates a new Ed25519 keypair.
  ///
  /// Returns a record of (privateKeyBytes, publicKeyBytes).
  static ({Uint8List privateKey, Uint8List publicKey}) generateKeypair() {
    final keyPair = ed.generateKey();
    final privateBytes =
        Uint8List.fromList(ed.seed(keyPair.privateKey));
    final publicBytes =
        Uint8List.fromList(keyPair.publicKey.bytes);
    return (privateKey: privateBytes, publicKey: publicBytes);
  }

  /// Saves the private key seed to a PEM-like file.
  static void savePrivateKey(Uint8List seed, String path) {
    final file = File(path);
    file.parent.createSync(recursive: true);
    final encoded = base64Encode(seed);
    final content = '-----BEGIN CANOPY PRIVATE KEY-----\n'
        '$encoded\n'
        '-----END CANOPY PRIVATE KEY-----\n';
    file.writeAsStringSync(content);
    // Restrict file permissions on Unix systems
    if (!Platform.isWindows) {
      Process.runSync('chmod', ['600', path]);
    }
  }

  /// Loads the private key seed from a PEM-like file.
  static Uint8List loadPrivateKey(String path) {
    final file = File(path);
    if (!file.existsSync()) {
      throw SignerException('Private key not found at $path');
    }
    final content = file.readAsStringSync();
    final lines = content.split('\n').where((l) {
      return l.isNotEmpty &&
          !l.startsWith('-----BEGIN') &&
          !l.startsWith('-----END');
    });
    final encoded = lines.join('');
    return Uint8List.fromList(base64Decode(encoded));
  }

  /// Signs [data] with the given private key seed.
  ///
  /// Returns the signature as a hex-encoded string.
  static String sign(Uint8List data, Uint8List privateKeySeed) {
    final privateKey = ed.newKeyFromSeed(privateKeySeed);
    final signature = ed.sign(privateKey, data);
    return _bytesToHex(signature);
  }

  /// Signs a file and returns the hex-encoded signature.
  static String signFile(File file, Uint8List privateKeySeed) {
    final bytes = file.readAsBytesSync();
    return sign(Uint8List.fromList(bytes), privateKeySeed);
  }

  /// Verifies a signature against [data] with the given public key.
  static bool verify(
      Uint8List data, String signatureHex, Uint8List publicKeyBytes) {
    final signature = _hexToBytes(signatureHex);
    final publicKey = ed.PublicKey(publicKeyBytes);
    return ed.verify(publicKey, data, signature);
  }

  /// Computes SHA-256 hash of a file, returns hex string.
  static String hashFile(File file) {
    final bytes = file.readAsBytesSync();
    final digest = sha256.convert(bytes);
    return digest.toString();
  }

  /// Computes SHA-256 hash of bytes, returns hex string.
  static String hashBytes(Uint8List data) {
    final digest = sha256.convert(data);
    return digest.toString();
  }

  /// Encodes public key bytes to hex.
  static String publicKeyToHex(Uint8List publicKey) {
    return _bytesToHex(publicKey);
  }

  /// Decodes hex to bytes.
  static Uint8List hexToBytes(String hex) {
    return _hexToBytes(hex);
  }

  static String _bytesToHex(List<int> bytes) {
    return bytes.map((b) => b.toRadixString(16).padLeft(2, '0')).join();
  }

  static Uint8List _hexToBytes(String hex) {
    final result = Uint8List(hex.length ~/ 2);
    for (var i = 0; i < hex.length; i += 2) {
      result[i ~/ 2] = int.parse(hex.substring(i, i + 2), radix: 16);
    }
    return result;
  }
}

class SignerException implements Exception {
  final String message;
  const SignerException(this.message);

  @override
  String toString() => message;
}
