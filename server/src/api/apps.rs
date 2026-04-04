use axum::{
    extract::{Path, State},
    http::StatusCode,
    Extension, Json,
};
use sqlx::SqlitePool;
use std::sync::Arc;
use uuid::Uuid;

use crate::models::{App, CreateAppRequest, CreateAppResponse};
use crate::storage::StorageBackend;
use super::auth::{AuthenticatedApp, AuthenticatedUser};

/// Extracts the user_id from request extensions.
#[allow(dead_code)]
fn get_user_id(user: Option<&AuthenticatedUser>) -> Option<String> {
    user.map(|u| u.user_id.clone())
}

/// POST /api/v1/apps — Create a new app. Requires authentication.
pub async fn create_app(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Json(body): Json<CreateAppRequest>,
) -> Result<(StatusCode, Json<CreateAppResponse>), (StatusCode, Json<serde_json::Value>)> {
    let user_id = user.as_ref().map(|u| u.user_id.clone());

    // If no user token, check for legacy app key — but creating apps really needs a user
    if user_id.is_none() && app_auth.is_none() {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "Authentication required"})),
        ));
    }

    let id = Uuid::new_v4().to_string();
    let api_key = format!("cnpy_{}", Uuid::new_v4().to_string().replace('-', ""));
    let created_at = chrono::Utc::now().to_rfc3339();

    sqlx::query("INSERT INTO apps (id, name, api_key, user_id, created_at) VALUES (?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(&body.name)
        .bind(&api_key)
        .bind(&user_id)
        .bind(&created_at)
        .execute(&pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to create app: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to create app"})),
            )
        })?;

    tracing::info!("Created app '{}' with id {} for user {:?}", body.name, id, user_id);

    Ok((
        StatusCode::CREATED,
        Json(CreateAppResponse {
            id,
            name: body.name,
            api_key,
            created_at,
        }),
    ))
}

/// GET /api/v1/apps/:app_id — Get a single app by ID (api_key redacted).
pub async fn get_app(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Path(app_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let app: Option<App> =
        sqlx::query_as::<_, App>("SELECT * FROM apps WHERE id = ?")
            .bind(&app_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| {
                tracing::error!("Failed to get app: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({"error": "Failed to get app"})),
                )
            })?;

    match app {
        Some(app) => {
            // Check ownership: user must own the app, or legacy API key must match
            if let Some(ref u) = user {
                if app.user_id.as_deref() != Some(&u.user_id) {
                    return Err((
                        StatusCode::NOT_FOUND,
                        Json(serde_json::json!({"error": "App not found"})),
                    ));
                }
            } else if let Some(ref a) = app_auth {
                if a.app_id != app.id {
                    return Err((
                        StatusCode::NOT_FOUND,
                        Json(serde_json::json!({"error": "App not found"})),
                    ));
                }
            }

            let key_preview = if app.api_key.len() > 12 {
                format!("{}...", &app.api_key[..12])
            } else {
                "***".to_string()
            };
            Ok(Json(serde_json::json!({
                "id": app.id,
                "name": app.name,
                "api_key": key_preview,
                "created_at": app.created_at,
            })))
        }
        None => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "App not found"})),
        )),
    }
}

