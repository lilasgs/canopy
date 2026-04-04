use axum::{
    extract::{Extension, Path, State},
    http::StatusCode,
    Json,
};
use sqlx::SqlitePool;

use super::auth::{AuthenticatedApp, AuthenticatedUser};
use crate::models::rollout::{RolloutRow, RolloutWithContext, UpdateRolloutRequest};

/// GET /api/v1/rollouts — List all rollouts for the authenticated user.
pub async fn list_rollouts(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    _app_auth: Option<Extension<AuthenticatedApp>>,
) -> Result<Json<Vec<RolloutWithContext>>, (StatusCode, Json<serde_json::Value>)> {
    let user = user.ok_or_else(|| {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "Authentication required"})),
        )
    })?;

    let rows: Vec<RolloutRow> = sqlx::query_as(
        r#"
        SELECT
            ro.id,
            ro.patch_id,
            ro.percentage,
            ro.criteria,
            ro.created_at,
            p.number AS patch_number,
            p.active AS patch_active,
            r.version AS release_version,
            r.platform,
            a.name AS app_name,
            a.id AS app_id
        FROM rollouts ro
        JOIN patches p ON ro.patch_id = p.id
        JOIN releases r ON p.release_id = r.id
        JOIN apps a ON r.app_id = a.id
        WHERE a.user_id = ?
        ORDER BY ro.created_at DESC
        "#,
    )
    .bind(&user.user_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch rollouts: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to fetch rollouts"})),
        )
    })?;

    let rollouts: Vec<RolloutWithContext> = rows.into_iter().map(Into::into).collect();
    Ok(Json(rollouts))
}

/// PUT /api/v1/patches/:patch_id/rollout — Update rollout percentage and/or criteria.
pub async fn update_rollout(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Path(patch_id): Path<String>,
    Json(body): Json<UpdateRolloutRequest>,
) -> Result<Json<RolloutWithContext>, (StatusCode, Json<serde_json::Value>)> {
    // Verify ownership through patch → release → app chain
    let app_id: Option<(String,)> = sqlx::query_as(
        r#"
        SELECT a.id
        FROM patches p
        JOIN releases r ON p.release_id = r.id
        JOIN apps a ON r.app_id = a.id
        WHERE p.id = ?
        "#,
    )
    .bind(&patch_id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Database error"})),
        )
    })?;

    let (app_id,) = app_id.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Patch not found"})),
        )
    })?;

    super::ownership::verify_app_ownership(&pool, &app_id, &user, &app_auth).await?;

    // Update rollout fields
    if let Some(percentage) = body.percentage {
        let pct = percentage.clamp(0, 100);
        sqlx::query("UPDATE rollouts SET percentage = ? WHERE patch_id = ?")
            .bind(pct)
            .bind(&patch_id)
            .execute(&pool)
            .await
            .map_err(|e| {
                tracing::error!("Failed to update rollout percentage: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({"error": "Failed to update rollout"})),
                )
            })?;
    }

    if let Some(ref criteria) = body.criteria {
        let criteria_str = serde_json::to_string(criteria).unwrap_or_default();
        sqlx::query("UPDATE rollouts SET criteria = ? WHERE patch_id = ?")
            .bind(&criteria_str)
            .bind(&patch_id)
            .execute(&pool)
            .await
            .map_err(|e| {
                tracing::error!("Failed to update rollout criteria: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({"error": "Failed to update rollout"})),
                )
            })?;
    }

    // Return updated rollout
    let row: RolloutRow = sqlx::query_as(
        r#"
        SELECT
            ro.id,
            ro.patch_id,
            ro.percentage,
            ro.criteria,
            ro.created_at,
            p.number AS patch_number,
            p.active AS patch_active,
            r.version AS release_version,
            r.platform,
            a.name AS app_name,
            a.id AS app_id
        FROM rollouts ro
        JOIN patches p ON ro.patch_id = p.id
        JOIN releases r ON p.release_id = r.id
        JOIN apps a ON r.app_id = a.id
        WHERE ro.patch_id = ?
        "#,
    )
    .bind(&patch_id)
    .fetch_one(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Failed to fetch updated rollout: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to fetch rollout"})),
        )
    })?;

    Ok(Json(row.into()))
}
