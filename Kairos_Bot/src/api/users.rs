use axum::{
    extract::{Extension, Path},
    http::StatusCode,
    response::Json,
    Json as JsonBody,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{User, CreateUser};
use crate::utils::{crypto::hash_password, validation::*};

pub async fn create_user(
    Extension(pool): Extension<PgPool>,
    JsonBody(request): JsonBody<CreateUser>,
) -> Result<Json<Value>, StatusCode> {
    // Validate input
    if !validate_username(&request.username) {
        return Ok(Json(json!({
            "success": false,
            "error": "Invalid username. Must be 3-30 characters, alphanumeric and underscores only"
        })));
    }

    if let Some(ref email) = request.email {
        if !validate_email(email) {
            return Ok(Json(json!({
                "success": false,
                "error": "Invalid email format"
            })));
        }
    }

    if let Err(err) = validate_password(&request.password) {
        return Ok(Json(json!({
            "success": false,
            "error": err
        })));
    }

    // Check if username already exists
    let existing_user = sqlx::query!("SELECT id FROM users WHERE username = $1", request.username)
        .fetch_optional(&pool)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    if existing_user.is_some() {
        return Ok(Json(json!({
            "success": false,
            "error": "Username already exists"
        })));
    }

    // Hash password
    let password_hash = hash_password(&request.password);

    // Create user
    let user_id = Uuid::new_v4();
    let tier = request.tier.unwrap_or(0);
    let now = chrono::Utc::now();
    
    sqlx::query!(
        r#"
        INSERT INTO users (id, username, password_hash, email, tier, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
        user_id,
        request.username,
        password_hash,
        request.email,
        tier,
        now,
        now
    )
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(json!({
        "success": true,
        "user_id": user_id,
        "username": request.username,
        "tier": tier
    })))
}

pub async fn get_current_user(
    Extension(pool): Extension<PgPool>,
    // TODO: Extract user from auth token
) -> Result<Json<Value>, StatusCode> {
    // For now, return a placeholder response
    // In production, extract user_id from authenticated token
    
    Ok(Json(json!({
        "success": true,
        "message": "User endpoint - implement token-based authentication"
    })))
}

pub async fn update_current_user(
    Extension(pool): Extension<PgPool>,
    JsonBody(update_data): JsonBody<Value>,
) -> Result<Json<Value>, StatusCode> {
    // TODO: Implement user update functionality
    Ok(Json(json!({
        "success": true,
        "message": "User update endpoint - to be implemented"
    })))
}