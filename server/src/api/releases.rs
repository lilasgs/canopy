use axum::{
    body::Body,
    extract::{Multipart, Path, State},
    http::{header, StatusCode},
    response::Response,
    Extension, Json,
};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::sync::Arc;
use tokio_util::io::ReaderStream;
use uuid::Uuid;

use crate::models::{CreateReleaseMetadata, Release, UpdateReleaseNotes};
use crate::storage::StorageBackend;
use super::auth::{AuthenticatedApp, AuthenticatedUser};
use super::ownership;

#[allow(dead_code)]
pub struct ReleaseState {
    pub pool: SqlitePool,
    pub storage: Arc<dyn StorageBackend>,
}

/// POST /api/v1/releases — Create a release with an uploaded artifact.
pub async fn create_release(
    State(pool): State<SqlitePool>,
    State(storage): State<Arc<dyn StorageBackend>>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<Release>), (StatusCode, Json<serde_json::Value>)> {
    let mut metadata: Option<CreateReleaseMetadata> = None;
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

    // Verify ownership of the app
    ownership::verify_app_ownership(&pool, &meta.app_id, &user, &app_auth).await?;

    // Compute hash
    let mut hasher = Sha256::new();
    hasher.update(&data);
    let artifact_hash = hex::encode(hasher.finalize());

    // Store file
    let filename = artifact_filename.unwrap_or_else(|| format!("{}.zip", Uuid::new_v4()));
    let relative_path = format!("{}/releases/{}", meta.app_id, filename);
    storage.store(&relative_path, &data).await.map_err(|e| {
        tracing::error!("Failed to store artifact: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to store artifact"})),
        )
    })?;

    let id = Uuid::new_v4().to_string();
    let created_at = chrono::Utc::now().to_rfc3339();
    let size_bytes = data.len() as i64;

    sqlx::query(
        "INSERT INTO releases (id, app_id, version, platform, flutter_version, artifact_path, artifact_hash, public_key, size_bytes, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(&id)
    .bind(&meta.app_id)
    .bind(&meta.version)
    .bind(&meta.platform)
    .bind(&meta.flutter_version)
    .bind(&relative_path)
    .bind(&artifact_hash)
    .bind(&meta.public_key)
    .bind(size_bytes)
    .bind(&created_at)
    .execute(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Failed to insert release: {}", e);
        let msg = if e.to_string().contains("UNIQUE") {
            "Release with this app_id+version+platform already exists"
        } else {
            "Failed to create release"
        };
        (StatusCode::CONFLICT, Json(serde_json::json!({"error": msg})))
    })?;

    tracing::info!("Created release {} for app {} v{} ({})", id, meta.app_id, meta.version, meta.platform);

    Ok((
        StatusCode::CREATED,
        Json(Release {
            id,
            app_id: meta.app_id,
            version: meta.version,
            platform: meta.platform,
            flutter_version: meta.flutter_version,
            artifact_path: relative_path,
            artifact_hash,
            public_key: meta.public_key,
            size_bytes,
            release_notes: None,
            created_at,
        }),
    ))
}

/// GET /api/v1/releases/:app_id — List releases for an app.
pub async fn list_releases(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Path(app_id): Path<String>,
) -> Result<Json<Vec<serde_json::Value>>, (StatusCode, Json<serde_json::Value>)> {
    ownership::verify_app_ownership(&pool, &app_id, &user, &app_auth).await?;

    let releases: Vec<Release> = sqlx::query_as(
        "SELECT * FROM releases WHERE app_id = ? ORDER BY created_at DESC",
    )
    .bind(&app_id)
    .fetch_all(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Failed to list releases: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to list releases"})),
        )
    })?;

    let mut result = Vec::new();
    for rel in releases {
        let patch_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM patches WHERE release_id = ?")
            .bind(&rel.id)
            .fetch_one(&pool)
            .await
            .unwrap_or((0,));

        result.push(serde_json::json!({
            "id": rel.id,
            "app_id": rel.app_id,
            "version": rel.version,
            "platform": rel.platform,
            "flutter_version": rel.flutter_version,
            "artifact_hash": rel.artifact_hash,
            "size_bytes": rel.size_bytes,
            "release_notes": rel.release_notes,
            "patch_count": patch_count.0,
            "created_at": rel.created_at,
        }));
    }

    Ok(Json(result))
}

/// GET /api/v1/release/:release_id — Get a single release by ID.
pub async fn get_release(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Path(release_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    ownership::verify_release_ownership(&pool, &release_id, &user, &app_auth).await?;
    let release: Option<Release> = sqlx::query_as(
        "SELECT * FROM releases WHERE id = ?",
    )
    .bind(&release_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("Failed to get release: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Database error"})),
        )
    })?;

    let rel = release.ok_or_else(|| {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "Release not found"})))
    })?;

    // Count patches
    let patch_count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM patches WHERE release_id = ?")
        .bind(&rel.id)
        .fetch_one(&pool)
        .await
        .unwrap_or((0,));

    Ok(Json(serde_json::json!({
        "id": rel.id,
        "app_id": rel.app_id,
        "version": rel.version,
        "platform": rel.platform,
        "flutter_version": rel.flutter_version,
        "artifact_hash": rel.artifact_hash,
        "size_bytes": rel.size_bytes,
        "release_notes": rel.release_notes,
        "patch_count": patch_count.0,
        "created_at": rel.created_at,
    })))
}

