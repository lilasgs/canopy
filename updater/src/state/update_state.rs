use serde::{Deserialize, Serialize};
use std::fmt;

/// States of the update workflow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdatePhase {
    /// No update activity in progress.
    Idle,
    /// Querying the server for a new patch.
    Checking,
    /// Downloading the patch blob.
    Downloading,
    /// Applying the binary diff.
    Applying,
    /// Update applied successfully, will take effect on next launch.
    Done,
}

impl fmt::Display for UpdatePhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Idle => write!(f, "Idle"),
            Self::Checking => write!(f, "Checking"),
            Self::Downloading => write!(f, "Downloading"),
            Self::Applying => write!(f, "Applying"),
            Self::Done => write!(f, "Done"),
        }
    }
}

/// Tracks the current update workflow phase.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateState {
    pub phase: UpdatePhase,
    /// Human-readable message for the current phase (optional).
    #[serde(default)]
    pub message: String,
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
    pub fn transition(&mut self, next: UpdatePhase) {
        tracing::debug!(from = %self.phase, to = %next, "update state transition");
        self.phase = next;
        self.message.clear();
    }

    pub fn transition_with_msg(&mut self, next: UpdatePhase, msg: impl Into<String>) {
        tracing::debug!(from = %self.phase, to = %next, "update state transition");
        self.phase = next;
        self.message = msg.into();
    }

    /// Reset back to Idle (used after errors or completion).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn is_idle(&self) -> bool {
        self.phase == UpdatePhase::Idle
    }

    pub fn is_busy(&self) -> bool {
        matches!(
            self.phase,
            UpdatePhase::Checking | UpdatePhase::Downloading | UpdatePhase::Applying
        )
    }
}
