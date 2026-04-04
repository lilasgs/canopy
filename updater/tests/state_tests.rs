//! Tests for the updater state machines, persistence, and crash protection.
//!
//! Run with: `cargo test --package canopy_updater --test state_tests`

use std::collections::HashSet;
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// We replicate the state structs locally because the updater crate's lib
// target is a cdylib/staticlib, which means integration test crates cannot
// link to it directly via `use canopy_updater::…`.  The logic under test
// is the *data model* and *state transitions* which are pure serde + logic.
// ---------------------------------------------------------------------------

// -- BootPhase / BootState ---------------------------------------------------

const MAX_BOOT_ATTEMPTS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum BootPhase {
    Ready,
    Booting,
    Success,
    Failure,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct BootState {
    phase: BootPhase,
    boot_count: u32,
}

impl Default for BootState {
    fn default() -> Self {
        Self {
            phase: BootPhase::Ready,
            boot_count: 0,
        }
    }
}

impl BootState {
    fn on_boot(&mut self) -> bool {
        self.phase = BootPhase::Booting;
        self.boot_count += 1;
        if self.boot_count > MAX_BOOT_ATTEMPTS {
            self.phase = BootPhase::Failure;
            false
        } else {
            true
        }
    }

    fn on_success(&mut self) {
        self.phase = BootPhase::Success;
        self.boot_count = 0;
    }

    fn is_crash_loop(&self) -> bool {
        self.phase == BootPhase::Failure || self.boot_count > MAX_BOOT_ATTEMPTS
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

// -- UpdatePhase / UpdateState -----------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum UpdatePhase {
    Idle,
    Checking,
    Downloading,
    Applying,
    Done,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct UpdateState {
    phase: UpdatePhase,
    #[serde(default)]
    message: String,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            phase: UpdatePhase::Idle,
            message: String::new(),
        }
    }
}

impl UpdateState {
    fn transition(&mut self, next: UpdatePhase) {
        self.phase = next;
        self.message.clear();
    }

    fn transition_with_msg(&mut self, next: UpdatePhase, msg: impl Into<String>) {
        self.phase = next;
        self.message = msg.into();
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn is_idle(&self) -> bool {
        self.phase == UpdatePhase::Idle
    }

    fn is_busy(&self) -> bool {
        matches!(
            self.phase,
            UpdatePhase::Checking | UpdatePhase::Downloading | UpdatePhase::Applying
        )
    }
}

// -- PersistedState ----------------------------------------------------------

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct PersistedState {
    #[serde(default)]
    current_patch_number: i64,
    #[serde(default)]
    boot_count: u32,
    #[serde(default)]
    bad_patches: HashSet<i64>,
    #[serde(default)]
    last_check_time: Option<String>,
    #[serde(default)]
    device_id: String,
    #[serde(default)]
    last_good_patch: i64,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            current_patch_number: 0,
            boot_count: 0,
            bad_patches: HashSet::new(),
            last_check_time: None,
            device_id: "test-device".into(),
            last_good_patch: 0,
        }
    }
}

impl PersistedState {
    fn load(path: &std::path::Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(json) => serde_json::from_str(&json).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    fn save(&self, path: &std::path::Path) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        let tmp_path = path.with_extension("tmp");
        std::fs::write(&tmp_path, json.as_bytes())?;
        std::fs::rename(&tmp_path, path)?;
        Ok(())
    }

    fn mark_bad(&mut self, patch_number: i64) {
        self.bad_patches.insert(patch_number);
    }

    fn is_bad(&self, patch_number: i64) -> bool {
        self.bad_patches.contains(&patch_number)
    }
}

// -- CrashVerdict / crash protection -----------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum CrashVerdict {
    Healthy,
    Rollback {
        bad_patch: i64,
        fallback_patch: i64,
    },
}

fn evaluate_crash(state: &mut PersistedState) -> CrashVerdict {
    let current = state.current_patch_number;
    if current == 0 {
        return CrashVerdict::Healthy;
    }
    if state.is_bad(current) {
        let fallback = state.last_good_patch;
        state.mark_bad(current);
        state.current_patch_number = fallback;
        state.boot_count = 0;
        return CrashVerdict::Rollback {
            bad_patch: current,
            fallback_patch: fallback,
        };
    }
    if state.boot_count > MAX_BOOT_ATTEMPTS {
        let fallback = state.last_good_patch;
        state.mark_bad(current);
        state.current_patch_number = fallback;
        state.boot_count = 0;
        return CrashVerdict::Rollback {
            bad_patch: current,
            fallback_patch: fallback,
        };
    }
    CrashVerdict::Healthy
}

// ===========================================================================
// Tests
// ===========================================================================

// -- BootState tests ---------------------------------------------------------

