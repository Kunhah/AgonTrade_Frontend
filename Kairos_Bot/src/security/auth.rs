use jsonwebtoken::{encode, decode, Header, Algorithm, Validation, EncodingKey, DecodingKey};
use serde::{Deserialize, Serialize};
use chrono::{Utc, Duration, DateTime};
use uuid::Uuid;
use anyhow::{Result, anyhow};
use std::env;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{Response, IntoResponse},
    Json,
};
use serde_json::json;

/// User subscription tiers with different limits
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum UserTier {
    Free,
    Basic,
    Pro,
    Enterprise,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,      // Subject (user ID)
    pub username: String, // Username
    pub tier: UserTier,   // User tier
    pub exp: i64,         // Expiry timestamp
    pub iat: i64,         // Issued at timestamp
    pub jti: String,      // JWT ID (for revocation)
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AuthToken {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: i64,
    pub token_type: String,
}

/// User information with current usage tracking
#[derive(Debug, Clone)]
pub struct UserInfo {
    pub id: String,
    pub tier: UserTier,
    pub usage_today: HashMap<String, u32>, // Action -> Count
    pub last_reset: DateTime<Utc>,
}

/// Tier-based limits for different actions (easily configurable)
#[derive(Debug, Clone)]
pub struct TierLimits {
    pub create_bot: u32,
    pub active_bots: u32,
    pub api_calls_per_day: u32,
    pub trading_calls_per_day: u32,
    pub get_bots: u32,
    pub delete_bot: u32,
    pub buy_trade: u32,
    pub sell_trade: u32,
    pub get_market_data: u32,
    pub websocket_connections: u32,
}

impl TierLimits {
    /// Get limits for a specific tier - EASILY CONFIGURABLE PER TIER
    pub fn for_tier(tier: &UserTier) -> Self {
        match tier {
            UserTier::Free => TierLimits {
                create_bot: 1,
                active_bots: 1,
                api_calls_per_day: 100,
                trading_calls_per_day: 10,
                get_bots: 50,
                delete_bot: 5,
                buy_trade: 5,          // 5 buy trades per day
                sell_trade: 5,         // 5 sell trades per day
                get_market_data: 20,
                websocket_connections: 1,
            },
            UserTier::Basic => TierLimits {
                create_bot: 3,
                active_bots: 3,
                api_calls_per_day: 1000,
                trading_calls_per_day: 100,
                get_bots: 500,
                delete_bot: 50,
                buy_trade: 50,         // 50 buy trades per day
                sell_trade: 50,        // 50 sell trades per day
                get_market_data: 200,
                websocket_connections: 3,
            },
            UserTier::Pro => TierLimits {
                create_bot: 10,
                active_bots: 10,
                api_calls_per_day: 10000,
                trading_calls_per_day: 1000,
                get_bots: 2000,
                delete_bot: 200,
                buy_trade: 500,        // 500 buy trades per day
                sell_trade: 500,       // 500 sell trades per day
                get_market_data: 1000,
                websocket_connections: 10,
            },
            UserTier::Enterprise => TierLimits {
                create_bot: 100,
                active_bots: 50,
                api_calls_per_day: 100000,
                trading_calls_per_day: 10000,
                get_bots: 20000,
                delete_bot: 2000,
                buy_trade: 5000,       // 5000 buy trades per day
                sell_trade: 5000,      // 5000 sell trades per day
                get_market_data: 10000,
                websocket_connections: 50,
            },
        }
    }
    
    /// Get limit for a specific action - EASILY ADD NEW ACTIONS HERE
    pub fn get_limit(&self, action: &str) -> u32 {
        match action {
            "create_bot" => self.create_bot,
            "active_bots" => self.active_bots,
            "api_calls_per_day" => self.api_calls_per_day,
            "trading_calls_per_day" => self.trading_calls_per_day,
            "get_bots" => self.get_bots,
            "delete_bot" => self.delete_bot,
            "buy_trade" => self.buy_trade,
            "sell_trade" => self.sell_trade,
            "get_market_data" => self.get_market_data,
            "websocket_connections" => self.websocket_connections,
            _ => 0, // Unknown actions have no limit
        }
    }
}

/// Authentication service for managing users and their limits
#[derive(Clone)]
pub struct AuthService {
    pub jwt_secret: String,
    pub users: Arc<RwLock<HashMap<String, UserInfo>>>,
}

impl AuthService {
    pub fn new(jwt_secret: String) -> Self {
        Self {
            jwt_secret,
            users: Arc::new(RwLock::new(HashMap::new())),
        }
    }
    
    /// Add or update user information
    pub async fn upsert_user(&self, user_id: String, tier: UserTier) {
        let mut users = self.users.write().await;
        users.insert(user_id.clone(), UserInfo {
            id: user_id,
            tier,
            usage_today: HashMap::new(),
            last_reset: Utc::now(),
        });
    }
    
    /// Check if user has exceeded their limit for a specific action
    pub async fn check_rate_limit(&self, user_id: &str, action: &str) -> Result<bool> {
        let mut users = self.users.write().await;
        let user = users.get_mut(user_id)
            .ok_or_else(|| anyhow!("User not found"))?;
        
        // Reset daily usage if it's a new day
        let now = Utc::now();
        if now.date_naive() != user.last_reset.date_naive() {
            user.usage_today.clear();
            user.last_reset = now;
        }
        
        let limits = TierLimits::for_tier(&user.tier);
        let limit = limits.get_limit(action);
        let current_usage = user.usage_today.get(action).unwrap_or(&0);
        
        if *current_usage >= limit {
            return Ok(false); // Rate limit exceeded
        }
        
        // Increment usage counter
        *user.usage_today.entry(action.to_string()).or_insert(0) += 1;
        Ok(true)
    }
    
    /// Get user by ID
    pub async fn get_user(&self, user_id: &str) -> Option<UserInfo> {
        let users = self.users.read().await;
        users.get(user_id).cloned()
    }
}

/// Generate secure JWT tokens
pub fn generate_jwt_token(user_id: Uuid, username: &str, tier: UserTier) -> Result<AuthToken> {
    let jwt_secret = env::var("JWT_SECRET")
        .map_err(|_| anyhow!("JWT_SECRET environment variable not set"))?;
    
    let now = Utc::now();
    let exp = now + Duration::hours(1); // 1 hour expiry
    let refresh_exp = now + Duration::days(30); // 30 day refresh
    
    // Access token claims
    let claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        tier,
        exp: exp.timestamp(),
        iat: now.timestamp(),
        jti: Uuid::new_v4().to_string(),
    };
    
    // Refresh token claims (longer expiry)
    let refresh_claims = Claims {
        sub: user_id.to_string(),
        username: username.to_string(),
        tier,
        exp: refresh_exp.timestamp(),
        iat: now.timestamp(),
        jti: Uuid::new_v4().to_string(),
    };
    
    let header = Header::new(Algorithm::HS256);
    let encoding_key = EncodingKey::from_secret(jwt_secret.as_ref());
    
    let access_token = encode(&header, &claims, &encoding_key)
        .map_err(|e| anyhow!("Failed to encode access token: {}", e))?;
    
    let refresh_token = encode(&header, &refresh_claims, &encoding_key)
        .map_err(|e| anyhow!("Failed to encode refresh token: {}", e))?;
    
    Ok(AuthToken {
        access_token,
        refresh_token,
        expires_in: 3600, // 1 hour in seconds
        token_type: "Bearer".to_string(),
    })
}

