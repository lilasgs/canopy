use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;

/// Global singleton holding the active configuration.
static CONFIG: OnceLock<CanopyConfig> = OnceLock::new();

/// Configuration provided by the host Flutter app via `canopy_init`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanopyConfig {
    /// Base URL of the Canopy server (e.g. "https://canopy.example.com").
    pub server_url: String,

    /// Unique identifier for this application on the server.
    pub app_id: String,

    /// The release version string baked into the binary (e.g. "1.0.0").
    pub release_version: String,

    /// Target platform: "android", "ios", "macos", "linux", "windows".
    pub platform: String,

    /// Hex-encoded Ed25519 public key used to verify patch signatures.
    pub public_key: String,

    /// Directory where Canopy persists state and downloaded patches.
    /// Provided by the host app (typically the app's data directory).
    #[serde(default)]
    pub storage_dir: String,
}

impl CanopyConfig {
    /// Parse a [`CanopyConfig`] from a JSON string.
    pub fn from_json(json: &str) -> anyhow::Result<Self> {
        let cfg: Self = serde_json::from_str(json)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Basic validation so we fail fast on obviously bad input.
    fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(!self.server_url.is_empty(), "server_url must not be empty");
        anyhow::ensure!(!self.app_id.is_empty(), "app_id must not be empty");
        anyhow::ensure!(
            !self.release_version.is_empty(),
            "release_version must not be empty"
        );
        anyhow::ensure!(!self.platform.is_empty(), "platform must not be empty");
        anyhow::ensure!(!self.public_key.is_empty(), "public_key must not be empty");
        // Verify the public key is valid hex and the right length (32 bytes = 64 hex chars).
        let pk_bytes = hex::decode(&self.public_key)
            .map_err(|e| anyhow::anyhow!("public_key is not valid hex: {e}"))?;
        anyhow::ensure!(
            pk_bytes.len() == 32,
            "public_key must be 32 bytes (64 hex chars), got {}",
            pk_bytes.len()
        );
        Ok(())
    }

    /// Resolved storage directory as a [`PathBuf`].
    pub fn storage_path(&self) -> PathBuf {
        if self.storage_dir.is_empty() {
            // Fallback: use a temp-ish location (should rarely happen in practice).
            std::env::temp_dir().join("canopy")
        } else {
            PathBuf::from(&self.storage_dir)
        }
    }

    /// Path to the persistent state JSON file.
    pub fn state_file_path(&self) -> PathBuf {
        self.storage_path().join("canopy_state.json")
    }

    /// Directory where downloaded/applied patch blobs are stored.
    pub fn patches_dir(&self) -> PathBuf {
        self.storage_path().join("patches")
    }
}

// ---------------------------------------------------------------------------
// Global access
// ---------------------------------------------------------------------------

/// Store the config in the global singleton. Returns an error if already set.
pub fn set_global_config(cfg: CanopyConfig) -> anyhow::Result<()> {
    CONFIG
        .set(cfg)
        .map_err(|_| anyhow::anyhow!("Canopy config has already been initialised"))
}

/// Retrieve a reference to the global config. Returns `None` before `set_global_config`.
pub fn global_config() -> Option<&'static CanopyConfig> {
    CONFIG.get()
}

/// Convenience helper that returns an error instead of `None`.
pub fn require_config() -> anyhow::Result<&'static CanopyConfig> {
    global_config().ok_or_else(|| anyhow::anyhow!("Canopy has not been initialised — call canopy_init first"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_config() {
        let json = r#"{
            "server_url": "https://canopy.example.com",
            "app_id": "com.test.app",
            "release_version": "1.0.0",
            "platform": "android",
            "public_key": "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
            "storage_dir": "/tmp/canopy_test"
        }"#;
        let cfg = CanopyConfig::from_json(json).unwrap();
        assert_eq!(cfg.app_id, "com.test.app");
    }

    #[test]
    fn reject_bad_public_key() {
        let json = r#"{
            "server_url": "https://canopy.example.com",
            "app_id": "com.test.app",
            "release_version": "1.0.0",
            "platform": "android",
            "public_key": "tooshort"
        }"#;
        assert!(CanopyConfig::from_json(json).is_err());
    }
}
