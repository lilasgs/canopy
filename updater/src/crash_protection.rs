use crate::state::persistence::PersistedState;
use tracing::{info, warn};

/// Result of evaluating crash protection at startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CrashVerdict {
    /// The current patch is healthy (or there is no patch). Proceed normally.
    Healthy,
    /// The current patch has been identified as bad.
    /// Contains the bad patch number and the patch to fall back to.
    Rollback {
        bad_patch: i64,
        fallback_patch: i64,
    },
}

/// Evaluate whether the current patch is causing a crash loop and, if so,
/// perform a rollback in the persisted state.
///
/// This should be called very early during `canopy_init`, *after* loading
/// persisted state and incrementing the boot counter but *before* the app
/// starts using the patched code.
pub fn evaluate(state: &mut PersistedState) -> CrashVerdict {
    let current = state.current_patch_number;

    // No patch active — nothing to protect against.
    if current == 0 {
        info!("no active patch — crash protection not applicable");
        return CrashVerdict::Healthy;
    }

    // Already known bad?
    if state.is_bad(current) {
        warn!(
            patch = current,
            "current patch is already on the bad list — rolling back"
        );
        let fallback = state.last_good_patch;
        rollback(state, current, fallback);
        return CrashVerdict::Rollback {
            bad_patch: current,
            fallback_patch: fallback,
        };
    }

    // Check boot count (threshold is 3, meaning the 4th boot without success
    // triggers rollback).
    if state.boot_count > crate::state::boot_state::MAX_BOOT_ATTEMPTS {
        warn!(
            patch = current,
            boot_count = state.boot_count,
            "crash loop detected — rolling back patch"
        );
        let fallback = state.last_good_patch;
        rollback(state, current, fallback);
        return CrashVerdict::Rollback {
            bad_patch: current,
            fallback_patch: fallback,
        };
    }

    info!(
        patch = current,
        boot_count = state.boot_count,
        "patch is healthy"
    );
    CrashVerdict::Healthy
}

/// Perform the actual rollback: mark the patch as bad and revert to the
/// fallback.
fn rollback(state: &mut PersistedState, bad_patch: i64, fallback_patch: i64) {
    state.mark_bad(bad_patch);
    state.current_patch_number = fallback_patch;
    state.boot_count = 0;
    info!(
        bad_patch,
        fallback_patch, "rolled back to fallback patch"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthy_when_no_patch() {
        let mut state = PersistedState::default();
        assert_eq!(evaluate(&mut state), CrashVerdict::Healthy);
    }

    #[test]
    fn healthy_within_threshold() {
        let mut state = PersistedState::default();
        state.current_patch_number = 2;
        state.boot_count = 2;
        assert_eq!(evaluate(&mut state), CrashVerdict::Healthy);
    }

    #[test]
    fn rollback_on_crash_loop() {
        let mut state = PersistedState::default();
        state.current_patch_number = 5;
        state.last_good_patch = 3;
        state.boot_count = 4; // exceeds MAX_BOOT_ATTEMPTS (3)
        let verdict = evaluate(&mut state);
        assert_eq!(
            verdict,
            CrashVerdict::Rollback {
                bad_patch: 5,
                fallback_patch: 3
            }
        );
        assert!(state.is_bad(5));
        assert_eq!(state.current_patch_number, 3);
    }

    #[test]
    fn rollback_on_already_bad() {
        let mut state = PersistedState::default();
        state.current_patch_number = 4;
        state.last_good_patch = 0;
        state.mark_bad(4);
        let verdict = evaluate(&mut state);
        assert_eq!(
            verdict,
            CrashVerdict::Rollback {
                bad_patch: 4,
                fallback_patch: 0
            }
        );
    }
}
