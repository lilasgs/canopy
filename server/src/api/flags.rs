use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use sqlx::SqlitePool;

use crate::models::{FeatureFlag, FeatureFlagResponse};
use crate::rollout::RolloutEngine;

#[derive(Debug, Deserialize)]
pub struct FlagQuery {
    pub platform: Option<String>,
    pub release_version: Option<String>,
    pub device_id: Option<String>,
}

/// GET /api/v1/flags/:app_id — Get feature flags for an app.
///
/// Optional query params for criteria evaluation:
///   ?platform=android&release_version=1.2.0&device_id=abc123
///
/// When all three are provided, flags with criteria are evaluated
/// and only matching flags are returned. Without them, all enabled
/// flags are returned (backward-compatible).
pub async fn get_flags(
    State(pool): State<SqlitePool>,
    Path(app_id): Path<String>,
    Query(query): Query<FlagQuery>,
) -> Result<Json<Vec<FeatureFlagResponse>>, (StatusCode, Json<serde_json::Value>)> {
    let flags: Vec<FeatureFlag> = sqlx::query_as(
        "SELECT * FROM feature_flags WHERE app_id = ? ORDER BY key ASC",
    )
    .bind(&app_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch feature flags: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to fetch flags"})),
        )
    })?;

    let should_evaluate = query.platform.is_some()
        && query.release_version.is_some()
        && query.device_id.is_some();

    let response: Vec<FeatureFlagResponse> = flags
        .into_iter()
        .filter(|f| {
            if !should_evaluate {
                return true;
            }
            RolloutEngine::evaluate_criteria(
                f.criteria.as_deref(),
                query.platform.as_deref().unwrap_or_default(),
                query.release_version.as_deref().unwrap_or_default(),
                query.device_id.as_deref().unwrap_or_default(),
            )
        })
        .map(|f| FeatureFlagResponse {
            key: f.key,
            enabled: f.enabled,
        })
        .collect();

    Ok(Json(response))
}
