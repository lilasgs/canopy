use axum::{
    extract::{Path, State},
    http::StatusCode,
    Extension, Json,
};
use sqlx::SqlitePool;
use uuid::Uuid;

use super::auth::AuthenticatedUser;
use crate::models::CreateDeviceReport;

#[derive(sqlx::FromRow)]
struct ActivityRow {
    event_type: String,
    device_id: String,
    platform: String,
    release_version: String,
    patch_number: Option<i64>,
    arch: Option<String>,
    device_model: Option<String>,
    created_at: String,
}

#[derive(sqlx::FromRow)]
struct ExportRow {
    device_id: String,
    platform: String,
    release_version: String,
    event_type: String,
    patch_number: Option<i64>,
    created_at: String,
    arch: Option<String>,
    os_version: Option<String>,
    device_model: Option<String>,
    flutter_engine: Option<String>,
    #[allow(dead_code)]
    metadata: Option<String>,
}

/// Helper: build the user's app filter clause.
fn user_app_filter(user_id: &Option<String>) -> (String, Option<String>) {
    match user_id {
        Some(uid) => (
            "app_id IN (SELECT id FROM apps WHERE user_id = ?)".to_string(),
            Some(uid.clone()),
        ),
        None => ("1=1".to_string(), None),
    }
}

/// GET /api/v1/analytics — Aggregated stats for the authenticated user.
pub async fn get_analytics(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user_id = user.map(|u| u.user_id.clone());
    build_analytics(&pool, &user_id, None).await
}

/// GET /api/v1/analytics/app/:app_id — Per-app analytics.
pub async fn get_app_analytics(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    Path(app_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let user_id = user.map(|u| u.user_id.clone());

    // Verify ownership
    if let Some(ref uid) = user_id {
        let owned: Option<(String,)> =
            sqlx::query_as("SELECT id FROM apps WHERE id = ? AND user_id = ?")
                .bind(&app_id)
                .bind(uid)
                .fetch_optional(&pool)
                .await
                .unwrap_or(None);
        if owned.is_none() {
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({"error": "App not found"})),
            ));
        }
    }

    build_analytics(&pool, &user_id, Some(&app_id)).await
}

