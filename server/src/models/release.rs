use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Release {
    pub id: String,
    pub app_id: String,
    pub version: String,
    pub platform: String,
    pub flutter_version: String,
    pub artifact_path: String,
    pub artifact_hash: String,
    pub public_key: Option<String>,
    pub size_bytes: i64,
    pub release_notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateReleaseMetadata {
    pub app_id: String,
    pub version: String,
    pub platform: String,
    pub flutter_version: String,
    pub public_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateReleaseNotes {
    pub release_notes: String,
}
