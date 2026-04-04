use axum::{http::StatusCode, Extension, Json};
use sqlx::SqlitePool;

use super::auth::{AuthenticatedApp, AuthenticatedUser};

/// Extracts the user_id from request extensions.
/// Returns the user_id if Bearer token auth, or None for legacy API key auth.
#[allow(dead_code)]
pub fn get_user_id(
    user: &Option<Extension<AuthenticatedUser>>,
) -> Option<String> {
    user.as_ref().map(|u| u.user_id.clone())
}

/// Verifies that the authenticated user owns the given app.
/// For Bearer token auth: checks apps.user_id matches.
/// For legacy API key auth: checks that the key matches the app.
pub async fn verify_app_ownership(
    pool: &SqlitePool,
    app_id: &str,
    user: &Option<Extension<AuthenticatedUser>>,
    app_auth: &Option<Extension<AuthenticatedApp>>,
) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    if let Some(ref u) = user {
        let owner: Option<(Option<String>,)> = sqlx::query_as(
            "SELECT user_id FROM apps WHERE id = ?",
        )
        .bind(app_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| {
            (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Database error"})))
        })?;

        match owner {
            Some((Some(ref owner_id),)) if owner_id == &u.user_id => Ok(()),
            Some((None,)) => Ok(()), // Legacy app without owner — allow access
            _ => Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "App not found"})))),
        }
    } else if let Some(ref a) = app_auth {
        if a.app_id == app_id {
            Ok(())
        } else {
            Err((StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "App not found"}))))
        }
    } else {
        Err((StatusCode::UNAUTHORIZED, Json(serde_json::json!({"error": "Authentication required"}))))
    }
}

/// Verifies ownership of a release by looking up its app_id, then checking app ownership.
/// Returns the app_id on success.
pub async fn verify_release_ownership(
    pool: &SqlitePool,
    release_id: &str,
    user: &Option<Extension<AuthenticatedUser>>,
    app_auth: &Option<Extension<AuthenticatedApp>>,
) -> Result<String, (StatusCode, Json<serde_json::Value>)> {
    let release: Option<(String,)> = sqlx::query_as(
        "SELECT app_id FROM releases WHERE id = ?",
    )
    .bind(release_id)
    .fetch_optional(pool)
    .await
    .map_err(|_| {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Database error"})))
    })?;

    let (app_id,) = release.ok_or_else(|| {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "Release not found"})))
    })?;

    verify_app_ownership(pool, &app_id, user, app_auth).await?;
    Ok(app_id)
}