/// GET /api/v1/analytics/release/:release_id — Per-release analytics.
pub async fn get_release_analytics(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    Path(release_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    // Get release info
    let release: Option<(String, String, String)> = sqlx::query_as(
        "SELECT app_id, version, platform FROM releases WHERE id = ?",
    )
    .bind(&release_id)
    .fetch_optional(&pool)
    .await
    .unwrap_or(None);

    let (app_id, version, platform) = release.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Release not found"})),
        )
    })?;

    // Verify ownership
    if let Some(ref u) = user {
        let owned: Option<(String,)> =
            sqlx::query_as("SELECT id FROM apps WHERE id = ? AND user_id = ?")
                .bind(&app_id)
                .bind(&u.user_id)
                .fetch_optional(&pool)
                .await
                .unwrap_or(None);
        if owned.is_none() {
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({"error": "Release not found"})),
            ));
        }
    }

    // Total devices on this release version
    let total_devices: (i64,) = sqlx::query_as(
        "SELECT COUNT(DISTINCT device_id) FROM device_reports WHERE app_id = ? AND release_version = ?",
    )
    .bind(&app_id)
    .bind(&version)
    .fetch_one(&pool)
    .await
    .unwrap_or((0,));

    // Devices per patch number on this release
    let devices_per_patch: Vec<(Option<i64>, i64)> = sqlx::query_as(
        "SELECT COALESCE(patch_number, 0) as pn, COUNT(DISTINCT device_id) as cnt \
         FROM device_reports \
         WHERE app_id = ? AND release_version = ? \
         AND event_type IN ('boot_success', 'app_open') \
         AND created_at >= DATE('now', '-7 days') \
         GROUP BY pn ORDER BY pn",
    )
    .bind(&app_id)
    .bind(&version)
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    // Patch success/failure for this release
    let success_rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT event_type, COUNT(*) as cnt FROM device_reports \
         WHERE app_id = ? AND release_version = ? \
         AND event_type IN ('update_applied', 'update_failed') \
         GROUP BY event_type",
    )
    .bind(&app_id)
    .bind(&version)
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    let mut applied: i64 = 0;
    let mut failed: i64 = 0;
    for (evt, cnt) in &success_rows {
        match evt.as_str() {
            "update_applied" => applied = *cnt,
            "update_failed" => failed = *cnt,
            _ => {}
        }
    }

    // Adoption timeline for this release (last 30 days)
    let timeline_rows: Vec<(String, Option<i64>, i64)> = sqlx::query_as(
        "SELECT DATE(created_at) as day, COALESCE(patch_number, 0) as pn, COUNT(DISTINCT device_id) as cnt \
         FROM device_reports \
         WHERE app_id = ? AND release_version = ? \
         AND event_type IN ('boot_success', 'update_applied', 'app_open') \
         AND created_at >= DATE('now', '-30 days') \
         GROUP BY day, pn ORDER BY day",
    )
    .bind(&app_id)
    .bind(&version)
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    let mut timeline: Vec<serde_json::Value> = Vec::new();
    let mut current_date = String::new();
    let mut patches_map: serde_json::Map<String, serde_json::Value> = serde_json::Map::new();
    let mut day_total: i64 = 0;

    for (day, pn, cnt) in &timeline_rows {
        if *day != current_date {
            if !current_date.is_empty() {
                timeline.push(serde_json::json!({
                    "date": current_date,
                    "patches": patches_map.clone(),
                    "devices": day_total,
                }));
            }
            current_date = day.clone();
            patches_map = serde_json::Map::new();
            day_total = 0;
        }
        patches_map.insert(pn.unwrap_or(0).to_string(), serde_json::json!(cnt));
        day_total += cnt;
    }
    if !current_date.is_empty() {
        timeline.push(serde_json::json!({
            "date": current_date,
            "patches": patches_map,
            "devices": day_total,
        }));
    }

    // Devices by arch for this release
    let devices_by_arch: Vec<(String, i64)> = sqlx::query_as(
        "SELECT arch, COUNT(DISTINCT device_id) as cnt FROM device_reports \
         WHERE app_id = ? AND release_version = ? AND arch != '' \
         GROUP BY arch ORDER BY cnt DESC",
    )
    .bind(&app_id)
    .bind(&version)
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    // Recent events for this release
    let activity_rows: Vec<ActivityRow> = sqlx::query_as(
        "SELECT event_type, device_id, platform, release_version, patch_number, arch, device_model, created_at \
         FROM device_reports WHERE app_id = ? AND release_version = ? \
         ORDER BY created_at DESC LIMIT 30",
    )
    .bind(&app_id)
    .bind(&version)
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    let recent_activity: Vec<serde_json::Value> = activity_rows
        .iter()
        .map(|row| {
            serde_json::json!({
                "event_type": row.event_type,
                "device_id": row.device_id,
                "platform": row.platform,
                "patch_number": row.patch_number,
                "device_model": row.device_model,
                "timestamp": row.created_at,
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "release_id": release_id,
        "app_id": app_id,
        "version": version,
        "platform": platform,
        "total_devices": total_devices.0,
        "devices_per_patch": devices_per_patch.iter().map(|(pn, cnt)| {
            serde_json::json!({"patch": pn.unwrap_or(0), "devices": cnt})
        }).collect::<Vec<_>>(),
        "devices_by_arch": devices_by_arch.iter().map(|(a, c)| serde_json::json!({"arch": a, "count": c})).collect::<Vec<_>>(),
        "patch_success_rate": { "applied": applied, "failed": failed },
        "adoption_timeline": timeline,
        "recent_activity": recent_activity,
    })))
}

