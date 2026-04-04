use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

/// Information about an available patch returned by the server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchInfo {
    /// Monotonically increasing patch number.
    pub patch_number: i64,
    /// Download URL for the compressed patch blob.
    pub download_url: String,
    /// Expected SHA-256 hex digest of the **compressed** patch blob.
    pub hash: String,
    /// Hex-encoded Ed25519 signature over the compressed patch blob.
    pub signature: String,
    /// Size in bytes of the compressed patch (informational / progress).
    #[serde(default)]
    pub size: u64,
}

/// Request body sent to the check endpoint.
#[derive(Debug, Serialize)]
struct CheckRequest {
    app_id: String,
    platform: String,
    release_version: String,
    current_patch: i64,
    device_id: String,
}

/// Server response wrapper for the check endpoint.
#[derive(Debug, Deserialize)]
struct CheckResponse {
    /// `true` when a new patch is available.
    #[serde(default)]
    update_available: bool,
    /// Present only when `update_available` is true.
    patch: Option<PatchInfo>,
}

/// Query the Canopy server for an available update.
///
/// Returns `Ok(Some(PatchInfo))` when there is a newer patch, `Ok(None)` when
/// the app is already up-to-date, or an error on network / server failure.
pub fn check_for_update(
    server_url: &str,
    app_id: &str,
    platform: &str,
    release_version: &str,
    current_patch: i64,
    device_id: &str,
) -> Result<Option<PatchInfo>> {
    let url = format!("{}/api/v1/check", server_url.trim_end_matches('/'));
    info!(%url, %app_id, %platform, %release_version, current_patch, "checking for update");

    let body = CheckRequest {
        app_id: app_id.to_string(),
        platform: platform.to_string(),
        release_version: release_version.to_string(),
        current_patch,
        device_id: device_id.to_string(),
    };

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .context("failed to build HTTP client")?;

    let response = client
        .post(&url)
        .json(&body)
        .send()
        .context("HTTP request to check endpoint failed")?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().unwrap_or_default();
        anyhow::bail!("check endpoint returned HTTP {status}: {text}");
    }

    let resp: CheckResponse = response
        .json()
        .context("failed to parse check response JSON")?;

    if resp.update_available {
        if let Some(patch) = resp.patch {
            info!(patch_number = patch.patch_number, "update available");
            Ok(Some(patch))
        } else {
            warn!("server said update_available=true but provided no patch info");
            Ok(None)
        }
    } else {
        debug!("no update available");
        Ok(None)
    }
}

/// Download a patch blob from the given URL, reporting progress via an
/// optional callback (0.0 .. 1.0).
pub fn download_patch(
    url: &str,
    expected_size: u64,
    progress_cb: Option<&dyn Fn(f32)>,
) -> Result<Vec<u8>> {
    info!(%url, expected_size, "downloading patch");

    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .context("failed to build HTTP client")?;

    let mut response = client
        .get(url)
        .send()
        .context("HTTP request to download patch failed")?;

    let status = response.status();
    if !status.is_success() {
        anyhow::bail!("download returned HTTP {status}");
    }

    // Use content-length header if available, fall back to the size from
    // PatchInfo.
    let total = response
        .content_length()
        .unwrap_or(expected_size)
        .max(1); // avoid div-by-zero

    let mut buf = Vec::with_capacity(total as usize);
    let mut downloaded: u64 = 0;
    let mut tmp = [0u8; 32_768];

    use std::io::Read;
    loop {
        let n = response.read(&mut tmp).context("read error during download")?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        downloaded += n as u64;

        if let Some(cb) = &progress_cb {
            let frac = (downloaded as f32 / total as f32).min(1.0);
            cb(frac);
        }
    }

    info!(bytes = buf.len(), "patch download complete");
    Ok(buf)
}
