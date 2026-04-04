use sha2::{Digest, Sha256};
use tracing::{debug, error};

/// Compute the SHA-256 hash of `data` and compare it against the expected
/// hex-encoded hash string.
pub fn verify_hash(data: &[u8], expected_hex: &str) -> bool {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let digest = hasher.finalize();
    let actual_hex = hex::encode(digest);

    let ok = actual_hex == expected_hex.to_lowercase();
    if !ok {
        error!(
            expected = %expected_hex,
            actual = %actual_hex,
            "SHA-256 hash mismatch"
        );
    } else {
        debug!("SHA-256 hash verified OK");
    }
    ok
}

/// Compute the SHA-256 digest and return it as a hex string.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

/// Verify an Ed25519 signature over `data`.
///
/// * `signature` — raw 64-byte Ed25519 signature.
/// * `public_key` — raw 32-byte Ed25519 public key.
pub fn verify_signature(data: &[u8], signature: &[u8], public_key: &[u8]) -> bool {
    let pk_bytes: [u8; 32] = match public_key.try_into() {
        Ok(b) => b,
        Err(_) => {
            error!(
                len = public_key.len(),
                "Ed25519 public key must be exactly 32 bytes"
            );
            return false;
        }
    };

    let pk = match ed25519_dalek::VerifyingKey::from_bytes(&pk_bytes) {
        Ok(pk) => pk,
        Err(e) => {
            error!(%e, "invalid Ed25519 public key");
            return false;
        }
    };

    let sig_bytes: [u8; 64] = match signature.try_into() {
        Ok(b) => b,
        Err(_) => {
            error!(
                len = signature.len(),
                "Ed25519 signature must be exactly 64 bytes"
            );
            return false;
        }
    };

    let sig = ed25519_dalek::Signature::from_bytes(&sig_bytes);

    use ed25519_dalek::Verifier;
    match pk.verify(data, &sig) {
        Ok(()) => {
            debug!("Ed25519 signature verified OK");
            true
        }
        Err(e) => {
            error!(%e, "Ed25519 signature verification failed");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_matches() {
        let data = b"hello canopy";
        let hash = sha256_hex(data);
        assert!(verify_hash(data, &hash));
    }

    #[test]
    fn hash_mismatch() {
        assert!(!verify_hash(
            b"hello",
            "0000000000000000000000000000000000000000000000000000000000000000"
        ));
    }
}
