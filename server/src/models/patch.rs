use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Patch {
    pub id: String,
    pub release_id: String,
    pub number: i64,
    pub artifact_path: String,
    pub artifact_hash: String,
    pub signature: Option<String>,
    pub size_bytes: i64,
    pub channel: String,
    pub format: Option<String>,
    pub created_at: String,
    pub active: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreatePatchMetadata {
    pub release_id: String,
    pub channel: Option<String>,
    pub signature: Option<String>,
    pub format: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PatchCheckResponse {
    pub patch_available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub patch_number: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PatchCheckQuery {
    pub app_id: String,
    pub platform: String,
    pub release_version: String,
    pub patch_number: Option<i64>,
    pub device_id: String,
    pub channel: Option<String>,
}
