use std::sync::Mutex;

use anyhow::{Context, Result};
use tracing::{debug, error, info, warn};

use crate::config::{self, CanopyConfig};
use crate::crash_protection::{self, CrashVerdict};
use crate::network::{self, PatchInfo};
use crate::patch_applier;
use crate::state::boot_state::BootState;
use crate::state::persistence::PersistedState;
use crate::state::update_state::{UpdatePhase, UpdateState};
use crate::verifier;

// ---------------------------------------------------------------------------
// Global singleton
// ---------------------------------------------------------------------------

static UPDATER: std::sync::OnceLock<Mutex<Updater>> = std::sync::OnceLock::new();

/// Core updater holding all runtime state.
pub struct Updater {
    persisted: PersistedState,
    boot: BootState,
    update: UpdateState,
    /// Cached info from the last successful check.
    pending_patch: Option<PatchInfo>,
}

impl Updater {
    // -- Singleton access ---------------------------------------------------

    /// Initialise the global updater. Must be called exactly once.
    pub fn init_global(config_json: &str) -> Result<()> {
        let cfg = CanopyConfig::from_json(config_json)?;
        config::set_global_config(cfg)?;
        let cfg = config::require_config()?;

        // Ensure storage directories exist.
        std::fs::create_dir_all(cfg.patches_dir())
            .with_context(|| format!("cannot create patches dir {:?}", cfg.patches_dir()))?;

        // Load persisted state.
        let mut persisted = PersistedState::load(&cfg.state_file_path());

        // Increment boot counter and evaluate crash protection.
        persisted.boot_count += 1;
        let verdict = crash_protection::evaluate(&mut persisted);
        if let CrashVerdict::Rollback {
            bad_patch,
            fallback_patch,
        } = verdict
        {
            warn!(
                bad_patch,
                fallback_patch, "crash protection triggered rollback"
            );
        }

        // Persist immediately so the incremented boot_count is saved even if
        // the app crashes before report_boot_success.
        persisted
            .save(&cfg.state_file_path())
            .context("failed to save initial state")?;

        let boot = BootState {
            boot_count: persisted.boot_count,
            phase: crate::state::boot_state::BootPhase::Booting,
        };

        let updater = Updater {
            persisted,
            boot,
            update: UpdateState::default(),
            pending_patch: None,
        };

        UPDATER
            .set(Mutex::new(updater))
            .map_err(|_| anyhow::anyhow!("Updater has already been initialised"))?;

        info!("Canopy updater initialised");
        Ok(())
    }

