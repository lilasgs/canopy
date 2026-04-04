import 'dart:typed_data';

import 'package:crypto/crypto.dart';

/// Cryptographic verification utilities for patch integrity and authenticity.
class PatchVerifier {
  const PatchVerifier._();

  /// Verifies that [data] matches the expected [expectedHash] (hex-encoded SHA-256).
  ///
  /// Returns `true` when the hashes match.
  static bool verifySha256(Uint8List data, String expectedHash) {
    final digest = sha256.convert(data);
    final actual = digest.toString(); // hex string
    return actual.toLowerCase() == expectedHash.toLowerCase();
  }

  /// Verifies an Ed25519 signature.
  ///
  /// [data] is the payload that was signed.
  /// [signatureHex] is the hex-encoded 64-byte Ed25519 signature.
  /// [publicKeyHex] is the hex-encoded 32-byte Ed25519 public key.
  ///
  /// This is a pure-Dart implementation of Ed25519 verification. For
  /// production builds the native updater handles verification in Rust; this
  /// method exists as a fallback for the HTTP/web updater path.
  ///
  /// Returns `true` when the signature is valid.
  static bool verifyEd25519({
    required Uint8List data,
    required String signatureHex,
    required String publicKeyHex,
  }) {
    try {
      final signature = _hexDecode(signatureHex);
      final publicKey = _hexDecode(publicKeyHex);

      if (signature.length != 64) return false;
      if (publicKey.length != 32) return false;

      // Reject all-zero public key (low-order point — would verify any msg).
      if (publicKey.every((b) => b == 0)) return false;

      // Pure-Dart Ed25519 verification.
      // This uses the TweetNaCl-compatible algorithm inline to avoid pulling
      // in a heavyweight dependency just for one function.
      return _ed25519Verify(data, signature, publicKey);
    } catch (_) {
      return false;
    }
  }

  // ---------------------------------------------------------------------------
  // Ed25519 pure-Dart implementation (TweetNaCl port)
  // ---------------------------------------------------------------------------

  static Uint8List _hexDecode(String hex) {
    final h = hex.replaceAll(' ', '');
    if (h.length.isOdd) throw FormatException('Odd-length hex string');
    final bytes = Uint8List(h.length ~/ 2);
    for (var i = 0; i < bytes.length; i++) {
      bytes[i] = int.parse(h.substring(i * 2, i * 2 + 2), radix: 16);
    }
    return bytes;
  }

  // -- Field arithmetic over GF(2^255-19) --

  static final _d = Int64List.fromList([
    0x78a3, 0x1359, 0x4dca, 0x75eb, 0xd8ab, 0x4141, 0x0a4d, 0x0070, //
    0xe898, 0x7779, 0x4079, 0x8cc7, 0xfe73, 0x2b6f, 0x6cee, 0x5203,
  ]);

  static final _d2 = Int64List.fromList([
    0xf159, 0x26b2, 0x9b94, 0xebd6, 0xb156, 0x8283, 0x149a, 0x00e0, //
    0xd130, 0xeef3, 0x80f2, 0x198e, 0xfce7, 0x56df, 0xd9dc, 0x2406,
  ]);

  static final _x = Int64List.fromList([
    0xd51a, 0x8f25, 0x2d60, 0xc956, 0xa7b2, 0x9525, 0xc760, 0x692c, //
    0xdc5c, 0xfdd6, 0xe231, 0xc0a4, 0x53fe, 0xcd6e, 0x36d3, 0x2169,
  ]);

  static final _y = Int64List.fromList([
    0x6658, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, //
    0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666, 0x6666,
  ]);

  static final _i = Int64List.fromList([
    0xa0b0, 0x4a0e, 0x1b27, 0xc4ee, 0xe478, 0xad2f, 0x1806, 0x2f43, //
    0xd7a7, 0x3dfb, 0x0099, 0x2b4d, 0xdf0b, 0x4fc1, 0x2480, 0x2b83,
  ]);

  static Int64List _gf([List<int>? init]) {
    final r = Int64List(16);
    if (init != null) {
      for (var i = 0; i < init.length && i < 16; i++) {
        r[i] = init[i];
      }
    }
    return r;
  }

  static void _set25519(Int64List r, Int64List a) {
    for (var i = 0; i < 16; i++) r[i] = a[i];
  }

  static void _car25519(Int64List o) {
    int c;
    for (var i = 0; i < 16; i++) {
      o[i] += (1 << 16);
      c = (o[i] >> 16).toInt();
      o[(i + 1) * (i < 15 ? 1 : 0)] += c - 1 + 37 * (c - 1) * (i == 15 ? 1 : 0);
      o[i] -= c << 16;
    }
  }

  static void _sel25519(Int64List p, Int64List q, int b) {
    int t;
    final c = ~(b - 1);
    for (var i = 0; i < 16; i++) {
      t = (c & (p[i] ^ q[i])).toInt();
      p[i] ^= t;
      q[i] ^= t;
    }
  }

