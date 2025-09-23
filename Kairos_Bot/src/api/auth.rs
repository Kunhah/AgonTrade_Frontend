use axum::{
    extract::Extension,
    http::{Request, StatusCode, HeaderMap},
    middleware::Next,
    response::Json,
    Json as JsonBody,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{User, LoginRequest};
use crate::security::auth::{generate_jwt_token, validate_jwt_token, extract_bearer_token};
use crate::security::crypto::{verify_password_secure};
use crate::security::validation::{validate_password_strength};

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub success: bool,
    pub user_id: Uuid,
    pub username: String,
    pub tier: i32,
    pub token: String,
}

pub async fn login(
    Extension(pool): Extension<PgPool>,
    JsonBody(request): JsonBody<LoginRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    // Find user by username
    let user = sqlx::query_as::<_, User>(
        "SELECT * FROM users WHERE username = $1"
    )
    .bind(&request.username)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    match user {
        Some(user) => {
            // Use secure password verification
            let password_valid = verify_password_secure(&request.password, &user.password_hash)
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                
            if password_valid {
                // Generate secure JWT tokens
                let auth_token = generate_jwt_token(user.id, &user.username, user.tier)
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
                
                Ok(Json(serde_json::json!({
                    "success": true,
                    "user_id": user.id,
                    "username": user.username,
                    "tier": user.tier,
                    "access_token": auth_token.access_token,
                    "refresh_token": auth_token.refresh_token,
                    "expires_in": auth_token.expires_in,
                    "token_type": auth_token.token_type
                })))
            } else {
                Err(StatusCode::UNAUTHORIZED)
            }
        }
        None => Err(StatusCode::UNAUTHORIZED),
    }
}

pub async fn auth_middleware<B>(
    headers: HeaderMap,
    Extension(pool): Extension<PgPool>,
    mut request: Request<B>,
    next: Next<B>,
) -> Result<axum::response::Response, StatusCode> {
    // Skip auth for health check and login endpoints
    let path = request.uri().path();
    if path == "/health" || path == "/api/auth/login" || path == "/api/users" {
        return Ok(next.run(request).await);
    }

    let auth_header = headers
        .get("authorization")
        .and_then(|header| header.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    // Extract JWT token from Bearer header
    let token = extract_bearer_token(auth_header)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    // Validate JWT token
    let claims = validate_jwt_token(token)
        .map_err(|_| StatusCode::UNAUTHORIZED)?;

    // Verify user still exists and is active
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1 AND is_active = true")
        .bind(uuid::Uuid::parse_str(&claims.sub).map_err(|_| StatusCode::UNAUTHORIZED)?)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::UNAUTHORIZED)?;

    // Add user context to request extensions
    request.extensions_mut().insert(AuthenticatedUser {
        user_id: user.id,
        username: user.username.clone(),
        tier: user.tier,
        is_admin: user.tier >= 3, // VIP tier and above are admins
    });

    Ok(next.run(request).await)
}

#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: Uuid,
    pub username: String,
    pub tier: i32,
    pub is_admin: bool,
}

pub async fn extract_user_from_token(token: &str, pool: &PgPool) -> Result<User, StatusCode> {
    // Simple token format: user_id:hash
    let parts: Vec<&str> = token.split(':').collect();
    if parts.len() != 2 {
        return Err(StatusCode::UNAUTHORIZED);
    }

    let user_id = Uuid::parse_str(parts[0]).map_err(|_| StatusCode::UNAUTHORIZED)?;
    
    let user = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::UNAUTHORIZED)?;

    Ok(user)
}