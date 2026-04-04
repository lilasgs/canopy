use anyhow::{Context, Result};
use tracing::{debug, info};

/// Decompress a zstd-compressed patch and then apply it as a binary diff
/// (bipatch/bsdiff format) against `original`, producing the new patched output.
pub fn apply_patch(original: &[u8], compressed_patch: &[u8]) -> Result<Vec<u8>> {
    // 1. Decompress the patch with zstd.
    info!(
        compressed_len = compressed_patch.len(),
        "decompressing zstd patch"
    );
    let patch_bytes = zstd::stream::decode_all(compressed_patch)
        .context("failed to zstd-decompress patch")?;
    debug!(decompressed_len = patch_bytes.len(), "patch decompressed");

    // 2. Apply the bipatch binary patch.
    info!(
        original_len = original.len(),
        patch_len = patch_bytes.len(),
        "applying bipatch"
    );

    let patch_reader = std::io::Cursor::new(&patch_bytes);
    let old_reader = std::io::Cursor::new(original);
    let mut output = Vec::new();
    bipatch::Reader::new(patch_reader, old_reader)
        .context("failed to create bipatch reader")?
        .read_to_end(&mut output)
        .context("bipatch application failed")?;

    info!(output_len = output.len(), "patch applied successfully");
    Ok(output)
}

use std::io::Read;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_patch() {
        let original = b"hello canopy world";
        let target = b"hello canopy world!!! updated";

        // Generate a diff using bidiff (dev-dependency).
        let mut raw_patch: Vec<u8> = Vec::new();
        bidiff::simple_diff(original, target, &mut raw_patch).unwrap();

        // Compress it with zstd.
        let compressed = zstd::stream::encode_all(raw_patch.as_slice(), 3).unwrap();

        // Apply using our function.
        let result = apply_patch(original, &compressed).unwrap();
        assert_eq!(result, target);
    }
}
