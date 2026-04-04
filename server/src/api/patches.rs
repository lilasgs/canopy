use axum::{
    extract::{Multipart, Path, State},
    http::StatusCode,
    Extension, Json,
};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::sync::Arc;
use uuid::Uuid;

use crate::models::{CreatePatchMetadata, Patch};
use crate::storage::StorageBackend;
use super::auth::{AuthenticatedApp, AuthenticatedUser};
use super::ownership;

/// POST /api/v1/patches — Create a patch with an uploaded artifact.
/// Expects multipart form with fields: metadata (JSON), artifact (file).
pub async fn create_patch(
    State(pool): State<SqlitePool>,
    State(storage): State<Arc<dyn StorageBackend>>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Patch>), (StatusCode, Json<serde_json::Value>)> {
    let mut metadata: Option<CreatePatchMetadata> = None;
    let mut artifact_data: Option<Vec<u8>> = None;
    let mut artifact_filename: Option<String> = None;

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": format!("Multipart error: {}", e)})),
        )
    })? {
        let name = field.name().unwrap_or("").to_string();
        match name.as_str() {
            "metadata" => {
                let text = field.text().await.map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({"error": format!("Failed to read metadata: {}", e)})),
                    )
                })?;
                metadata = Some(serde_json::from_str(&text).map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({"error": format!("Invalid metadata JSON: {}", e)})),
                    )
                })?);
            }
            "artifact" => {
                artifact_filename = field.file_name().map(|s| s.to_string());
                artifact_data = Some(field.bytes().await.map_err(|e| {
                    (
                        StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({"error": format!("Failed to read artifact: {}", e)})),
                    )
                })?.to_vec());
            }
            _ => {}
        }
    }

    let meta = metadata.ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Missing metadata field"})),
        )
    })?;

    let data = artifact_data.ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Missing artifact field"})),
        )
    })?;

    let channel = meta.channel.as_deref().unwrap_or("stable");

    // Verify the release exists and get its app_id for the storage path
    let release: Option<(String, String)> = sqlx::query_as(
        "SELECT id, app_id FROM releases WHERE id = ?"
    )
    .bind(&meta.release_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error looking up release: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Database error"})),
        )
    })?;

    let (_, app_id) = release.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Release not found"})),
        )
    })?;

    // Verify ownership
    ownership::verify_app_ownership(&pool, &app_id, &user, &app_auth).await?;

    // Determine next patch number
    let max_number: Option<(i64,)> = sqlx::query_as(
        "SELECT COALESCE(MAX(number), 0) FROM patches WHERE release_id = ?",
    )
    .bind(&meta.release_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error getting max patch number: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Database error"})),
        )
    })?;

    let patch_number = max_number.map(|(n,)| n).unwrap_or(0) + 1;

    // Compute hash
    let mut hasher = Sha256::new();
    hasher.update(&data);
    let artifact_hash = hex::encode(hasher.finalize());
    let size_bytes = data.len() as i64;

    // Store file
    let filename = artifact_filename.unwrap_or_else(|| format!("patch_{}.zip", patch_number));
    let relative_path = format!("{}/patches/{}", app_id, filename);
    storage.store(&relative_path, &data).await.map_err(|e| {
        tracing::error!("Failed to store patch artifact: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to store artifact"})),
        )
    })?;

    let id = Uuid::new_v4().to_string();
    let created_at = chrono::Utc::now().to_rfc3339();

    let format = meta.format.as_deref().unwrap_or("binary");

    sqlx::query(
        "INSERT INTO patches (id, release_id, number, artifact_path, artifact_hash, signature, size_bytes, channel, format, created_at, active) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1)"
    )
    .bind(&id)
    .bind(&meta.release_id)
    .bind(patch_number)
    .bind(&relative_path)
    .bind(&artifact_hash)
    .bind(&meta.signature)
    .bind(size_bytes)
    .bind(channel)
    .bind(format)
    .bind(&created_at)
    .execute(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Failed to insert patch: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to create patch"})),
        )
    })?;

    // Auto-create a 100% rollout for the patch
    let rollout_id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO rollouts (id, patch_id, percentage, criteria, created_at) VALUES (?, ?, 100, NULL, ?)")
        .bind(&rollout_id)
        .bind(&id)
        .bind(&created_at)
        .execute(&pool)
        .await
        .map_err(|e| {
            tracing::warn!("Failed to create default rollout (non-fatal): {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Patch created but rollout failed"})),
            )
        })?;

    tracing::info!("Created patch #{} ({}) for release {}", patch_number, id, meta.release_id);

    Ok((
        StatusCode::CREATED,
        Json(Patch {
            id,
            release_id: meta.release_id,
            number: patch_number,
            artifact_path: relative_path,
            artifact_hash,
            signature: meta.signature,
            size_bytes,
            channel: channel.to_string(),
            format: Some(format.to_string()),
            created_at,
            active: true,
        }),
    ))
}