async fn build_analytics(
    pool: &SqlitePool,
    user_id: &Option<String>,
    app_id: Option<&str>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let (app_filter, filter_bind) = if let Some(aid) = app_id {
        ("app_id = ?".to_string(), Some(aid.to_string()))
    } else {
        user_app_filter(user_id)
    };

    // Total counts
    let total_apps: (i64,) = if let Some(ref uid) = user_id {
        sqlx::query_as("SELECT COUNT(*) FROM apps WHERE user_id = ?")
            .bind(uid)
            .fetch_one(pool)
            .await
    } else {
        sqlx::query_as("SELECT COUNT(*) FROM apps")
            .fetch_one(pool)
            .await
    }
    .unwrap_or((0,));

    let q = format!(
        "SELECT COUNT(*) FROM releases WHERE app_id IN (SELECT id FROM apps WHERE {})",
        if app_id.is_some() {
            "id = ?"
        } else if user_id.is_some() {
            "user_id = ?"
        } else {
            "1=1"
        }
    );
    let total_releases: (i64,) = if let Some(ref fb) = filter_bind {
        sqlx::query_as(&q).bind(fb).fetch_one(pool).await
    } else {
        sqlx::query_as(&q).fetch_one(pool).await
    }
    .unwrap_or((0,));

    let q = format!(
        "SELECT COUNT(*) FROM patches WHERE release_id IN (SELECT id FROM releases WHERE app_id IN (SELECT id FROM apps WHERE {}))",
        if app_id.is_some() { "id = ?" } else if user_id.is_some() { "user_id = ?" } else { "1=1" }
    );
    let total_patches: (i64,) = if let Some(ref fb) = filter_bind {
        sqlx::query_as(&q).bind(fb).fetch_one(pool).await
    } else {
        sqlx::query_as(&q).fetch_one(pool).await
    }
    .unwrap_or((0,));

    let q = format!(
        "SELECT COUNT(DISTINCT device_id) FROM device_reports WHERE {}",
        app_filter
    );
    let total_devices: (i64,) = if let Some(ref fb) = filter_bind {
        sqlx::query_as(&q).bind(fb).fetch_one(pool).await
    } else {
        sqlx::query_as(&q).fetch_one(pool).await
    }
    .unwrap_or((0,));

    // Devices by architecture
    let q = format!(
        "SELECT arch, COUNT(DISTINCT device_id) as cnt FROM device_reports WHERE {} AND arch != '' GROUP BY arch ORDER BY cnt DESC",
        app_filter
    );
    let devices_by_arch: Vec<(String, i64)> = if let Some(ref fb) = filter_bind {
        sqlx::query_as(&q).bind(fb).fetch_all(pool).await
    } else {
        sqlx::query_as(&q).fetch_all(pool).await
    }
    .unwrap_or_default();

    // Devices by release version
    let q = format!(
        "SELECT release_version, COUNT(DISTINCT device_id) as cnt FROM device_reports WHERE {} GROUP BY release_version ORDER BY cnt DESC",
        app_filter
    );
    let devices_by_release: Vec<(String, i64)> = if let Some(ref fb) = filter_bind {
        sqlx::query_as(&q).bind(fb).fetch_all(pool).await
    } else {
        sqlx::query_as(&q).fetch_all(pool).await
    }
    .unwrap_or_default();

    // Adoption timeline — daily unique devices per patch (last 30 days)
    let q = format!(
        "SELECT DATE(created_at) as day, COALESCE(patch_number, 0) as pn, COUNT(DISTINCT device_id) as cnt \
         FROM device_reports \
         WHERE {} AND event_type IN ('boot_success', 'update_applied', 'app_open') \
         AND created_at >= DATE('now', '-30 days') \
         GROUP BY day, pn ORDER BY day",
        app_filter
    );
    let timeline_rows: Vec<(String, i64, i64)> = if let Some(ref fb) = filter_bind {
        sqlx::query_as(&q).bind(fb).fetch_all(pool).await
    } else {
        sqlx::query_as(&q).fetch_all(pool).await
    }
    .unwrap_or_default();

    // Build adoption timeline as [{date, patches: {0: 40, 1: 60}, total: 100}]
    let mut timeline: Vec<serde_json::Value> = Vec::new();
    let mut current_date = String::new();
    let mut patches_map: serde_json::Map<String, serde_json::Value> = serde_json::Map::new();
    let mut day_total: i64 = 0;

    for (day, pn, cnt) in &timeline_rows {
        if *day != current_date {
            if !current_date.is_empty() {
                timeline.push(serde_json::json!({
                    "date": current_date,
                    "patches": patches_map.clone(),
                    "devices": day_total,
                }));
            }
            current_date = day.clone();
            patches_map = serde_json::Map::new();
            day_total = 0;
        }
        patches_map.insert(pn.to_string(), serde_json::json!(cnt));
        day_total += cnt;
    }
    if !current_date.is_empty() {
        timeline.push(serde_json::json!({
            "date": current_date,
            "patches": patches_map,
            "devices": day_total,
        }));
    }

    // Patch success rate
    let q = format!(
        "SELECT event_type, COUNT(*) as cnt FROM device_reports WHERE {} AND event_type IN ('update_applied', 'update_failed') GROUP BY event_type",
        app_filter
    );
    let success_rows: Vec<(String, i64)> = if let Some(ref fb) = filter_bind {
        sqlx::query_as(&q).bind(fb).fetch_all(pool).await
    } else {
        sqlx::query_as(&q).fetch_all(pool).await
    }
    .unwrap_or_default();

    let mut applied: i64 = 0;
    let mut failed: i64 = 0;
    for (evt, cnt) in &success_rows {
        match evt.as_str() {
            "update_applied" => applied = *cnt,
            "update_failed" => failed = *cnt,
            _ => {}
        }
    }

    // Recent activity (last 50 events)
    let q = format!(
        "SELECT event_type, device_id, platform, release_version, patch_number, arch, device_model, created_at \
         FROM device_reports WHERE {} ORDER BY created_at DESC LIMIT 50",
        app_filter
    );
    let activity_rows: Vec<ActivityRow> = if let Some(ref fb) = filter_bind {
        sqlx::query_as(&q).bind(fb).fetch_all(pool).await
    } else {
        sqlx::query_as(&q).fetch_all(pool).await
    }
    .unwrap_or_default();

    let recent_activity: Vec<serde_json::Value> = activity_rows
        .iter()
        .map(|row| {
            let (evt, dev, plat, ver, pn, arch, model, ts) = (
                &row.event_type,
                &row.device_id,
                &row.platform,
                &row.release_version,
                row.patch_number,
                &row.arch,
                &row.device_model,
                &row.created_at,
            );
            let desc = match evt.as_str() {
                "boot_success" => format!(
                    "Device {} booted v{} (patch {})",
                    dev,
                    ver,
                    pn.unwrap_or(0)
                ),
                "update_applied" => format!(
                    "Device {} applied patch {} on v{}",
                    dev,
                    pn.unwrap_or(0),
                    ver
                ),
                "update_failed" => format!("Device {} failed to update on v{}", dev, ver),
                "app_open" => format!("Device {} opened app v{}", dev, ver),
                "patch_downloaded" => format!(
                    "Device {} downloaded patch {} for v{}",
                    dev,
                    pn.unwrap_or(0),
                    ver
                ),
                "patch_rollback" => format!(
                    "Device {} rolled back patch {} on v{}",
                    dev,
                    pn.unwrap_or(0),
                    ver
                ),
                other => format!("Device {} event '{}' on v{}", dev, other, ver),
            };
            serde_json::json!({
                "id": format!("{}-{}", dev, ts),
                "type": evt,
                "description": desc,
                "device_id": dev,
                "platform": plat,
                "release_version": ver,
                "patch_number": pn,
                "arch": arch,
                "device_model": model,
                "timestamp": ts,
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "total_apps": total_apps.0,
        "total_releases": total_releases.0,
        "total_patches": total_patches.0,
        "total_devices": total_devices.0,
        "devices_by_arch": devices_by_arch.iter().map(|(a, c)| serde_json::json!({"arch": a, "count": c})).collect::<Vec<_>>(),
        "devices_by_release": devices_by_release.iter().map(|(v, c)| serde_json::json!({"version": v, "count": c})).collect::<Vec<_>>(),
        "adoption_timeline": timeline,
        "recent_activity": recent_activity,
        "patch_success_rate": {
            "applied": applied,
            "failed": failed,
        },
        "health_status": {
            "server": "healthy",
            "storage": "healthy",
            "uptime": 99.9,
            "version": "0.2.0"
        }
    })))
}

