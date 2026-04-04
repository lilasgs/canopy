use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RolloutRow {
    // rollout fields
    pub id: String,
    pub patch_id: String,
    pub percentage: i64,
    pub criteria: Option<String>,
    pub created_at: String,
    // joined fields
    pub patch_number: i64,
    pub patch_active: bool,
    pub release_version: String,
    pub platform: String,
    pub app_name: String,
    #[allow(dead_code)]
    pub app_id: String,
}

#[derive(Debug, Serialize)]
pub struct RolloutWithContext {
    pub id: String,
    pub patch_id: String,
    pub percentage: i64,
    pub criteria: Option<serde_json::Value>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
    pub patch_number: i64,
    pub release_version: String,
    pub platform: String,
    pub app_name: String,
}

impl From<RolloutRow> for RolloutWithContext {
    fn from(row: RolloutRow) -> Self {
        let status = if !row.patch_active {
            "paused"
        } else if row.percentage >= 100 {
            "complete"
        } else if row.percentage <= 0 {
            "paused"
        } else {
            "active"
        };

        let criteria = row
            .criteria
            .as_deref()
            .and_then(|c| serde_json::from_str(c).ok());

        RolloutWithContext {
            id: row.id,
            patch_id: row.patch_id,
            percentage: row.percentage,
            criteria,
            status: status.to_string(),
            created_at: row.created_at.clone(),
            updated_at: row.created_at, // rollouts table has no updated_at; use created_at
            patch_number: row.patch_number,
            release_version: row.release_version,
            platform: row.platform,
            app_name: row.app_name,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateRolloutRequest {
    pub percentage: Option<i64>,
    pub criteria: Option<serde_json::Value>,
}
