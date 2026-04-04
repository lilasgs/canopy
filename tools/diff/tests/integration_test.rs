use canopy_diff::{apply_diff, compute_hash, generate_diff};

/// Simulate two Flutter AOT snapshots that share most of their content
/// but differ in a few regions (as real code changes would produce).
fn make_test_snapshots() -> (Vec<u8>, Vec<u8>) {
    let size = 128 * 1024; // 128 KiB — realistic-ish snapshot size

    // Old snapshot: repeating pattern with some structure
    let mut old = Vec::with_capacity(size);
    for i in 0..size {
        old.push(((i * 7 + 13) % 256) as u8);
    }

    // New snapshot: same base but with scattered modifications
    let mut new = old.clone();

    // Simulate a few function body changes at different offsets
    for offset in [0x1000, 0x5000, 0xA000, 0x1F000_usize] {
        if offset + 64 <= size {
            for j in 0..64 {
                new[offset + j] = ((offset + j * 3 + 42) % 256) as u8;
            }
        }
    }

    // Simulate an added section near the end
    let tail_start = size - 512;
    for j in 0..512 {
        new[tail_start + j] = (j % 251) as u8;
    }

    (old, new)
}

#[test]
fn diff_and_patch_roundtrip() {
    let (old, new) = make_test_snapshots();

    // Generate diff
    let patch = generate_diff(&old, &new).expect("generate_diff should succeed");

    // Apply diff to old data
    let restored = apply_diff(&old, &patch).expect("apply_diff should succeed");

    // Result must match new data exactly
    assert_eq!(
        restored.len(),
        new.len(),
        "restored length should match new data"
    );
    assert_eq!(restored, new, "restored data should match new data exactly");

    // Patch should be significantly smaller than the full new data
    let ratio = patch.len() as f64 / new.len() as f64;
    assert!(
        ratio < 0.5,
        "patch size ({} bytes, ratio {:.3}) should be less than 50% of new data ({} bytes)",
        patch.len(),
        ratio,
        new.len()
    );

    // Hashes should be consistent
    let new_hash = compute_hash(&new);
    let restored_hash = compute_hash(&restored);
    assert_eq!(new_hash, restored_hash, "hashes should match");
}

#[test]
fn identical_files_produce_tiny_diff() {
    let data = vec![42u8; 64 * 1024];
    let patch = generate_diff(&data, &data).expect("diff of identical data should succeed");
    let restored = apply_diff(&data, &patch).expect("apply should succeed");

    assert_eq!(restored, data);
    // Diff of identical files should be very small
    assert!(
        patch.len() < 256,
        "identical file diff should be tiny, got {} bytes",
        patch.len()
    );
}

#[test]
fn empty_files() {
    let empty: Vec<u8> = Vec::new();
    let data = b"some content".to_vec();

    // Empty -> data
    let patch = generate_diff(&empty, &data).expect("diff from empty should work");
    let restored = apply_diff(&empty, &patch).expect("patch from empty should work");
    assert_eq!(restored, data);

    // Data -> empty
    let patch = generate_diff(&data, &empty).expect("diff to empty should work");
    let restored = apply_diff(&data, &patch).expect("patch to empty should work");
    assert_eq!(restored, empty);
}
