use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, StatusCode},
    response::Response,
    Json,
};
use sqlx::SqlitePool;
use std::sync::Arc;
use tokio_util::io::ReaderStream;

use crate::storage::StorageBackend;

/// GET /api/v1/download/:patch_id — Stream the patch artifact file.
pub async fn download_patch(
    State(pool): State<SqlitePool>,
    State(storage): State<Arc<dyn StorageBackend>>,
    Path(patch_id): Path<String>,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    // Look up the patch to get the artifact path
    tracing::info!("Download request for patch_id: {}", patch_id);

    let patch: Option<(String, String, i64)> = sqlx::query_as::<_, (String, String, i64)>(
        "SELECT artifact_path, artifact_hash, size_bytes FROM patches WHERE id = ? AND active = 1",
    )
    .bind(&patch_id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error fetching patch for download: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Database error"})),
        )
    })?;

    tracing::info!("Patch lookup result: {:?}", patch);

    let (artifact_path, artifact_hash, size_bytes) = patch.ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({"error": "Patch not found"})),
        )
    })?;

    // Open file for streaming
    let full_path = storage.full_path(&artifact_path);
    let file = tokio::fs::File::open(&full_path).await.map_err(|e| {
        tracing::error!("Failed to open artifact file {:?}: {}", full_path, e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Artifact file not found on disk"})),
        )
    })?;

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
                "attachment; filename=\"patch_{}.zip\"",
                patch_id
            ),
        )
        .body(body)
        .map_err(|e| {
            tracing::error!("Failed to build download response: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to build response"})),
            )
        })?;

    Ok(response)
}