/// PUT /api/v1/release/:release_id/notes — Update release notes.
pub async fn update_release_notes(
    State(pool): State<SqlitePool>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Path(release_id): Path<String>,
    Json(body): Json<UpdateReleaseNotes>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    ownership::verify_release_ownership(&pool, &release_id, &user, &app_auth).await?;

    sqlx::query("UPDATE releases SET release_notes = ? WHERE id = ?")
        .bind(&body.release_notes)
        .bind(&release_id)
        .execute(&pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to update release notes: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to update release notes"})),
            )
        })?;

    Ok(Json(serde_json::json!({"status": "ok"})))
}

/// GET /api/v1/releases/:app_id/:version/:platform/artifact — Stream the release artifact file.
pub async fn download_release_artifact(
    State(pool): State<SqlitePool>,
    State(storage): State<Arc<dyn StorageBackend>>,
    Path((app_id, version, platform)): Path<(String, String, String)>,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    tracing::info!(
        "Download release artifact: app={}, version={}, platform={}",
        app_id,
        version,
        platform
    );

    let release: Option<(String, String, i64)> = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT artifact_path, artifact_hash, LENGTH(artifact_path) FROM releases WHERE app_id = ? AND version = ? AND platform = ?",
    )
    .bind(&app_id)
    .bind(&version)
    .bind(&platform)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error fetching release for download: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Database error"})),
        )
    })?;

    let (artifact_path, artifact_hash, _) = release.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Release not found"})),
        )
    })?;

    // Open file for streaming
    let full_path = storage.full_path(&artifact_path);
    let file = tokio::fs::File::open(&full_path).await.map_err(|e| {
        tracing::error!("Failed to open release artifact {:?}: {}", full_path, e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Artifact file not found on disk"})),
        )
    })?;

    let metadata = file.metadata().await.map_err(|e| {
        tracing::error!("Failed to get file metadata: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Failed to read artifact metadata"})),
        )
    })?;
    let size_bytes = metadata.len();

    let stream = ReaderStream::new(file);
    let body = Body::from_stream(stream);

    let response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_LENGTH, size_bytes.to_string())
        .header("X-Artifact-Hash", artifact_hash)
        .header(
            header::CONTENT_DISPOSITION,
            format!(
                "attachment; filename=\"release_{}_{}_{}.zip\"",
                app_id, version, platform
            ),
        )
        .body(body)
        .map_err(|e| {
            tracing::error!("Failed to build response: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to build response"})),
            )
        })?;

    Ok(response)
}

/// DELETE /api/v1/releases/:release_id — Delete a release and its patches.
pub async fn delete_release(
    State(pool): State<SqlitePool>,
    State(storage): State<Arc<dyn StorageBackend>>,
    user: Option<Extension<AuthenticatedUser>>,
    app_auth: Option<Extension<AuthenticatedApp>>,
    Path(release_id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    // Verify ownership
    ownership::verify_release_ownership(&pool, &release_id, &user, &app_auth).await?;

    // Verify release exists
    let release: Option<(String, String)> =
        sqlx::query_as::<_, (String, String)>("SELECT app_id, artifact_path FROM releases WHERE id = ?")
            .bind(&release_id)
            .fetch_optional(&pool)
            .await
            .map_err(|e| {
                tracing::error!("DB error: {}", e);
                (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Database error"})))
            })?;

    let (app_id, artifact_path) = release.ok_or_else(|| {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({"error": "Release not found"})))
    })?;

    // Delete rollouts for patches of this release
    sqlx::query(
        "DELETE FROM rollouts WHERE patch_id IN (SELECT id FROM patches WHERE release_id = ?)"
    ).bind(&release_id).execute(&pool).await.map_err(|e| {
        tracing::error!("Failed to delete rollouts: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to delete rollouts"})))
    })?;

    // Delete patches
    sqlx::query("DELETE FROM patches WHERE release_id = ?")
        .bind(&release_id).execute(&pool).await.map_err(|e| {
        tracing::error!("Failed to delete patches: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to delete patches"})))
    })?;

    // Delete the release
    sqlx::query("DELETE FROM releases WHERE id = ?")
        .bind(&release_id).execute(&pool).await.map_err(|e| {
        tracing::error!("Failed to delete release: {}", e);
        (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": "Failed to delete release"})))
    })?;

    // Delete artifact file
    if let Err(e) = storage.delete(&artifact_path).await {
        tracing::warn!("Failed to delete artifact for release {}: {}", release_id, e);
    }

    tracing::info!("Deleted release {} for app {}", release_id, app_id);
    Ok(StatusCode::NO_CONTENT)
}
