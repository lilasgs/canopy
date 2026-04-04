use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[allow(dead_code)]
pub struct DeviceReport {
    pub id: String,
    pub app_id: String,
    pub device_id: String,
    pub platform: String,
    pub release_version: String,
    pub patch_number: Option<i64>,
    pub event_type: String,
    pub metadata: Option<String>,
    pub arch: Option<String>,
    pub os_version: Option<String>,
    pub device_model: Option<String>,
    pub flutter_engine: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateDeviceReport {
    pub app_id: String,
    pub device_id: String,
    pub platform: String,
    pub release_version: String,
    pub patch_number: Option<i64>,
    pub event_type: String,
    pub metadata: Option<serde_json::Value>,
    pub arch: Option<String>,
    pub os_version: Option<String>,
    pub device_model: Option<String>,
    pub flutter_engine: Option<String>,
}
