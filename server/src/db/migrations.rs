use sqlx::SqlitePool;

pub async fn run_migrations(pool: &SqlitePool) -> anyhow::Result<()> {
    sqlx::query("PRAGMA journal_mode=WAL;")
        .execute(pool)
        .await?;

    sqlx::query("PRAGMA foreign_keys=ON;")
        .execute(pool)
        .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS apps (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            api_key TEXT NOT NULL UNIQUE,
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS releases (
            id TEXT PRIMARY KEY,
            app_id TEXT NOT NULL REFERENCES apps(id),
            version TEXT NOT NULL,
            platform TEXT NOT NULL,
            flutter_version TEXT NOT NULL,
            artifact_path TEXT NOT NULL,
            artifact_hash TEXT NOT NULL,
            public_key TEXT,
            created_at TEXT NOT NULL,
            UNIQUE(app_id, version, platform)
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS patches (
            id TEXT PRIMARY KEY,
            release_id TEXT NOT NULL REFERENCES releases(id),
            number INTEGER NOT NULL,
            artifact_path TEXT NOT NULL,
            artifact_hash TEXT NOT NULL,
            signature TEXT,
            size_bytes INTEGER NOT NULL,
            channel TEXT NOT NULL DEFAULT 'stable',
            created_at TEXT NOT NULL,
            active INTEGER NOT NULL DEFAULT 1,
            UNIQUE(release_id, number)
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS rollouts (
            id TEXT PRIMARY KEY,
            patch_id TEXT NOT NULL REFERENCES patches(id),
            percentage INTEGER NOT NULL DEFAULT 100,
            criteria TEXT,
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS device_reports (
            id TEXT PRIMARY KEY,
            app_id TEXT NOT NULL REFERENCES apps(id),
            device_id TEXT NOT NULL,
            platform TEXT NOT NULL,
            release_version TEXT NOT NULL,
            patch_number INTEGER,
            event_type TEXT NOT NULL,
            metadata TEXT,
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS feature_flags (
            id TEXT PRIMARY KEY,
            app_id TEXT NOT NULL REFERENCES apps(id),
            key TEXT NOT NULL,
            enabled INTEGER NOT NULL DEFAULT 0,
            criteria TEXT,
            created_at TEXT NOT NULL,
            UNIQUE(app_id, key)
        );
        "#,
    )
    .execute(pool)
    .await?;

    // Add size_bytes to releases (idempotent migration)
    sqlx::query("ALTER TABLE releases ADD COLUMN size_bytes INTEGER NOT NULL DEFAULT 0")
        .execute(pool)
        .await
        .ok(); // Ignore error if column already exists

    // Indexes for performance on the hot /check path
    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_releases_app_version_platform
        ON releases(app_id, version, platform);
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_patches_release_active
        ON patches(release_id, active, number DESC);
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_rollouts_patch
        ON rollouts(patch_id);
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_feature_flags_app
        ON feature_flags(app_id);
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_device_reports_app
        ON device_reports(app_id, created_at DESC);
        "#,
    )
    .execute(pool)
    .await?;

    // --- User authentication tables ---

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS users (
            id TEXT PRIMARY KEY,
            email TEXT NOT NULL UNIQUE,
            password_hash TEXT NOT NULL,
            created_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS tokens (
            token TEXT PRIMARY KEY,
            user_id TEXT NOT NULL REFERENCES users(id),
            created_at TEXT NOT NULL,
            expires_at TEXT NOT NULL
        );
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_tokens_user ON tokens(user_id);")
        .execute(pool)
        .await?;

    // Add user_id to apps (nullable for backward compat with existing apps)
    sqlx::query("ALTER TABLE apps ADD COLUMN user_id TEXT REFERENCES users(id)")
        .execute(pool)
        .await
        .ok();

    // --- Enriched device tracking columns ---
    sqlx::query("ALTER TABLE device_reports ADD COLUMN arch TEXT DEFAULT ''")
        .execute(pool)
        .await
        .ok();

    sqlx::query("ALTER TABLE device_reports ADD COLUMN os_version TEXT DEFAULT ''")
        .execute(pool)
        .await
        .ok();

    sqlx::query("ALTER TABLE device_reports ADD COLUMN device_model TEXT DEFAULT ''")
        .execute(pool)
        .await
        .ok();

    sqlx::query("ALTER TABLE device_reports ADD COLUMN flutter_engine TEXT DEFAULT ''")
        .execute(pool)
        .await
        .ok();

    // Release notes support
    sqlx::query("ALTER TABLE releases ADD COLUMN release_notes TEXT DEFAULT ''")
        .execute(pool)
        .await
        .ok();

    // Patch format column (binary for libapp.so, evc for dart_eval bytecode)
    sqlx::query("ALTER TABLE patches ADD COLUMN format TEXT DEFAULT 'binary'")
        .execute(pool)
        .await
        .ok();

    // Additional indexes for analytics queries
    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_device_reports_device
        ON device_reports(device_id, app_id);
        "#,
    )
    .execute(pool)
    .await?;

    sqlx::query(
        r#"
        CREATE INDEX IF NOT EXISTS idx_device_reports_event
        ON device_reports(event_type, app_id, created_at DESC);
        "#,
    )
    .execute(pool)
    .await?;

    tracing::info!("Database migrations completed successfully");
    Ok(())
}
