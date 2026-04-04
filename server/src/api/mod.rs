pub mod analytics;
pub mod apps;
pub mod auth;
pub mod auth_routes;
pub mod check;
pub mod devices;
pub mod download;
pub mod flags;
pub mod ownership;
pub mod patches;
pub mod releases;
pub mod rollouts;

use axum::{
    middleware,
    routing::{get, post, put},
    Router,
};
use sqlx::SqlitePool;
use std::sync::Arc;

use crate::storage::StorageBackend;

/// Application state shared across all handlers.
#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub storage: Arc<dyn StorageBackend>,
}

// Allow extracting pool from AppState
impl axum::extract::FromRef<AppState> for SqlitePool {
    fn from_ref(state: &AppState) -> Self {
        state.pool.clone()
    }
}

// Allow extracting storage from AppState
impl axum::extract::FromRef<AppState> for Arc<dyn StorageBackend> {
    fn from_ref(state: &AppState) -> Self {
        state.storage.clone()
    }
}

pub fn create_router(state: AppState) -> Router {
    // Public routes (no auth required)
    let public_routes = Router::new()
        // Auth endpoints are public
        .route("/auth/register", post(auth_routes::register))
        .route("/auth/login", post(auth_routes::login))
        // Patch check is public (devices call this; auth is by app_id, not API key)
        .route("/api/v1/check", get(check::check_for_patch))
        // Download is public (devices call this after check)
        .route("/api/v1/download/:patch_id", get(download::download_patch))
        // Analytics is public (devices call this)
        .route("/api/v1/analytics", post(analytics::report_event))
        // Feature flags are public (devices call this)
        .route("/api/v1/flags/:app_id", get(flags::get_flags));

    // Authenticated routes (require Bearer token or X-API-Key)
    let authed_routes = Router::new()
        .route("/auth/me", get(auth_routes::me))
        .route("/api/v1/analytics", get(analytics::get_analytics))
        .route(
            "/api/v1/analytics/app/:app_id",
            get(analytics::get_app_analytics),
        )
        .route(
            "/api/v1/analytics/release/:release_id",
            get(analytics::get_release_analytics),
        )
        .route(
            "/api/v1/analytics/app/:app_id/export",
            get(analytics::export_analytics),
        )
        .route("/api/v1/devices", get(devices::list_devices))
        .route("/api/v1/apps", get(apps::list_apps).post(apps::create_app))
        .route(
            "/api/v1/apps/:app_id",
            get(apps::get_app).delete(apps::delete_app),
        )
        .route("/api/v1/releases", post(releases::create_release))
        .route("/api/v1/release/:release_id", get(releases::get_release))
        .route(
            "/api/v1/release/:release_id/notes",
            put(releases::update_release_notes),
        )
        .route(
            "/api/v1/releases/:app_id",
            get(releases::list_releases).delete(releases::delete_release),
        )
        .route(
            "/api/v1/releases/:app_id/:version/:platform/artifact",
            get(releases::download_release_artifact),
        )
        .route(
            "/api/v1/releases/:app_id/:version/:platform/rollback",
            post(patches::rollback_patch),
        )
        .route("/api/v1/patches", post(patches::create_patch))
        .route(
            "/api/v1/patches/:release_id",
            get(patches::list_patches).patch(patches::toggle_patch),
        )
        .route("/api/v1/rollouts", get(rollouts::list_rollouts))
        .route(
            "/api/v1/patches/:patch_id/rollout",
            put(rollouts::update_rollout),
        )
        .layer(middleware::from_fn_with_state(
            state.pool.clone(),
            auth::auth_middleware,
        ));

    // Health check (both paths for backward compat)
    let health = Router::new()
        .route("/health", get(health_check))
        .route("/api/v1/health", get(health_check));

    Router::new()
        .merge(public_routes)
        .merge(authed_routes)
        .merge(health)
        .with_state(state)
}

async fn health_check() -> &'static str {
    "ok"
}
