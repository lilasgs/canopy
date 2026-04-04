use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use tracing::{debug, info, warn};

/// On-disk state that survives app restarts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedState {
    /// The patch number currently in effect (0 = pristine release).
    #[serde(default)]
    pub current_patch_number: i64,

    /// Consecutive boot count without a `report_boot_success`.
    #[serde(default)]
    pub boot_count: u32,

    /// Patch numbers that have been identified as crash-loop-causing and
    /// must never be loaded again.
    #[serde(default)]
    pub bad_patches: HashSet<i64>,

    /// ISO-8601 timestamp of the last successful check.
    #[serde(default)]
    pub last_check_time: Option<DateTime<Utc>>,

    /// Unique device identifier (generated once, then persisted).
    #[serde(default)]
    pub device_id: String,

    /// The patch number that was last confirmed as good (boot success).
    #[serde(default)]
    pub last_good_patch: i64,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            current_patch_number: 0,
            boot_count: 0,
            bad_patches: HashSet::new(),
            last_check_time: None,
            device_id: uuid::Uuid::new_v4().to_string(),
            last_good_patch: 0,
        }
    }
}

impl PersistedState {
    /// Load from a JSON file, returning a default state if the file doesn't
    /// exist or is unreadable.
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(json) => match serde_json::from_str::<Self>(&json) {
                Ok(state) => {
                    debug!(?path, "loaded persisted state");
                    state
                }
                Err(e) => {
                    warn!(%e, ?path, "corrupt state file — using defaults");
                    Self::default()
                }
            },
            Err(_) => {
                info!(?path, "no existing state file — starting fresh");
                Self::default()
            }
        }
    }

    /// Atomically persist the state to disk (write-tmp then rename).
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("failed to create state directory {:?}", parent))?;
        }

        let json =
            serde_json::to_string_pretty(self).context("failed to serialise persisted state")?;

        // Write to a temp file first, then rename for atomicity.
        let tmp_path = path.with_extension("tmp");
        std::fs::write(&tmp_path, json.as_bytes())
            .with_context(|| format!("failed to write temp state file {:?}", tmp_path))?;
        std::fs::rename(&tmp_path, path)
            .with_context(|| format!("failed to rename {:?} -> {:?}", tmp_path, path))?;

        debug!(?path, "persisted state saved");
        Ok(())
    }

    /// Mark a patch as bad so it won't be loaded again.
    pub fn mark_bad(&mut self, patch_number: i64) {
        warn!(patch_number, "marking patch as bad");
        self.bad_patches.insert(patch_number);
    }

    /// Check whether a patch is on the bad list.
    pub fn is_bad(&self, patch_number: i64) -> bool {
        self.bad_patches.contains(&patch_number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn save_and_load_roundtrip() {
        let dir = std::env::temp_dir().join("canopy_test_persist");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("canopy_state.json");

        let mut state = PersistedState::default();
        state.current_patch_number = 5;
        state.mark_bad(3);
        state.save(&path).unwrap();

        let loaded = PersistedState::load(&path);
        assert_eq!(loaded.current_patch_number, 5);
        assert!(loaded.is_bad(3));
        assert!(!loaded.is_bad(5));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn load_missing_file_returns_default() {
        let state = PersistedState::load(&PathBuf::from("/tmp/canopy_nonexistent_12345.json"));
        assert_eq!(state.current_patch_number, 0);
    }
}