  static void _pack25519(Uint8List o, Int64List n) {
    int b;
    final m = _gf();
    final t = _gf();
    for (var i = 0; i < 16; i++) t[i] = n[i];
    _car25519(t);
    _car25519(t);
    _car25519(t);
    for (var j = 0; j < 2; j++) {
      m[0] = t[0] - 0xffed;
      for (var i = 1; i < 15; i++) {
        m[i] = t[i] - 0xffff - ((m[i - 1] >> 16) & 1);
        m[i - 1] &= 0xffff;
      }
      m[15] = t[15] - 0x7fff - ((m[14] >> 16) & 1);
      b = ((m[15] >> 16) & 1).toInt();
      m[14] &= 0xffff;
      _sel25519(t, m, 1 - b);
    }
    for (var i = 0; i < 16; i++) {
      o[2 * i] = (t[i] & 0xff).toInt();
      o[2 * i + 1] = (t[i] >> 8).toInt();
    }
  }

  static int _neq25519(Int64List a, Int64List b) {
    final c = Uint8List(32);
    final d = Uint8List(32);
    _pack25519(c, a);
    _pack25519(d, b);
    return _cryptoVerify32(c, d);
  }

  static int _cryptoVerify32(Uint8List x, Uint8List y) {
    int d = 0;
    for (var i = 0; i < 32; i++) d |= x[i] ^ y[i];
    return (1 & ((d - 1) >> 8)) - 1;
  }

  static int _par25519(Int64List a) {
    final d = Uint8List(32);
    _pack25519(d, a);
    return d[0] & 1;
  }

  static void _a(Int64List o, Int64List a, Int64List b) {
    for (var i = 0; i < 16; i++) o[i] = a[i] + b[i];
  }

  static void _z(Int64List o, Int64List a, Int64List b) {
    for (var i = 0; i < 16; i++) o[i] = a[i] - b[i];
  }

  static void _m(Int64List o, Int64List a, Int64List b) {
    int i, j;
    final t = Int64List(31);
    for (i = 0; i < 31; i++) t[i] = 0;
    for (i = 0; i < 16; i++) {
      for (j = 0; j < 16; j++) {
        t[i + j] += a[i] * b[j];
      }
    }
    for (i = 0; i < 15; i++) t[i] += 38 * t[i + 16];
    for (i = 0; i < 16; i++) o[i] = t[i];
    _car25519(o);
    _car25519(o);
  }

  static void _s(Int64List o, Int64List a) {
    _m(o, a, a);
  }

  static void _inv25519(Int64List o, Int64List a) {
    final c = _gf();
    for (var i = 0; i < 16; i++) c[i] = a[i];
    for (var i = 253; i >= 0; i--) {
      _s(c, c);
      if (i != 2 && i != 4) _m(c, c, a);
    }
    for (var i = 0; i < 16; i++) o[i] = c[i];
  }

  static void _pow2523(Int64List o, Int64List i) {
    final c = _gf();
    for (var a = 0; a < 16; a++) c[a] = i[a];
    for (var a = 250; a >= 0; a--) {
      _s(c, c);
      if (a != 1) _m(c, c, i);
    }
    for (var a = 0; a < 16; a++) o[a] = c[a];
  }

  // -- SHA-512 helper (using crypto package for SHA-256 double-pass workaround) --
  // Ed25519 requires SHA-512; we implement a minimal version here.

  static Uint8List _sha512(Uint8List message) {
    // Use Dart's built-in SHA-512 from the crypto package.
    final digest = sha512.convert(message);
    return Uint8List.fromList(digest.bytes);
  }

  // -- Extended Edwards point operations --

  static void _cswap(List<Int64List> p, List<Int64List> q, int b) {
    for (var i = 0; i < 4; i++) {
      _sel25519(p[i], q[i], b);
    }
  }

  static void _add(List<Int64List> p, List<Int64List> q) {
    final a = _gf(), b = _gf(), c = _gf(), d2 = _gf();
    final e = _gf(), f = _gf(), g = _gf(), h = _gf();
    final t = _gf();

    _z(a, p[1], p[0]);
    _z(t, q[1], q[0]);
    _m(a, a, t);
    _a(b, p[0], p[1]);
    _a(t, q[0], q[1]);
    _m(b, b, t);
    _m(c, p[3], q[3]);
    _m(c, c, _d2);
    _m(d2, p[2], q[2]);
    _a(d2, d2, d2);
    _z(e, b, a);
    _z(f, d2, c);
    _a(g, d2, c);
    _a(h, b, a);

    _m(p[0], e, f);
    _m(p[1], h, g);
    _m(p[2], g, f);
    _m(p[3], e, h);
  }

