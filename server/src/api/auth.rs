use axum::{
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::Response,
};
use sqlx::SqlitePool;

/// Middleware that supports dual-mode authentication:
/// 1. `Authorization: Bearer <token>` — user token from the `tokens` table
/// 2. `X-API-Key` — legacy app API key from the `apps` table (for devices/backward compat)
pub async fn auth_middleware(
    pool: axum::extract::State<SqlitePool>,
    mut request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    // Mode 1: Bearer token (user auth) — header or query param
    if let Some(bearer) = extract_bearer(&request).or_else(|| extract_token_query(&request)) {
        let user: Option<(String, String)> = sqlx::query_as(
            "SELECT u.id, u.email FROM tokens t JOIN users u ON t.user_id = u.id WHERE t.token = ? AND t.expires_at > datetime('now')",
        )
        .bind(&bearer)
        .fetch_optional(&*pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        if let Some((user_id, email)) = user {
            request.extensions_mut().insert(AuthenticatedUser {
                user_id,
                email,
            });
            return Ok(next.run(request).await);
        }
        // Invalid/expired token
        return Err(StatusCode::UNAUTHORIZED);
    }

    // Mode 2: X-API-Key (legacy app auth / device auth)
    if let Some(api_key) = extract_api_key(&request) {
        let app: Option<(String,)> =
            sqlx::query_as::<_, (String,)>("SELECT id FROM apps WHERE api_key = ?")
                .bind(&api_key)
                .fetch_optional(&*pool)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        if let Some((app_id,)) = app {
            request.extensions_mut().insert(AuthenticatedApp { app_id });
            return Ok(next.run(request).await);
        }
        return Err(StatusCode::UNAUTHORIZED);
    }

    Err(StatusCode::UNAUTHORIZED)
}

fn extract_bearer(request: &Request) -> Option<String> {
    request
        .headers()
        .get("Authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(|s| s.to_string())
}

fn extract_token_query(request: &Request) -> Option<String> {
    request
        .uri()
        .query()
        .and_then(|q| {
            q.split('&').find_map(|pair| {
                let (key, value) = pair.split_once('=')?;
                if key == "token" && !value.is_empty() {
                    Some(value.to_string())
                } else {
                    None
                }
            })
        })
}

fn extract_api_key(request: &Request) -> Option<String> {
    request
        .headers()
        .get("X-API-Key")
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

/// Extension inserted by auth middleware for user-based authentication.
#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: String,
    pub email: String,
}

/// Extension inserted by auth middleware for legacy API key authentication.
#[derive(Debug, Clone)]
pub struct AuthenticatedApp {
    pub app_id: String,
}