#[test]
fn boot_state_default_is_ready() {
    let bs = BootState::default();
    assert_eq!(bs.phase, BootPhase::Ready);
    assert_eq!(bs.boot_count, 0);
    assert!(!bs.is_crash_loop());
}

#[test]
fn boot_state_normal_cycle() {
    let mut bs = BootState::default();
    assert!(bs.on_boot());
    assert_eq!(bs.phase, BootPhase::Booting);
    assert_eq!(bs.boot_count, 1);

    bs.on_success();
    assert_eq!(bs.phase, BootPhase::Success);
    assert_eq!(bs.boot_count, 0);
    assert!(!bs.is_crash_loop());
}

#[test]
fn boot_state_crash_loop_at_threshold() {
    let mut bs = BootState::default();
    assert!(bs.on_boot()); // 1
    assert!(bs.on_boot()); // 2
    assert!(bs.on_boot()); // 3 — at threshold, still ok
    assert!(!bs.is_crash_loop());

    assert!(!bs.on_boot()); // 4 — exceeds threshold
    assert!(bs.is_crash_loop());
    assert_eq!(bs.phase, BootPhase::Failure);
}

#[test]
fn boot_state_success_resets_counter() {
    let mut bs = BootState::default();
    bs.on_boot(); // 1
    bs.on_boot(); // 2
    bs.on_success(); // reset
    assert_eq!(bs.boot_count, 0);

    // Can boot 3 more times before hitting the threshold.
    assert!(bs.on_boot()); // 1
    assert!(bs.on_boot()); // 2
    assert!(bs.on_boot()); // 3
    assert!(!bs.is_crash_loop());
}

#[test]
fn boot_state_reset() {
    let mut bs = BootState::default();
    bs.on_boot();
    bs.on_boot();
    bs.reset();
    assert_eq!(bs.phase, BootPhase::Ready);
    assert_eq!(bs.boot_count, 0);
}

#[test]
fn boot_state_serialisation_roundtrip() {
    let mut bs = BootState::default();
    bs.on_boot();
    bs.on_boot();

    let json = serde_json::to_string(&bs).unwrap();
    let restored: BootState = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.boot_count, 2);
    assert_eq!(restored.phase, BootPhase::Booting);
}

// -- UpdateState tests -------------------------------------------------------

#[test]
fn update_state_default_is_idle() {
    let us = UpdateState::default();
    assert_eq!(us.phase, UpdatePhase::Idle);
    assert!(us.is_idle());
    assert!(!us.is_busy());
    assert!(us.message.is_empty());
}

#[test]
fn update_state_transitions() {
    let mut us = UpdateState::default();

    us.transition(UpdatePhase::Checking);
    assert_eq!(us.phase, UpdatePhase::Checking);
    assert!(us.is_busy());

    us.transition(UpdatePhase::Downloading);
    assert_eq!(us.phase, UpdatePhase::Downloading);
    assert!(us.is_busy());

    us.transition(UpdatePhase::Applying);
    assert_eq!(us.phase, UpdatePhase::Applying);
    assert!(us.is_busy());

    us.transition(UpdatePhase::Done);
    assert_eq!(us.phase, UpdatePhase::Done);
    assert!(!us.is_busy());
    assert!(!us.is_idle());
}

#[test]
fn update_state_transition_with_message() {
    let mut us = UpdateState::default();
    us.transition_with_msg(UpdatePhase::Downloading, "50% complete");
    assert_eq!(us.phase, UpdatePhase::Downloading);
    assert_eq!(us.message, "50% complete");

    // Transition without message clears the previous message.
    us.transition(UpdatePhase::Applying);
    assert!(us.message.is_empty());
}

#[test]
fn update_state_reset() {
    let mut us = UpdateState::default();
    us.transition_with_msg(UpdatePhase::Downloading, "in progress");
    us.reset();
    assert!(us.is_idle());
    assert!(us.message.is_empty());
}

#[test]
fn update_state_serialisation_roundtrip() {
    let mut us = UpdateState::default();
    us.transition_with_msg(UpdatePhase::Downloading, "downloading patch");

    let json = serde_json::to_string(&us).unwrap();
    let restored: UpdateState = serde_json::from_str(&json).unwrap();
    assert_eq!(restored.phase, UpdatePhase::Downloading);
    assert_eq!(restored.message, "downloading patch");
}

// -- PersistedState tests ----------------------------------------------------

#[test]
fn persisted_state_default() {
    let ps = PersistedState::default();
    assert_eq!(ps.current_patch_number, 0);
    assert_eq!(ps.boot_count, 0);
    assert!(ps.bad_patches.is_empty());
    assert!(ps.last_check_time.is_none());
    assert_eq!(ps.last_good_patch, 0);
}