/// PATCH /api/v1/patches/:patch_id — Toggle a patch active/inactive.
pub async fn toggle_patch(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Path(patch_id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<Patch>, (StatusCode, Json<serde_json::Value>)> {
    // Verify ownership via patch → release → app → user
    let release_id: Option<(String,)> = sqlx::query_as("SELECT release_id FROM patches WHERE id = ?")
        .bind(&patch_id)
        .fetch_optional(&pool)
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Database error"}))))?;
    let (rel_id,) = release_id.ok_or_else(|| (StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "Patch not found"}))))?;
    ownership::verify_release_ownership(&pool, &rel_id, &user, &app_auth).await?;

    let active = body.get("active").and_then(|v| v.as_bool()).ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Missing 'active' boolean field"})),
        )
    })?;

    let rows = sqlx::query("UPDATE patches SET active = ? WHERE id = ?")
        .bind(active)
        .bind(&patch_id)
        .execute(&pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to toggle patch: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Database error"})),
            )
        })?;

    if rows.rows_affected() == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Patch not found"})),
        ));
    }

    let patch: Patch = sqlx::query_as("SELECT * FROM patches WHERE id = ?")
        .bind(&patch_id)
        .fetch_one(&pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to fetch updated patch: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Database error"})),
            )
        })?;

    tracing::info!("Patch {} toggled to active={}", patch_id, active);
    Ok(Json(patch))
}

/// GET /api/v1/patches/:release_id — List patches for a release.
pub async fn list_patches(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Path(release_id): Path<String>,
) -> Result<Json<Vec<Patch>>, (StatusCode, Json<serde_json::Value>)> {
    ownership::verify_release_ownership(&pool, &release_id, &user, &app_auth).await?;
    let patches: Vec<Patch> = sqlx::query_as(
        "SELECT * FROM patches WHERE release_id = ? ORDER BY number DESC",
    )
    .bind(&release_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Failed to list patches: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to list patches"})),
        )
    })?;

    Ok(Json(patches))
}

/// POST /api/v1/releases/:app_id/:version/:platform/rollback — Deactivate the latest active patch for a release.
pub async fn rollback_patch(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Path((app_id, version, platform)): Path<(String, String, String)>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    // Verify ownership
    ownership::verify_app_ownership(&pool, &app_id, &user, &app_auth).await?;

    tracing::info!(
        "Rollback request: app={}, version={}, platform={}",
        app_id,
        version,
        platform
    );

    // Find the release matching app_id + version + platform
    let release_id: Option<(String,)> = sqlx::query_as(
        "SELECT id FROM releases WHERE app_id = ? AND version = ? AND platform = ?",
    )
    .bind(&app_id)
    .bind(&version)
    .bind(&platform)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error looking up release for rollback: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Database error"})),
        )
    })?;

    let (release_id,) = release_id.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Release not found"})),
        )
    })?;

    // Find the latest active patch for this release
    let patch_id: Option<(String,)> = sqlx::query_as(
        "SELECT id FROM patches WHERE release_id = ? AND active = 1 ORDER BY number DESC LIMIT 1",
    )
    .bind(&release_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error finding active patch for rollback: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Database error"})),
        )
    })?;

    let (patch_id,) = patch_id.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "No active patch found for this release"})),
        )
    })?;

    // Deactivate the patch
    sqlx::query("UPDATE patches SET active = 0 WHERE id = ?")
        .bind(&patch_id)
        .execute(&pool)
        .await
        .map_err(|e| {
            tracing::error!("DB error deactivating patch: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to deactivate patch"})),
            )
        })?;

    tracing::info!("Rolled back patch {} for release {}", patch_id, release_id);

    Ok(Json(serde_json::json!({
        "message": "Patch deactivated",
        "patch_id": patch_id,
        "release_id": release_id
    })))
}