/// Validate and decode JWT token
pub fn validate_jwt_token(token: &str) -> Result<Claims> {
    let jwt_secret = env::var("JWT_SECRET")
        .map_err(|_| anyhow!("JWT_SECRET environment variable not set"))?;
    
    let decoding_key = DecodingKey::from_secret(jwt_secret.as_ref());
    let validation = Validation::new(Algorithm::HS256);
    
    let token_data = decode::<Claims>(token, &decoding_key, &validation)
        .map_err(|e| anyhow!("Invalid token: {}", e))?;
    
    // Check if token is expired
    let now = Utc::now().timestamp();
    if token_data.claims.exp < now {
        return Err(anyhow!("Token has expired"));
    }
    
    Ok(token_data.claims)
}

/// JWT Authentication middleware - validates JWT in header and checks user exists
pub async fn jwt_auth_middleware(
    State(auth_service): State<AuthService>,
    headers: HeaderMap,
    mut request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    // Extract JWT token from Authorization header
    let auth_header = match headers.get("authorization") {
        Some(header) => match header.to_str() {
            Ok(h) => h,
            Err(_) => {
                return Ok(Json(json!({
                    "error": "Authentication required",
                    "message": "Invalid Authorization header format"
                })).into_response());
            }
        },
        None => {
            return Ok(Json(json!({
                "error": "Authentication required", 
                "message": "Authorization header required with valid JWT token"
            })).into_response());
        }
    };
    
    // Extract Bearer token
    let token = match extract_bearer_token(auth_header) {
        Ok(token) => token,
        Err(_) => {
            return Ok(Json(json!({
                "error": "Authentication required",
                "message": "Authorization header must start with 'Bearer '"
            })).into_response());
        }
    };
    
    // Validate JWT token
    let claims = match validate_jwt_token(token) {
        Ok(claims) => claims,
        Err(e) => {
            return Ok(Json(json!({
                "error": "Invalid token",
                "message": e.to_string()
            })).into_response());
        }
    };
    
    // Check if user exists in our system
    let user = match auth_service.get_user(&claims.sub).await {
        Some(user) => user,
        None => {
            // Auto-register user if they have valid JWT but aren't in our system
            auth_service.upsert_user(claims.sub.clone(), claims.tier.clone()).await;
            auth_service.get_user(&claims.sub).await.unwrap()
        }
    };
    
    // Add claims and user info to request extensions for use in handlers
    request.extensions_mut().insert(claims);
    request.extensions_mut().insert(user);
    
    Ok(next.run(request).await)
}

