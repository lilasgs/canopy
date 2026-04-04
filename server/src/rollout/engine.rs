use sha2::{Digest, Sha256};

/// Evaluates whether a device should receive a patch based on rollout rules.
pub struct RolloutEngine;

impl RolloutEngine {
    /// Determine if a device falls within the rollout percentage.
    ///
    /// Uses a deterministic hash of (patch_id + device_id) to produce a stable
    /// bucket assignment in [0, 100). This ensures the same device always gets
    /// the same result for the same patch, and rollout percentage increases are
    /// monotonic (devices that were included at 30% stay included at 50%).
    pub fn should_receive_patch(
        patch_id: &str,
        device_id: &str,
        percentage: i64,
    ) -> bool {
        if percentage >= 100 {
            return true;
        }
        if percentage <= 0 {
            return false;
        }

        let mut hasher = Sha256::new();
        hasher.update(patch_id.as_bytes());
        hasher.update(b":");
        hasher.update(device_id.as_bytes());
        let hash = hasher.finalize();

        // Take the first 4 bytes as a u32, mod 100 to get a bucket in [0, 100)
        let bucket = u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) % 100;
        (bucket as i64) < percentage
    }

    /// Evaluate optional JSON criteria against device metadata.
    ///
    /// Criteria is a JSON object with optional fields:
    /// - "platforms": ["android", "ios"] — restrict to specific platforms
    /// - "min_version": "1.2.0" — minimum release version
    /// - "device_ids": ["abc", "def"] — restrict to specific device IDs (for testing)
    pub fn evaluate_criteria(
        criteria_json: Option<&str>,
        platform: &str,
        release_version: &str,
        device_id: &str,
    ) -> bool {
        let criteria_str = match criteria_json {
            Some(c) if !c.is_empty() => c,
            _ => return true, // no criteria means everyone qualifies
        };

        let criteria: serde_json::Value = match serde_json::from_str(criteria_str) {
            Ok(v) => v,
            Err(_) => {
                tracing::warn!("Invalid criteria JSON: {}", criteria_str);
                return true; // fail open on bad JSON
            }
        };

        // Check platform restriction
        if let Some(platforms) = criteria.get("platforms").and_then(|v| v.as_array()) {
            let platform_matches = platforms.iter().any(|p| {
                p.as_str()
                    .map(|s| s.eq_ignore_ascii_case(platform))
                    .unwrap_or(false)
            });
            if !platform_matches {
                return false;
            }
        }

        // Check minimum version
        if let Some(min_version) = criteria.get("min_version").and_then(|v| v.as_str()) {
            if !version_gte(release_version, min_version) {
                return false;
            }
        }

        // Check device ID whitelist (for targeted testing)
        if let Some(device_ids) = criteria.get("device_ids").and_then(|v| v.as_array()) {
            let id_matches = device_ids.iter().any(|d| {
                d.as_str()
                    .map(|s| s == device_id)
                    .unwrap_or(false)
            });
            if !id_matches {
                return false;
            }
        }

        true
    }
}

/// Simple semver-like comparison: returns true if `version >= min_version`.
/// Compares numeric parts left-to-right, treating non-numeric parts as 0.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rollout_0_percent() {
        assert!(!RolloutEngine::should_receive_patch("p1", "d1", 0));
    }

    #[test]
    fn test_rollout_100_percent() {
        assert!(RolloutEngine::should_receive_patch("p1", "d1", 100));
    }

    #[test]
    fn test_rollout_deterministic() {
        let r1 = RolloutEngine::should_receive_patch("patch-1", "device-abc", 50);
        let r2 = RolloutEngine::should_receive_patch("patch-1", "device-abc", 50);
        assert_eq!(r1, r2);
    }

    #[test]
    fn test_version_comparison() {
        assert!(version_gte("1.2.3", "1.2.0"));
        assert!(version_gte("1.2.0", "1.2.0"));
        assert!(!version_gte("1.1.9", "1.2.0"));
        assert!(version_gte("2.0.0", "1.9.9"));
    }

    #[test]
    fn test_criteria_no_criteria() {
        assert!(RolloutEngine::evaluate_criteria(None, "android", "1.0.0", "d1"));
    }

    #[test]
    fn test_criteria_platform_filter() {
        let criteria = r#"{"platforms": ["ios"]}"#;
        assert!(!RolloutEngine::evaluate_criteria(
            Some(criteria), "android", "1.0.0", "d1"
        ));
        assert!(RolloutEngine::evaluate_criteria(
            Some(criteria), "ios", "1.0.0", "d1"
        ));
    }

    #[test]
    fn test_criteria_device_ids() {
        let criteria = r#"{"device_ids": ["test-device-1", "test-device-2"]}"#;
        assert!(RolloutEngine::evaluate_criteria(
            Some(criteria), "android", "1.0.0", "test-device-1"
        ));
        assert!(!RolloutEngine::evaluate_criteria(
            Some(criteria), "android", "1.0.0", "other-device"
        ));
    }
}
