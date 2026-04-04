mod api;
mod config;
mod db;
mod models;
mod rollout;
mod storage;

use std::sync::Arc;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::str::FromStr;
use tower_http::{
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use api::{create_router, AppState};
use config::Config;
use storage::LocalStorage;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "canopy_server=debug,tower_http=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env();
    tracing::info!("Starting Canopy server with config: {:?}", config);

    // Initialize SQLite pool
    let options = SqliteConnectOptions::from_str(&config.database_url)?
        .create_if_missing(true)
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    // Run migrations
    db::run_migrations(&pool).await?;

    // Initialize storage
    let local_storage = LocalStorage::new(&config.storage_path);
    local_storage.init().await?;
    let storage: Arc<dyn storage::StorageBackend> = Arc::new(local_storage);

    // Build app state
    let state = AppState {
        pool,
        storage,
    };

    // CORS — configurable via CORS_ORIGINS env var
    // Set CORS_ORIGINS=https://dashboard.example.com for production
    // Default "*" allows all origins (dev only)
    let cors = if config.cors_origins.len() == 1 && config.cors_origins[0] == "*" {
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any)
    } else {
        let origins: Vec<_> = config
            .cors_origins
            .iter()
            .filter_map(|o| o.parse().ok())
            .collect();
        CorsLayer::new()
            .allow_origin(origins)
            .allow_methods(Any)
            .allow_headers(Any)
    };

    // Build router — increase body limit to 500MB for artifact uploads
    let app = create_router(state)
        .layer(axum::extract::DefaultBodyLimit::max(500 * 1024 * 1024))
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    // Start server
    let addr = format!("{}:{}", config.host, config.port);
    tracing::info!("Canopy server listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