/// DELETE /api/v1/apps/:app_id — Delete an app and ALL associated data (cascade).
pub async fn delete_app(
    State(pool): State<SqlitePool>,
    State(storage): State<Arc<dyn StorageBackend>>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Path(app_id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    // Verify app exists and check ownership
    let app: Option<(String, Option<String>)> =
        sqlx::query_as::<_, (String, Option<String>)>("SELECT id, user_id FROM apps WHERE id = ?")
            .bind(&app_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| {
                tracing::error!("DB error: {}", e);
                (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Database error"})))
            })?;

    let (_, owner_id) = app.ok_or_else(|| {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "App not found"})))
    })?;

    // Ownership check
    if let Some(ref u) = user {
        if owner_id.as_deref() != Some(&u.user_id) {
            return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "App not found"}))));
        }
    } else if let Some(ref a) = app_auth {
        if a.app_id != app_id {
            return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "App not found"}))));
        }
    }

    // Cascade delete in a transaction (atomic)
    let mut tx = pool.begin().await.map_err(|e| {
        tracing::error!("Failed to begin transaction: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Database error"})))
    })?;

    sqlx::query("DELETE FROM rollouts WHERE patch_id IN (SELECT p.id FROM patches p JOIN releases r ON p.release_id = r.id WHERE r.app_id = ?)")
        .bind(&app_id).execute(&mut *tx).await.map_err(|e| {
        tracing::error!("Failed to delete rollouts: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to delete app data"})))
    })?;

    sqlx::query("DELETE FROM patches WHERE release_id IN (SELECT id FROM releases WHERE app_id = ?)")
        .bind(&app_id).execute(&mut *tx).await.map_err(|e| {
        tracing::error!("Failed to delete patches: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to delete app data"})))
    })?;

    sqlx::query("DELETE FROM releases WHERE app_id = ?")
        .bind(&app_id).execute(&mut *tx).await.map_err(|e| {
        tracing::error!("Failed to delete releases: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to delete app data"})))
    })?;

    sqlx::query("DELETE FROM device_reports WHERE app_id = ?")
        .bind(&app_id).execute(&mut *tx).await.map_err(|e| {
        tracing::error!("Failed to delete reports: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to delete app data"})))
    })?;

    sqlx::query("DELETE FROM feature_flags WHERE app_id = ?")
        .bind(&app_id).execute(&mut *tx).await.map_err(|e| {
        tracing::error!("Failed to delete flags: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to delete app data"})))
    })?;

    sqlx::query("DELETE FROM apps WHERE id = ?")
        .bind(&app_id).execute(&mut *tx).await.map_err(|e| {
        tracing::error!("Failed to delete app: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to delete app data"})))
    })?;

    tx.commit().await.map_err(|e| {
        tracing::error!("Failed to commit delete transaction: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to delete app"})))
    })?;

    if let Err(e) = storage.delete_dir(&app_id).await {
        tracing::warn!("Failed to delete storage for app {}: {}", app_id, e);
    }

    tracing::info!("Deleted app {} and all associated data", app_id);
    Ok(StatusCode::NO_CONTENT)
}

/// GET /api/v1/apps — List all apps for the authenticated user.
pub async fn list_apps(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
) -> Result<Json<Vec<serde_json::Value>>, (StatusCode, Json<serde_json::Value>)> {
    let apps: Vec<App> = if let Some(ref u) = user {
        // Token auth: show all apps owned by this user
        sqlx::query_as("SELECT * FROM apps WHERE user_id = ? ORDER BY created_at DESC")
            .bind(&u.user_id)
            .fetch_all(&pool)
            .await
    } else if let Some(ref a) = app_auth {
        // Legacy API key: show only the app matching the key
        sqlx::query_as("SELECT * FROM apps WHERE id = ? ORDER BY created_at DESC")
            .bind(&a.app_id)
            .fetch_all(&pool)
            .await
    } else {
        return Err((StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": "Authentication required"}))));
    }
    .map_err(|e| {
        tracing::error!("Failed to list apps: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to list apps"})),
        )
    })?;

    let mut result: Vec<serde_json::Value> = Vec::new();
    for app in apps {
        let key_preview = if app.api_key.len() > 12 {
            format!("{}...", &app.api_key[..12])
        } else {
            "***".to_string()
        };

        // Fetch release count and latest version
        let stats: Option<(i64, Option<String>)> = sqlx::query_as(
            "SELECT COUNT(*), MAX(version) FROM releases WHERE app_id = ?"
        )
        .bind(&app.id)
        .fetch_optional(&pool)
        .await
        .unwrap_or(None);

        let (release_count, latest_release) = stats.unwrap_or((0, None));

        result.push(serde_json::json!({
            "id": app.id,
            "name": app.name,
            "api_key": key_preview,
            "release_count": release_count,
            "latest_release": latest_release,
            "created_at": app.created_at,
        }));
    }

    Ok(Json(result))
}
