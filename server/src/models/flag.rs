use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct FeatureFlag {
    pub id: String,
    pub app_id: String,
    pub key: String,
    pub enabled: bool,
    pub criteria: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct FeatureFlagResponse {
    pub key: String,
    pub enabled: bool,
}
