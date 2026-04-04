use axum::{
    extract::{Query, State},
    http::StatusCode,
    Extension, Json,
};
use serde::Deserialize;
use sqlx::SqlitePool;

use super::auth::AuthenticatedUser;

#[derive(Debug, Deserialize)]
pub struct DevicesQuery {
    pub page: Option<i64>,
    pub per_page: Option<i64>,
    pub platform: Option<String>,
    pub arch: Option<String>,
    pub app_id: Option<String>,
}

/// GET /api/v1/devices — List unique devices with latest state.
pub async fn list_devices(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    Query(params): Query<DevicesQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let page = params.page.unwrap_or(1).max(1);
    let per_page = params.per_page.unwrap_or(50).clamp(1, 200);
    let offset = (page - 1) * per_page;

    let user_id = user.map(|u| u.user_id.clone());

    // Build WHERE clause
    let mut conditions = Vec::new();
    let mut binds: Vec<String> = Vec::new();

    if let Some(ref uid) = user_id {
        conditions.push("app_id IN (SELECT id FROM apps WHERE user_id = ?)".to_string());
        binds.push(uid.clone());
    }
    if let Some(ref plat) = params.platform {
        conditions.push("platform = ?".to_string());
        binds.push(plat.clone());
    }
    if let Some(ref arch) = params.arch {
        conditions.push("arch = ?".to_string());
        binds.push(arch.clone());
    }
    if let Some(ref aid) = params.app_id {
        conditions.push("app_id = ?".to_string());
        binds.push(aid.clone());
    }

    let where_clause = if conditions.is_empty() {
        "1=1".to_string()
    } else {
        conditions.join(" AND ")
    };

    // Count total
    let count_q = format!(
        "SELECT COUNT(DISTINCT device_id) FROM device_reports WHERE {}",
        where_clause
    );
    let mut count_query = sqlx::query_as::<_, (i64,)>(&count_q);
    for b in &binds {
        count_query = count_query.bind(b);
    }
    let total: (i64,) = count_query.fetch_one(&pool).await.unwrap_or((0,));

    // Fetch devices
    let q = format!(
        "SELECT device_id, platform, \
         COALESCE(MAX(CASE WHEN arch != '' THEN arch END), '') as arch, \
         COALESCE(MAX(CASE WHEN os_version != '' THEN os_version END), '') as os_version, \
         COALESCE(MAX(CASE WHEN device_model != '' THEN device_model END), '') as device_model, \
         MAX(release_version) as release_version, \
         MAX(patch_number) as patch_number, \
         MAX(created_at) as last_seen, \
         app_id \
         FROM device_reports WHERE {} \
         GROUP BY device_id \
         ORDER BY last_seen DESC \
         LIMIT ? OFFSET ?",
        where_clause
    );

    let mut query =
        sqlx::query_as::<_, (String, String, String, String, String, String, Option<i64>, String, String)>(&q);
    for b in &binds {
        query = query.bind(b);
    }
    query = query.bind(per_page).bind(offset);

    let rows = query.fetch_all(&pool).await.unwrap_or_default();

    let devices: Vec<serde_json::Value> = rows
        .iter()
        .map(
            |(device_id, platform, arch, os_version, device_model, release_version, patch_number, last_seen, app_id)| {
                serde_json::json!({
                    "device_id": device_id,
                    "platform": platform,
                    "arch": arch,
                    "os_version": os_version,
                    "device_model": device_model,
                    "release_version": release_version,
                    "patch_number": patch_number,
                    "last_seen": last_seen,
                    "app_id": app_id,
                })
            },
        )
        .collect();

    Ok(Json(serde_json::json!({
        "devices": devices,
        "total": total.0,
        "page": page,
        "per_page": per_page,
    })))
}