/// POST /api/v1/analytics — Receive a device event report.
pub async fn report_event(
    State(pool): State<SqlitePool>,
    Json(body): Json<CreateDeviceReport>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    let id = Uuid::new_v4().to_string();
    let created_at = chrono::Utc::now().to_rfc3339();
    let metadata_str = body.metadata.map(|v| v.to_string());

    sqlx::query(
        "INSERT INTO device_reports (id, app_id, device_id, platform, release_version, patch_number, event_type, metadata, arch, os_version, device_model, flutter_engine, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(&id)
    .bind(&body.app_id)
    .bind(&body.device_id)
    .bind(&body.platform)
    .bind(&body.release_version)
    .bind(body.patch_number)
    .bind(&body.event_type)
    .bind(&metadata_str)
    .bind(body.arch.unwrap_or_default())
    .bind(body.os_version.unwrap_or_default())
    .bind(body.device_model.unwrap_or_default())
    .bind(body.flutter_engine.unwrap_or_default())
    .bind(&created_at)
    .execute(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Failed to insert device report: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to record event"})),
        )
    })?;

    Ok(StatusCode::CREATED)
}

/// GET /api/v1/analytics/app/:app_id/export — Export analytics as CSV.
pub async fn export_analytics(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    Path(app_id): Path<String>,
) -> Result<(StatusCode, [(String, String); 2], String), (StatusCode, Json<serde_json::Value>)> {
    // Verify ownership
    if let Some(ref u) = user {
        let owned: Option<(String,)> =
            sqlx::query_as("SELECT id FROM apps WHERE id = ? AND user_id = ?")
                .bind(&app_id)
                .bind(&u.user_id)
                .fetch_optional(&pool)
                .await
                .unwrap_or(None);
        if owned.is_none() {
            return Err((
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({"error": "App not found"})),
            ));
        }
    }

    let rows: Vec<ExportRow> = sqlx::query_as(
        "SELECT device_id, platform, release_version, event_type, patch_number, created_at, arch, os_version, device_model, flutter_engine, metadata \
         FROM device_reports WHERE app_id = ? ORDER BY created_at DESC",
    )
    .bind(&app_id)
    .fetch_all(&pool)
    .await
    .unwrap_or_default();

    let mut csv = String::from("device_id,platform,release_version,event_type,patch_number,arch,os_version,device_model,flutter_engine,created_at\n");
    for row in &rows {
        let (did, plat, ver, evt, pn, ts, arch, osv, model, fe) = (
            &row.device_id,
            &row.platform,
            &row.release_version,
            &row.event_type,
            row.patch_number,
            &row.created_at,
            &row.arch,
            &row.os_version,
            &row.device_model,
            &row.flutter_engine,
        );
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{}\n",
            did,
            plat,
            ver,
            evt,
            pn.map_or_else(String::new, |n| n.to_string()),
            arch.as_deref().unwrap_or(""),
            osv.as_deref().unwrap_or(""),
            model.as_deref().unwrap_or(""),
            fe.as_deref().unwrap_or(""),
            ts,
        ));
    }

    Ok((
        StatusCode::OK,
        [
            ("Content-Type".to_string(), "text/csv".to_string()),
            (
                "Content-Disposition".to_string(),
                format!("attachment; filename=\"canopy-analytics-{}.csv\"", app_id),
            ),
        ],
        csv,
    ))
}
