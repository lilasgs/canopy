use serde::{Deserialize, Serialize};
use std::fmt;
use tracing::{debug, info, warn};

/// Maximum consecutive boot attempts without a `report_boot_success` call
/// before we consider the current patch to be bad.
pub const MAX_BOOT_ATTEMPTS: u32 = 3;

/// Boot lifecycle states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BootPhase {
    /// The app is idle / not in a boot cycle.
    Ready,
    /// `canopy_init` was called; we are waiting for `report_boot_success`.
    Booting,
    /// The host app confirmed a successful boot.
    Success,
    /// The boot was considered a failure (crash loop detected).
    Failure,
}

impl fmt::Display for BootPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ready => write!(f, "Ready"),
            Self::Booting => write!(f, "Booting"),
            Self::Success => write!(f, "Success"),
            Self::Failure => write!(f, "Failure"),
        }
    }
}

/// Tracks the boot lifecycle for crash-loop detection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootState {
    pub phase: BootPhase,
    /// How many consecutive times the app has booted without calling
    /// `report_boot_success`.
    pub boot_count: u32,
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
    /// Call at app start. Transitions to `Booting` and bumps the counter.
    /// Returns `true` if the boot is still within the allowed threshold.
    pub fn on_boot(&mut self) -> bool {
        self.phase = BootPhase::Booting;
        self.boot_count += 1;
        info!(boot_count = self.boot_count, "boot started");

        if self.boot_count > MAX_BOOT_ATTEMPTS {
            warn!(
                boot_count = self.boot_count,
                max = MAX_BOOT_ATTEMPTS,
                "boot count exceeds threshold — marking as failure"
            );
            self.phase = BootPhase::Failure;
            false
        } else {
            true
        }
    }

    /// Called by the host app to signal a healthy boot. Resets the counter.
    pub fn on_success(&mut self) {
        debug!("boot reported as successful");
        self.phase = BootPhase::Success;
        self.boot_count = 0;
    }

    /// Whether the current state indicates a crash loop.
    pub fn is_crash_loop(&self) -> bool {
        self.phase == BootPhase::Failure || self.boot_count > MAX_BOOT_ATTEMPTS
    }

    /// Reset everything back to the initial state (used after rollback).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_boot_cycle() {
        let mut bs = BootState::default();
        assert!(bs.on_boot()); // 1
        bs.on_success();
        assert_eq!(bs.boot_count, 0);
        assert_eq!(bs.phase, BootPhase::Success);
    }

    #[test]
    fn crash_loop_detection() {
        let mut bs = BootState::default();
        assert!(bs.on_boot()); // 1
        assert!(bs.on_boot()); // 2
        assert!(bs.on_boot()); // 3
        assert!(!bs.on_boot()); // 4 — exceeds threshold
        assert!(bs.is_crash_loop());
    }
}