    /// Get a lock on the global updater.
    pub fn global() -> Result<std::sync::MutexGuard<'static, Updater>> {
        UPDATER
            .get()
            .ok_or_else(|| anyhow::anyhow!("Updater not initialised — call canopy_init first"))
            .and_then(|m| {
                m.lock()
                    .map_err(|e| anyhow::anyhow!("Updater mutex poisoned: {e}"))
            })
    }

    // -- Public API ---------------------------------------------------------

    /// Check the server for a new patch.
    /// Returns a JSON-serialisable [`PatchInfo`] if an update is available.
    pub fn check_update(&mut self) -> Result<Option<PatchInfo>> {
        if self.update.is_busy() {
            anyhow::bail!("an update operation is already in progress");
        }

        let cfg = config::require_config()?;
        self.update.transition(UpdatePhase::Checking);

        let result = network::check_for_update(
            &cfg.server_url,
            &cfg.app_id,
            &cfg.platform,
            &cfg.release_version,
            self.persisted.current_patch_number,
            &self.persisted.device_id,
        );

        match result {
            Ok(Some(info)) => {
                // Skip if this patch is on the bad list.
                if self.persisted.is_bad(info.patch_number) {
                    warn!(
                        patch = info.patch_number,
                        "server offered a patch that is on the bad list — ignoring"
                    );
                    self.update.reset();
                    self.pending_patch = None;
                    return Ok(None);
                }
                self.pending_patch = Some(info.clone());
                self.update.transition(UpdatePhase::Idle);
                self.persisted.last_check_time = Some(chrono::Utc::now());
                self.save_state()?;
                Ok(Some(info))
            }
            Ok(None) => {
                self.update.reset();
                self.pending_patch = None;
                self.persisted.last_check_time = Some(chrono::Utc::now());
                self.save_state()?;
                Ok(None)
            }
            Err(e) => {
                error!(%e, "check_update failed");
                self.update.reset();
                Err(e)
            }
        }
    }

    /// Download, verify, and apply the pending patch.
    pub fn apply_update(&mut self, progress_cb: Option<extern "C" fn(f32)>) -> Result<()> {
        let patch_info = self
            .pending_patch
            .take()
            .ok_or_else(|| anyhow::anyhow!("no pending patch — call check_update first"))?;

        let cfg = config::require_config()?;

        // ---- Download -----------------------------------------------------
        self.update.transition(UpdatePhase::Downloading);
        let rust_cb: Option<Box<dyn Fn(f32)>> = progress_cb.map(|cb| {
            let boxed: Box<dyn Fn(f32)> = Box::new(move |p| cb(p));
            boxed
        });

        let compressed_data = network::download_patch(
            &patch_info.download_url,
            patch_info.size,
            rust_cb.as_deref(),
        )
        .context("patch download failed")?;

        // ---- Verify hash --------------------------------------------------
        info!("verifying patch hash");
        if !verifier::verify_hash(&compressed_data, &patch_info.hash) {
            self.update.reset();
            anyhow::bail!("patch hash verification failed");
        }

        // ---- Verify signature ---------------------------------------------
        info!("verifying patch signature");
        let sig_bytes = hex::decode(&patch_info.signature)
            .context("patch signature is not valid hex")?;
        let pk_bytes =
            hex::decode(&cfg.public_key).context("public key is not valid hex")?;

        if !verifier::verify_signature(&compressed_data, &sig_bytes, &pk_bytes) {
            self.update.reset();
            anyhow::bail!("patch signature verification failed");
        }

        // ---- Apply binary diff --------------------------------------------
        self.update.transition(UpdatePhase::Applying);

        // Load the current active binary (the original release or the last
        // good patch output).
        let current_binary = self.load_current_binary(cfg)?;

        let new_binary = patch_applier::apply_patch(&current_binary, &compressed_data)
            .context("bidiff patch application failed")?;

        // Save the new binary to disk.
        let new_path = cfg
            .patches_dir()
            .join(format!("patch_{}.bin", patch_info.patch_number));
        std::fs::write(&new_path, &new_binary)
            .with_context(|| format!("failed to write patched binary to {:?}", new_path))?;

        // ---- Update persisted state ---------------------------------------
        self.persisted.current_patch_number = patch_info.patch_number;
        self.persisted.boot_count = 0; // reset for next boot cycle
        self.save_state()?;

        self.update.transition(UpdatePhase::Done);
        info!(
            patch = patch_info.patch_number,
            "patch applied — will take effect on next launch"
        );
        Ok(())
    }

    /// Return the currently active patch number (0 = original release).
    pub fn current_patch(&self) -> i64 {
        self.persisted.current_patch_number
    }

    /// Called by the host app to signal a successful boot.
    pub fn report_boot_success(&mut self) -> Result<()> {
        self.boot.on_success();
        self.persisted.boot_count = 0;
        self.persisted.last_good_patch = self.persisted.current_patch_number;
        self.save_state()?;
        info!(
            patch = self.persisted.current_patch_number,
            "boot success reported"
        );
        Ok(())
    }

    // -- Internal helpers ---------------------------------------------------

    /// Load the binary that the next patch should be applied against.
    fn load_current_binary(&self, cfg: &CanopyConfig) -> Result<Vec<u8>> {
        if self.persisted.current_patch_number == 0 {
            // No prior patch — the "original" binary is the release asset.
            // By convention we look for `release.bin` in the patches dir.
            // The host app is responsible for placing it there on first run.
            let path = cfg.patches_dir().join("release.bin");
            if path.exists() {
                debug!(?path, "loading original release binary");
                std::fs::read(&path)
                    .with_context(|| format!("failed to read release binary at {:?}", path))
            } else {
                // If there's no release.bin yet we use an empty base — the
                // first patch must be a full snapshot in that case.
                warn!("release.bin not found — using empty base");
                Ok(Vec::new())
            }
        } else {
            let path = cfg
                .patches_dir()
                .join(format!("patch_{}.bin", self.persisted.current_patch_number));
            debug!(?path, "loading current patch binary");
            std::fs::read(&path)
                .with_context(|| format!("failed to read patch binary at {:?}", path))
        }
    }

    fn save_state(&self) -> Result<()> {
        let cfg = config::require_config()?;
        self.persisted
            .save(&cfg.state_file_path())
            .context("failed to persist state")
    }
}
