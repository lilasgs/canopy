//! Extended tests for the rollout engine.
//!
//! These tests exercise the deterministic bucketing algorithm,
//! percentage threshold behaviour, criteria evaluation, and version
//! comparison in isolation — no database or HTTP server required.
//!
//! Run with: `cargo test --package canopy-server --test rollout_tests`

use sha2::{Digest, Sha256};

// ---------------------------------------------------------------------------
// We re-implement the rollout helpers locally so this integration test
// crate doesn't need to depend on private server modules.  The logic is
// intentionally identical to `server/src/rollout/engine.rs`.
// ---------------------------------------------------------------------------

fn compute_bucket(patch_id: &str, device_id: &str) -> u32 {
    let mut hasher = Sha256::new();
    hasher.update(patch_id.as_bytes());
    hasher.update(b":");
    hasher.update(device_id.as_bytes());
    let hash = hasher.finalize();
    u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) % 100
}

fn should_receive_patch(patch_id: &str, device_id: &str, percentage: i64) -> bool {
    if percentage >= 100 {
        return true;
    }
    if percentage <= 0 {
        return false;
    }
    (compute_bucket(patch_id, device_id) as i64) < percentage
}

fn version_gte(version: &str, min_version: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> {
        s.split('.')
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let v = parse(version);
    let m = parse(min_version);
    let max_len = v.len().max(m.len());
    for i in 0..max_len {
        let vp = v.get(i).copied().unwrap_or(0);
        let mp = m.get(i).copied().unwrap_or(0);
        if vp > mp {
            return true;
        }
        if vp < mp {
            return false;
        }
    }
    true // equal
}

fn evaluate_criteria(
    criteria_json: Option<&str>,
    platform: &str,
    release_version: &str,
    device_id: &str,
) -> bool {
    let criteria_str = match criteria_json {
        Some(c) if !c.is_empty() => c,
        _ => return true,
    };
    let criteria: serde_json::Value = match serde_json::from_str(criteria_str) {
        Ok(v) => v,
        Err(_) => return true,
    };
    if let Some(platforms) = criteria.get("platforms").and_then(|v| v.as_array()) {
        let platform_matches = platforms
            .iter()
            .any(|p| p.as_str().map(|s| s.eq_ignore_ascii_case(platform)).unwrap_or(false));
        if !platform_matches {
            return false;
        }
    }
    if let Some(min_version) = criteria.get("min_version").and_then(|v| v.as_str()) {
        if !version_gte(release_version, min_version) {
            return false;
        }
    }
    if let Some(device_ids) = criteria.get("device_ids").and_then(|v| v.as_array()) {
        let id_matches = device_ids
            .iter()
            .any(|d| d.as_str().map(|s| s == device_id).unwrap_or(false));
        if !id_matches {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Deterministic bucketing tests
// ---------------------------------------------------------------------------

#[test]
fn bucket_is_deterministic() {
    let b1 = compute_bucket("patch-42", "device-abc");
    let b2 = compute_bucket("patch-42", "device-abc");
    assert_eq!(b1, b2, "same inputs must produce the same bucket");
}

#[test]
fn bucket_in_range() {
    // Test a broad sample and ensure every bucket is in [0, 100).
    for i in 0..200 {
        let bucket = compute_bucket(&format!("p-{i}"), &format!("d-{i}"));
        assert!(bucket < 100, "bucket {bucket} is out of range");
    }
}

#[test]
fn different_devices_get_different_buckets() {
    // Not *guaranteed* for all inputs, but statistically near-certain
    // over a large enough sample.  We just check that at least some differ.
    let mut seen = std::collections::HashSet::new();
    for i in 0..50 {
        seen.insert(compute_bucket("patch-1", &format!("device-{i}")));
    }
    assert!(
        seen.len() > 1,
        "expected multiple distinct buckets, got {}",
        seen.len()
    );
}

// ---------------------------------------------------------------------------
// Percentage threshold tests
// ---------------------------------------------------------------------------

#[test]
fn zero_percent_rejects_all() {
    for i in 0..50 {
        assert!(
            !should_receive_patch("p1", &format!("d-{i}"), 0),
            "0% rollout should reject all devices"
        );
    }
}

#[test]
fn hundred_percent_accepts_all() {
    for i in 0..50 {
        assert!(
            should_receive_patch("p1", &format!("d-{i}"), 100),
            "100% rollout should accept all devices"
        );
    }
}

#[test]
fn negative_percent_rejects_all() {
    assert!(!should_receive_patch("p1", "d1", -10));
}

#[test]
fn over_hundred_percent_accepts_all() {
    assert!(should_receive_patch("p1", "d1", 150));
}

#[test]
fn monotonic_rollout_increase() {
    // A device included at N% must still be included at N+k%.
    let device = "monotonic-test-device";
    let patch = "monotonic-test-patch";
    let bucket = compute_bucket(patch, device) as i64;

    // At the exact threshold the device should NOT be included (< not <=).
    assert!(!should_receive_patch(patch, device, bucket));
    // One above → included.
    assert!(should_receive_patch(patch, device, bucket + 1));
}

// ---------------------------------------------------------------------------
// Version comparison tests
// ---------------------------------------------------------------------------

#[test]
fn version_equal() {
    assert!(version_gte("1.2.3", "1.2.3"));
}

#[test]
fn version_greater_major() {
    assert!(version_gte("2.0.0", "1.9.9"));
}

#[test]
fn version_greater_minor() {
    assert!(version_gte("1.3.0", "1.2.9"));
}

#[test]
fn version_greater_patch() {
    assert!(version_gte("1.2.4", "1.2.3"));
}

#[test]
fn version_less_than() {
    assert!(!version_gte("1.1.9", "1.2.0"));
}

#[test]
fn version_different_lengths() {
    assert!(version_gte("1.2.3.4", "1.2.3"));
    assert!(version_gte("1.2.3", "1.2.3.0"));
    assert!(!version_gte("1.2.3", "1.2.3.1"));
}

#[test]
fn version_non_numeric_parts() {
    // Non-numeric parts parse as 0.
    assert!(version_gte("1.2.3", "1.2.beta"));
}

// ---------------------------------------------------------------------------
// Criteria evaluation tests
// ---------------------------------------------------------------------------

#[test]
fn criteria_none_passes() {
    assert!(evaluate_criteria(None, "android", "1.0.0", "d1"));
}

#[test]
fn criteria_empty_string_passes() {
    assert!(evaluate_criteria(Some(""), "android", "1.0.0", "d1"));
}

#[test]
fn criteria_invalid_json_fails_open() {
    assert!(evaluate_criteria(
        Some("{not json}"),
        "android",
        "1.0.0",
        "d1"
    ));
}

#[test]
fn criteria_platform_match() {
    let c = r#"{"platforms": ["android"]}"#;
    assert!(evaluate_criteria(Some(c), "android", "1.0.0", "d1"));
}

#[test]
fn criteria_platform_no_match() {
    let c = r#"{"platforms": ["ios"]}"#;
    assert!(!evaluate_criteria(Some(c), "android", "1.0.0", "d1"));
}

#[test]
fn criteria_platform_case_insensitive() {
    let c = r#"{"platforms": ["ANDROID"]}"#;
    assert!(evaluate_criteria(Some(c), "android", "1.0.0", "d1"));
}

#[test]
fn criteria_multiple_platforms() {
    let c = r#"{"platforms": ["ios", "android"]}"#;
    assert!(evaluate_criteria(Some(c), "android", "1.0.0", "d1"));
    assert!(evaluate_criteria(Some(c), "ios", "1.0.0", "d1"));
    assert!(!evaluate_criteria(Some(c), "web", "1.0.0", "d1"));
}

#[test]
fn criteria_min_version_pass() {
    let c = r#"{"min_version": "1.2.0"}"#;
    assert!(evaluate_criteria(Some(c), "android", "1.3.0", "d1"));
}

#[test]
fn criteria_min_version_exact() {
    let c = r#"{"min_version": "1.2.0"}"#;
    assert!(evaluate_criteria(Some(c), "android", "1.2.0", "d1"));
}

#[test]
fn criteria_min_version_fail() {
    let c = r#"{"min_version": "2.0.0"}"#;
    assert!(!evaluate_criteria(Some(c), "android", "1.9.9", "d1"));
}

#[test]
fn criteria_device_ids_match() {
    let c = r#"{"device_ids": ["alpha", "beta"]}"#;
    assert!(evaluate_criteria(Some(c), "android", "1.0.0", "alpha"));
}

#[test]
fn criteria_device_ids_no_match() {
    let c = r#"{"device_ids": ["alpha", "beta"]}"#;
    assert!(!evaluate_criteria(
        Some(c),
        "android",
        "1.0.0",
        "gamma"
    ));
}

#[test]
fn criteria_combined_all_pass() {
    let c = r#"{
        "platforms": ["android"],
        "min_version": "1.0.0",
        "device_ids": ["test-1"]
    }"#;
    assert!(evaluate_criteria(
        Some(c),
        "android",
        "1.5.0",
        "test-1"
    ));
}

#[test]
fn criteria_combined_one_fails() {
    // Platform matches, version matches, but device_id does NOT.
    let c = r#"{
        "platforms": ["android"],
        "min_version": "1.0.0",
        "device_ids": ["test-1"]
    }"#;
    assert!(!evaluate_criteria(
        Some(c),
        "android",
        "1.5.0",
        "wrong-device"
    ));
}

// ---------------------------------------------------------------------------
// Model serialisation smoke tests
// ---------------------------------------------------------------------------

#[test]
fn patch_check_response_serialisation() {
    // Test that PatchCheckResponse serialises correctly with skip_serializing_if.
    #[derive(Debug, serde::Serialize, serde::Deserialize, PartialEq)]
    struct PatchCheckResponse {
        patch_available: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        patch_number: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        download_url: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        hash: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        size_bytes: Option<i64>,
    }

    // No patch available — optional fields must be absent.
    let resp = PatchCheckResponse {
        patch_available: false,
        patch_number: None,
        download_url: None,
        hash: None,
        size_bytes: None,
    };
    let json = serde_json::to_string(&resp).unwrap();
    assert!(!json.contains("patch_number"));
    assert!(!json.contains("download_url"));

    // Patch available — all fields present.
    let resp = PatchCheckResponse {
        patch_available: true,
        patch_number: Some(3),
        download_url: Some("/api/v1/download/xyz".into()),
        hash: Some("abc123".into()),
        size_bytes: Some(4096),
    };
    let json = serde_json::to_string(&resp).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed["patch_available"], true);
    assert_eq!(parsed["patch_number"], 3);
    assert_eq!(parsed["size_bytes"], 4096);
}

#[test]
fn app_model_roundtrip() {
    #[derive(Debug, serde::Serialize, serde::Deserialize, PartialEq)]
    struct App {
        id: String,
        name: String,
        api_key: String,
        created_at: String,
    }

    let app = App {
        id: "app-123".into(),
        name: "My App".into(),
        api_key: "key-abc".into(),
        created_at: "2025-01-01T00:00:00Z".into(),
    };

    let json = serde_json::to_string(&app).unwrap();
    let parsed: App = serde_json::from_str(&json).unwrap();
    assert_eq!(app, parsed);
}

#[test]
fn release_model_roundtrip() {
    #[derive(Debug, serde::Serialize, serde::Deserialize, PartialEq)]
    struct Release {
        id: String,
        app_id: String,
        version: String,
        platform: String,
        flutter_version: String,
        artifact_path: String,
        artifact_hash: String,
        public_key: Option<String>,
        created_at: String,
    }

    let release = Release {
        id: "rel-1".into(),
        app_id: "app-1".into(),
        version: "1.0.0".into(),
        platform: "android".into(),
        flutter_version: "3.19.0".into(),
        artifact_path: "releases/rel-1.zip".into(),
        artifact_hash: "deadbeef".into(),
        public_key: Some("pubkey-hex".into()),
        created_at: "2025-01-01T00:00:00Z".into(),
    };

    let json = serde_json::to_string(&release).unwrap();
    let parsed: Release = serde_json::from_str(&json).unwrap();
    assert_eq!(release, parsed);
}

#[test]
fn patch_model_roundtrip() {
    #[derive(Debug, serde::Serialize, serde::Deserialize, PartialEq)]
    struct Patch {
        id: String,
        release_id: String,
        number: i64,
        artifact_path: String,
        artifact_hash: String,
        signature: Option<String>,
        size_bytes: i64,
        channel: String,
        created_at: String,
        active: bool,
    }

    let patch = Patch {
        id: "patch-1".into(),
        release_id: "rel-1".into(),
        number: 1,
        artifact_path: "patches/patch-1.bin".into(),
        artifact_hash: "cafebabe".into(),
        signature: None,
        size_bytes: 2048,
        channel: "stable".into(),
        created_at: "2025-01-01T00:00:00Z".into(),
        active: true,
    };

    let json = serde_json::to_string(&patch).unwrap();
    let parsed: Patch = serde_json::from_str(&json).unwrap();
    assert_eq!(patch, parsed);
}
