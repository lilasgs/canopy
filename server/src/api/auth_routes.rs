use axum::{
    extract::State,
    http::StatusCode,
    Extension, Json,
};
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rand::Rng;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::models::{AuthResponse, LoginRequest, RegisterRequest, UserInfo};
use super::auth::AuthenticatedUser;

/// POST /auth/register — Create a new user account.
pub async fn register(
    State(pool): State<SqlitePool>,
    Json(body): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<AuthResponse>), (StatusCode, Json<serde_json::Value>)> {
    // Validate
    if !body.email.contains('@') || body.email.len() < 5 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Invalid email address"})),
        ));
    }
    if body.password.len() < 8 {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Password must be at least 8 characters"})),
        ));
    }

    // Hash password with Argon2id
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let password_hash = argon2
        .hash_password(body.password.as_bytes(), &salt)
        .map_err(|e| {
            tracing::error!("Failed to hash password: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Internal error"})),
            )
        })?
        .to_string();

    let user_id = Uuid::new_v4().to_string();
    let created_at = chrono::Utc::now().to_rfc3339();

    // Insert user
    sqlx::query("INSERT INTO users (id, email, password_hash, created_at) VALUES (?, ?, ?, ?)")
        .bind(&user_id)
        .bind(&body.email)
        .bind(&password_hash)
        .bind(&created_at)
        .execute(&pool)
        .await
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                (
                    StatusCode::CONFLICT,
                    Json(serde_json::json!({"error": "An account with this email already exists"})),
                )
            } else {
                tracing::error!("Failed to create user: {}", e);
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({"error": "Failed to create account"})),
                )
            }
        })?;

    // Generate token
    let token = generate_token();
    let token_created = chrono::Utc::now().to_rfc3339();
    let expires_at = (chrono::Utc::now() + chrono::Duration::days(30)).to_rfc3339();

    sqlx::query("INSERT INTO tokens (token, user_id, created_at, expires_at) VALUES (?, ?, ?, ?)")
        .bind(&token)
        .bind(&user_id)
        .bind(&token_created)
        .bind(&expires_at)
        .execute(&pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to create token: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to create session"})),
            )
        })?;

    tracing::info!("Registered user {} ({})", user_id, body.email);

    Ok((
        StatusCode::CREATED,
        Json(AuthResponse {
            token,
            user: UserInfo {
                id: user_id,
                email: body.email,
            },
        }),
    ))
}

/// POST /auth/login — Authenticate with email and password.
pub async fn login(
    State(pool): State<SqlitePool>,
    Json(body): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<serde_json::Value>)> {
    // Find user
    let user: Option<(String, String, String)> = sqlx::query_as(
        "SELECT id, email, password_hash FROM users WHERE email = ?",
    )
    .bind(&body.email)
    .fetch_optional(&pool)
    .await
    .map_err(|e| {
        tracing::error!("DB error during login: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Internal error"})),
        )
    })?;

    let (user_id, email, stored_hash) = user.ok_or_else(|| {
        (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({"error": "Invalid email or password"})),
        )
    })?;

    // Verify password
    let parsed_hash = PasswordHash::new(&stored_hash).map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({"error": "Internal error"})),
        )
    })?;

    Argon2::default()
        .verify_password(body.password.as_bytes(), &parsed_hash)
        .map_err(|_| {
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({"error": "Invalid email or password"})),
            )
        })?;

    // Generate token
    let token = generate_token();
    let created_at = chrono::Utc::now().to_rfc3339();
    let expires_at = (chrono::Utc::now() + chrono::Duration::days(30)).to_rfc3339();

    sqlx::query("INSERT INTO tokens (token, user_id, created_at, expires_at) VALUES (?, ?, ?, ?)")
        .bind(&token)
        .bind(&user_id)
        .bind(&created_at)
        .bind(&expires_at)
        .execute(&pool)
        .await
        .map_err(|e| {
            tracing::error!("Failed to create token: {}", e);
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": "Failed to create session"})),
            )
        })?;

    tracing::info!("User {} logged in", email);

    Ok(Json(AuthResponse {
        token,
        user: UserInfo { id: user_id, email },
    }))
}

/// GET /auth/me — Get current user info.
pub async fn me(
    Extension(user): Extension<AuthenticatedUser>,
) -> Json<UserInfo> {
    Json(UserInfo {
        id: user.user_id,
        email: user.email,
    })
}

/// Generate a secure random 64-character hex token.
fn generate_token() -> String {
    let bytes: [u8; 32] = rand::thread_rng().gen();
    hex::encode(bytes)
}
