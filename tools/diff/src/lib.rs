use std::io::Read as _;

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

/// Magic bytes to identify a Canopy full-copy patch (not a bidiff).
const FULL_COPY_MAGIC: &[u8] = b"CANOPY_FULL";

/// Generate a compressed binary diff between old and new data.
///
/// Uses bidiff for diffing and zstd (level 19) for compression.
/// Falls back to a full copy for edge cases bidiff cannot handle (empty inputs).
pub fn generate_diff(old: &[u8], new: &[u8]) -> Result<Vec<u8>> {
    // bidiff cannot handle empty inputs — use a full-copy fallback
    if old.is_empty() || new.is_empty() {
        let mut payload = Vec::with_capacity(FULL_COPY_MAGIC.len() + new.len());
        payload.extend_from_slice(FULL_COPY_MAGIC);
        payload.extend_from_slice(new);
        let compressed = zstd::encode_all(payload.as_slice(), 19)
            .context("failed to compress full-copy patch with zstd")?;
        return Ok(compressed);
    }

    let mut raw_patch = Vec::new();
    bidiff::simple_diff(old, new, &mut raw_patch)
        .context("failed to generate binary diff")?;

    let compressed = zstd::encode_all(raw_patch.as_slice(), 19)
        .context("failed to compress diff with zstd")?;

    Ok(compressed)
}

/// Apply a compressed binary diff to old data, producing the new data.
///
/// Decompresses with zstd, then applies the patch with bipatch.
/// Handles full-copy fallback patches (for empty-input edge cases).
pub fn apply_diff(old: &[u8], patch: &[u8]) -> Result<Vec<u8>> {
    let raw_patch = zstd::decode_all(patch)
        .context("failed to decompress patch with zstd")?;

    // Check for full-copy magic
    if raw_patch.starts_with(FULL_COPY_MAGIC) {
        return Ok(raw_patch[FULL_COPY_MAGIC.len()..].to_vec());
    }

    let mut output = Vec::new();
    let old_cursor = std::io::Cursor::new(old);
    let patch_cursor = std::io::Cursor::new(&raw_patch);
    let mut reader = bipatch::Reader::new(patch_cursor, old_cursor)
        .context("failed to create bipatch reader")?;
    reader
        .read_to_end(&mut output)
        .context("failed to apply binary patch")?;

    Ok(output)
}

/// Compute the SHA-256 hash of data, returned as a hex string with `sha256:` prefix.
pub fn compute_hash(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let result = hasher.finalize();
    format!("sha256:{}", hex::encode(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_basic() {
        let old = b"Hello, world!";
        let new = b"Hello, Rust world!";

        let patch = generate_diff(old, new).unwrap();
        let restored = apply_diff(old, &patch).unwrap();

        assert_eq!(restored, new);
    }

    #[test]
    fn hash_deterministic() {
        let data = b"test data";
        let h1 = compute_hash(data);
        let h2 = compute_hash(data);
        assert_eq!(h1, h2);
        assert!(h1.starts_with("sha256:"));
    }
}
