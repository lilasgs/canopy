use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use sqlx::SqlitePool;

use crate::models::{PatchCheckQuery, PatchCheckResponse};
use crate::rollout::RolloutEngine;

/// GET /api/v1/check — Device patch check endpoint. Called on every app launch.
///
/// This is the hottest endpoint. It must be fast. The query:
/// 1. Find the release matching (app_id, release_version, platform)
/// 2. Find the latest active patch for that release + channel
/// 3. If there's a newer patch than what the device has, check rollout eligibility
/// 4. Return the result
pub async fn check_for_patch(
    State(pool): State<SqlitePool>,
    Query(params): Query<PatchCheckQuery>,
) -> Result<Json<PatchCheckResponse>, (StatusCode, Json<serde_json::Value>)> {
    let channel = params.channel.as_deref().unwrap_or("stable");
    let current_patch = params.patch_number.unwrap_or(0);

    // Single query to find the latest active patch for this app+version+platform+channel,
    // joined with its rollout rules. This avoids multiple round trips.
    let row: Option<PatchRow> = sqlx::query_as(
        r#"
        SELECT
            p.id as patch_id,
            p.number as patch_number,
            p.artifact_hash,
            p.size_bytes,
            p.format as patch_format,
            r.percentage as rollout_percentage,
            r.criteria as rollout_criteria
        FROM patches p
        INNER JOIN releases rel ON p.release_id = rel.id
        LEFT JOIN rollouts r ON r.patch_id = p.id
        WHERE rel.app_id = ?
          AND rel.version = ?
          AND rel.platform = ?
          AND p.channel = ?
          AND p.active = 1
        ORDER BY p.number DESC
        LIMIT 1
        "#,
    )
    .bind(&params.app_id)
    .bind(&params.release_version)
    .bind(&params.platform)
    .bind(channel)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Check query failed: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Database error"})),
        )
    })?;

    let row = match row {
        Some(r) => r,
        None => {
            return Ok(Json(PatchCheckResponse {
                patch_available: false,
                patch_number: None,
                download_url: None,
                hash: None,
                size_bytes: None,
                format: None,
            }));
        }
    };

    // No newer patch
    if row.patch_number <= current_patch {
        return Ok(Json(PatchCheckResponse {
            patch_available: false,
            patch_number: None,
            download_url: None,
            hash: None,
            size_bytes: None,
            format: None,
        }));
    }

    // Evaluate rollout percentage
    let percentage = row.rollout_percentage.unwrap_or(100);
    if !RolloutEngine::should_receive_patch(&row.patch_id, &params.device_id, percentage) {
        return Ok(Json(PatchCheckResponse {
            patch_available: false,
            patch_number: None,
            download_url: None,
            hash: None,
            size_bytes: None,
            format: None,
        }));
    }

    // Evaluate criteria
    if !RolloutEngine::evaluate_criteria(
        row.rollout_criteria.as_deref(),
        &params.platform,
        &params.release_version,
        &params.device_id,
    ) {
        return Ok(Json(PatchCheckResponse {
            patch_available: false,
            patch_number: None,
            download_url: None,
            hash: None,
            size_bytes: None,
            format: None,
        }));
    }

    Ok(Json(PatchCheckResponse {
        patch_available: true,
        patch_number: Some(row.patch_number),
        download_url: Some(format!("/api/v1/download/{}", row.patch_id)),
        hash: Some(row.artifact_hash),
        size_bytes: Some(row.size_bytes),
        format: row.patch_format,
    }))
}

#[derive(Debug, sqlx::FromRow)]
struct PatchRow {
    patch_id: String,
    patch_number: i64,
    artifact_hash: String,
    size_bytes: i64,
    patch_format: Option<String>,
    rollout_percentage: Option<i64>,
    rollout_criteria: Option<String>,
}