#[test]
fn persisted_state_save_and_load() {
    let dir = std::env::temp_dir().join("canopy_test_state_tests");
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("state.json");

    let mut state = PersistedState::default();
    state.current_patch_number = 7;
    state.boot_count = 2;
    state.mark_bad(3);
    state.mark_bad(5);
    state.last_good_patch = 2;
    state.device_id = "dev-abc".into();
    state.save(&path).unwrap();

    let loaded = PersistedState::load(&path);
    assert_eq!(loaded.current_patch_number, 7);
    assert_eq!(loaded.boot_count, 2);
    assert!(loaded.is_bad(3));
    assert!(loaded.is_bad(5));
    assert!(!loaded.is_bad(7));
    assert_eq!(loaded.last_good_patch, 2);
    assert_eq!(loaded.device_id, "dev-abc");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn persisted_state_load_missing_returns_default() {
    let path = PathBuf::from("/tmp/canopy_nonexistent_state_test_9999.json");
    let state = PersistedState::load(&path);
    assert_eq!(state.current_patch_number, 0);
}

#[test]
fn persisted_state_load_corrupt_returns_default() {
    let dir = std::env::temp_dir().join("canopy_test_corrupt_state");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("state.json");
    std::fs::write(&path, b"this is not json").unwrap();

    let state = PersistedState::load(&path);
    assert_eq!(state.current_patch_number, 0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn persisted_state_bad_patches() {
    let mut state = PersistedState::default();
    assert!(!state.is_bad(1));

    state.mark_bad(1);
    assert!(state.is_bad(1));
    assert!(!state.is_bad(2));

    state.mark_bad(2);
    assert!(state.is_bad(1));
    assert!(state.is_bad(2));
}

#[test]
fn persisted_state_atomic_save_creates_parents() {
    let dir = std::env::temp_dir().join("canopy_test_nested_dir/a/b/c");
    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join("canopy_test_nested_dir"),
    );
    let path = dir.join("state.json");

    let state = PersistedState::default();
    state.save(&path).unwrap();
    assert!(path.exists());

    let _ = std::fs::remove_dir_all(
        std::env::temp_dir().join("canopy_test_nested_dir"),
    );
}

// -- Crash protection tests --------------------------------------------------

#[test]
fn crash_healthy_no_patch() {
    let mut state = PersistedState::default();
    assert_eq!(evaluate_crash(&mut state), CrashVerdict::Healthy);
}

#[test]
fn crash_healthy_within_threshold() {
    let mut state = PersistedState::default();
    state.current_patch_number = 2;
    state.boot_count = 2;
    assert_eq!(evaluate_crash(&mut state), CrashVerdict::Healthy);
}

#[test]
fn crash_healthy_at_exact_threshold() {
    let mut state = PersistedState::default();
    state.current_patch_number = 2;
    state.boot_count = MAX_BOOT_ATTEMPTS; // exactly at threshold, not over
    assert_eq!(evaluate_crash(&mut state), CrashVerdict::Healthy);
}

#[test]
fn crash_rollback_over_threshold() {
    let mut state = PersistedState::default();
    state.current_patch_number = 5;
    state.last_good_patch = 3;
    state.boot_count = MAX_BOOT_ATTEMPTS + 1;

    let verdict = evaluate_crash(&mut state);
    assert_eq!(
        verdict,
        CrashVerdict::Rollback {
            bad_patch: 5,
            fallback_patch: 3,
        }
    );
    assert!(state.is_bad(5));
    assert_eq!(state.current_patch_number, 3);
    assert_eq!(state.boot_count, 0);
}

#[test]
fn crash_rollback_already_bad() {
    let mut state = PersistedState::default();
    state.current_patch_number = 4;
    state.last_good_patch = 0;
    state.mark_bad(4);

    let verdict = evaluate_crash(&mut state);
    assert_eq!(
        verdict,
        CrashVerdict::Rollback {
            bad_patch: 4,
            fallback_patch: 0,
        }
    );
    assert_eq!(state.current_patch_number, 0);
}

#[test]
fn crash_rollback_to_zero_when_no_good_patch() {
    let mut state = PersistedState::default();
    state.current_patch_number = 1;
    state.last_good_patch = 0; // never had a good patch
    state.boot_count = MAX_BOOT_ATTEMPTS + 1;

    let verdict = evaluate_crash(&mut state);
    assert_eq!(
        verdict,
        CrashVerdict::Rollback {
            bad_patch: 1,
            fallback_patch: 0,
        }
    );
}

#[test]
fn crash_multiple_bad_patches_accumulate() {
    let mut state = PersistedState::default();

    // First bad patch.
    state.current_patch_number = 2;
    state.boot_count = MAX_BOOT_ATTEMPTS + 1;
    evaluate_crash(&mut state);
    assert!(state.is_bad(2));

    // Simulate getting patch 3 and that also being bad.
    state.current_patch_number = 3;
    state.boot_count = MAX_BOOT_ATTEMPTS + 1;
    evaluate_crash(&mut state);
    assert!(state.is_bad(2));
    assert!(state.is_bad(3));
}
