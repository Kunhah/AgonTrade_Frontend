use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoginResponse {
    pub success: bool,
    pub token: Option<String>,
    pub user: Option<User>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub username: String,
    pub email: Option<String>,
    pub tier: i32,
    pub max_active_bots: i32,
    pub amount_tradeable: f64,
}

pub struct AuthApi {
    base_url: String,
    client: reqwest::Client,
}

impl AuthApi {
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.to_string(),
            client: reqwest::Client::new(),
        }
    }
    
    pub async fn login(&self, request: LoginRequest) -> Result<LoginResponse, Box<dyn std::error::Error>> {
        let url = format!("{}/api/auth/login", self.base_url);
        let response = self.client
            .post(&url)
            .json(&request)
            .send()
            .await?;
            
        let login_response: LoginResponse = response.json().await?;
        Ok(login_response)
    }
    
    pub async fn get_current_user(&self, token: &str) -> Result<User, Box<dyn std::error::Error>> {
        let url = format!("{}/api/users/me", self.base_url);
        let response = self.client
            .get(&url)
            .header("Authorization", format!("Bearer {}", token))
            .send()
            .await?;
            
        let user: User = response.json().await?;
        Ok(user)
    }
}