  static List<Int64List> _unpackneg(Uint8List p) {
    final r = [_gf(), _gf(), _gf(), _gf()];
    final t = _gf(), chk = _gf(), num = _gf();
    final den = _gf(), den2 = _gf(), den4 = _gf(), den6 = _gf();

    r[2][0] = 1;
    // Unpack y
    for (var i = 0; i < 16; i++) {
      r[1][i] = (p[2 * i] & 0xff) + ((p[2 * i + 1] & 0xff) << 8);
    }

    _s(num, r[1]);
    _m(den, num, _d);
    _z(num, num, r[2]);
    _a(den, r[2], den);

    _s(den2, den);
    _s(den4, den2);
    _m(den6, den4, den2);
    _m(t, den6, num);
    _m(t, t, den);

    _pow2523(t, t);
    _m(t, t, num);
    _m(t, t, den);
    _m(t, t, den);
    _m(r[0], t, den);

    _s(chk, r[0]);
    _m(chk, chk, den);
    if (_neq25519(chk, num) != 0) {
      _m(r[0], r[0], _i);
    }

    _s(chk, r[0]);
    _m(chk, chk, den);
    if (_neq25519(chk, num) != 0) {
      throw Exception('Invalid Ed25519 public key');
    }

    if (_par25519(r[0]) != ((p[31] >> 7) & 1)) {
      _z(r[0], _gf(), r[0]);
    }

    _m(r[3], r[0], r[1]);
    return r;
  }

  static void _scalarmult(List<Int64List> p, List<Int64List> q, Uint8List s) {
    _set25519(p[0], _gf());
    _set25519(p[1], _gf([1]));
    _set25519(p[2], _gf([1]));
    _set25519(p[3], _gf());

    for (var i = 255; i >= 0; --i) {
      final b = (s[i >> 3] >> (i & 7)) & 1;
      _cswap(p, q, b);
      _add(q, p);
      _add(p, p);
      _cswap(p, q, b);
    }
  }

  static void _scalarbase(List<Int64List> p, Uint8List e) {
    final q = [_gf(), _gf(), _gf(), _gf()];
    _set25519(q[0], _x);
    _set25519(q[1], _y);
    _set25519(q[2], _gf([1]));
    _m(q[3], _x, _y);
    _scalarmult(p, q, e);
  }

  static void _pack(Uint8List r, List<Int64List> p) {
    final tx = _gf(), ty = _gf(), zi = _gf();
    _inv25519(zi, p[2]);
    _m(tx, p[0], zi);
    _m(ty, p[1], zi);
    _pack25519(r, ty);
    r[31] ^= _par25519(tx) << 7;
  }

  static void _reduce(Uint8List r) {
    final x = Int64List(64);
    for (var i = 0; i < 64; i++) x[i] = r[i];
    for (var i = 0; i < 64; i++) r[i] = 0;
    _modL(r, x);
  }

  static final _l = Int64List.fromList([
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, //
    0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14,
    0, 0, 0, 0, 0, 0, 0, 0, //
    0, 0, 0, 0, 0, 0, 0, 0x10,
  ]);

  static void _modL(Uint8List r, Int64List x) {
    int carry;
    for (var i = 63; i >= 32; --i) {
      carry = 0;
      int j;
      for (j = i - 32; j < i - 12; j++) {
        x[j] += carry - 16 * x[i] * _l[j - (i - 32)];
        carry = ((x[j] + 128) >> 8).toInt();
        x[j] -= carry << 8;
      }
      x[j] += carry;
      x[i] = 0;
    }
    carry = 0;
    for (var j = 0; j < 32; j++) {
      x[j] += carry - (x[31] >> 4) * _l[j];
      carry = (x[j] >> 8).toInt();
      x[j] &= 255;
    }
    for (var j = 0; j < 32; j++) x[j] -= carry * _l[j];
    for (var i = 0; i < 32; i++) {
      x[i + 1] += x[i] >> 8;
      r[i] = (x[i] & 255).toInt();
    }
  }

  /// Verify an Ed25519 signature. Returns `true` if valid.
  static bool _ed25519Verify(Uint8List m, Uint8List sig, Uint8List pk) {
    try {
      final t = Uint8List(32);
      final p = [_gf(), _gf(), _gf(), _gf()];

      final q = _unpackneg(pk);

      // h = SHA-512(sig[0..32] || pk || m)
      final sm = Uint8List(64 + m.length);
      for (var i = 0; i < 32; i++) sm[i] = sig[i]; // R
      for (var i = 0; i < 32; i++) sm[32 + i] = pk[i]; // pk
      for (var i = 0; i < m.length; i++) sm[64 + i] = m[i];

      final h = _sha512(sm);
      _reduce(h);

      _scalarmult(p, q, h);

      // s * B
      final sBytes = Uint8List(64);
      for (var i = 0; i < 32; i++) sBytes[i] = sig[32 + i];

      final sb = [_gf(), _gf(), _gf(), _gf()];
      _scalarbase(sb, Uint8List.fromList(sBytes.sublist(0, 32)));

      _add(p, sb);
      _pack(t, p);

      // Compare t with sig[0..32]
      if (_cryptoVerify32(Uint8List.fromList(sig.sublist(0, 32)), t) != 0) {
        return false;
      }
      return true;
    } catch (_) {
      return false;
    }
  }
}