/// Rate limiting middleware for specific actions - checks tier limits
pub fn create_rate_limit_middleware(action: &'static str) -> impl Clone + Fn(State<AuthService>, Request, Next) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Response, StatusCode>> + Send>> {
    move |State(auth_service): State<AuthService>, request: Request, next: Next| {
        Box::pin(async move {
            // Get user claims from request extensions (set by jwt_auth_middleware)
            let claims = match request.extensions().get::<Claims>() {
                Some(claims) => claims.clone(),
                None => {
                    return Ok(Json(json!({
                        "error": "Authentication required",
                        "message": "JWT authentication middleware must run first"
                    })).into_response());
                }
            };
            
            // Check tier-based rate limit for this action
            let can_proceed = match auth_service.check_rate_limit(&claims.sub, action).await {
                Ok(allowed) => allowed,
                Err(e) => {
                    return Ok(Json(json!({
                        "error": "Rate limit check failed",
                        "message": e.to_string()
                    })).into_response());
                }
            };
            
            if !can_proceed {
                // Get user's tier limits for error message
                let user = auth_service.get_user(&claims.sub).await
                    .ok_or(StatusCode::UNAUTHORIZED)?;
                let limits = TierLimits::for_tier(&user.tier);
                let limit = limits.get_limit(action);
                let tier_name = format!("{:?}", user.tier).to_lowercase();
                
                return Ok(Json(json!({
                    "error": "Rate limit exceeded",
                    "message": format!("You have exceeded your daily limit of {} {} actions for {} tier", 
                                     limit, action, tier_name),
                    "action": action,
                    "limit": limit,
                    "tier": user.tier,
                    "current_usage": user.usage_today.get(action).unwrap_or(&0)
                })).into_response());
            }
            
            Ok(next.run(request).await)
        })
    }
}

/// Extract token from Authorization header
pub fn extract_bearer_token(auth_header: &str) -> Result<&str> {
    if !auth_header.starts_with("Bearer ") {
        return Err(anyhow!("Invalid authorization header format"));
    }
    
    Ok(&auth_header[7..])
}

/// Generate secure session ID
pub fn generate_session_id() -> String {
    Uuid::new_v4().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_jwt_generation_and_validation() {
        env::set_var("JWT_SECRET", "test_secret_key_for_testing");
        
        let user_id = Uuid::new_v4();
        let username = "testuser";
        let tier = 1;
        
        let auth_token = generate_jwt_token(user_id, username, tier).unwrap();
        let claims = validate_jwt_token(&auth_token.access_token).unwrap();
        
        assert_eq!(claims.sub, user_id.to_string());
        assert_eq!(claims.username, username);
        assert_eq!(claims.tier, tier);
    }

    #[test]
    fn test_bearer_token_extraction() {
        let header = "Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...";
        let token = extract_bearer_token(header).unwrap();
        assert_eq!(token, "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...");
        
        let invalid_header = "InvalidFormat token";
        assert!(extract_bearer_token(invalid_header).is_err());
    }
}