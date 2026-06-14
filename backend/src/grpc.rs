use std::collections::HashMap;
use std::str::FromStr;

use crate::auth::validate_access_token;
use reqwest::Client;
use tonic::metadata::MetadataValue;
use tonic::{Request, Response, Status};

pub mod epochalquant_frontend {
    tonic::include_proto!("epochalquant.frontend");
}

use epochalquant_frontend::frontend_service_server::{FrontendService, FrontendServiceServer};
use epochalquant_frontend::{ProxyRequest, ProxyResponse};

#[derive(Clone)]
pub struct FrontendGrpcService {
    base_url: String,
    client: Client,
}

impl FrontendGrpcService {
    pub fn new(base_url: String) -> Self {
        Self {
            base_url,
            client: Client::new(),
        }
    }

    fn sanitize_path(path: &str) -> Result<&str, Status> {
        if path.is_empty() || !path.starts_with('/') {
            return Err(Status::invalid_argument("path must start with '/'"));
        }
        if path.contains("..") {
            return Err(Status::invalid_argument("path contains invalid segment"));
        }
        Ok(path)
    }

    fn normalize_method(method: &str) -> Result<reqwest::Method, Status> {
        let upper = method.trim().to_uppercase();
        match upper.as_str() {
            "GET" => Ok(reqwest::Method::GET),
            "POST" => Ok(reqwest::Method::POST),
            "PUT" => Ok(reqwest::Method::PUT),
            "DELETE" => Ok(reqwest::Method::DELETE),
            _ => Err(Status::invalid_argument("unsupported method")),
        }
    }

    fn collect_headers(headers: HashMap<String, String>) -> Vec<(String, String)> {
        headers
            .into_iter()
            .filter(|(k, _)| Self::forwardable_proxy_header(k))
            .collect()
    }

    fn forwardable_proxy_header(key: &str) -> bool {
        !matches!(
            key.trim().to_ascii_lowercase().as_str(),
            "" | "authorization" | "cookie" | "host" | "connection" | "content-length"
        )
    }

    fn extract_token(metadata: &tonic::metadata::MetadataMap) -> Result<String, Status> {
        if let Some(raw) = metadata
            .get("authorization")
            .and_then(|value| value.to_str().ok())
        {
            let token = raw.strip_prefix("Bearer ").unwrap_or(raw);
            if !token.is_empty() {
                return Ok(token.to_string());
            }
        }

        if let Some(cookie) = metadata.get("cookie").and_then(|value| value.to_str().ok()) {
            if let Some(token) = Self::extract_cookie_value(cookie, "access_token") {
                if !token.is_empty() {
                    return Ok(token.to_string());
                }
            }
        }

        Err(Status::unauthenticated("authorization token missing"))
    }

    fn extract_cookie_value<'a>(cookie_header: &'a str, name: &str) -> Option<&'a str> {
        cookie_header
            .split(';')
            .map(|part| part.trim())
            .find_map(|part| part.strip_prefix(&format!("{name}=")))
    }
}

#[tonic::async_trait]
impl FrontendService for FrontendGrpcService {
    async fn proxy(&self, req: Request<ProxyRequest>) -> Result<Response<ProxyResponse>, Status> {
        let metadata = req.metadata().clone();
        let payload = req.into_inner();
        let method = Self::normalize_method(&payload.method)?;
        let path = Self::sanitize_path(&payload.path)?;

        // Public, read-only endpoints are served to logged-out visitors on public
        // pages (the strategy catalog, public market data, fee/tier info), so they
        // must NOT require a session token — otherwise the Trading Presets page and
        // the strategy picker show "couldn't load" for anyone not signed in.
        // Everything else still requires a valid access token.
        let is_public_get = method == reqwest::Method::GET
            && (path.starts_with("/api/strategy-library")
                || path.starts_with("/api/public/")
                || path == "/api/fees"
                || path.starts_with("/api/tiers")
                || path == "/health");
        if !is_public_get {
            let token = Self::extract_token(&metadata)?;
            validate_access_token(&token)
                .map_err(|e| Status::unauthenticated(format!("invalid token: {e}")))?;
        }

        let url = format!("{}{}", self.base_url.trim_end_matches('/'), path);

        let mut builder = self.client.request(method, url);

        if let Some(cookie) = metadata.get("cookie").and_then(|value| value.to_str().ok()) {
            builder = builder.header("cookie", cookie);
        }

        for (key, value) in Self::collect_headers(payload.headers) {
            builder = builder.header(&key, value);
        }

        if !payload.body.is_empty() {
            builder = builder.body(payload.body);
        }

        let response = builder
            .send()
            .await
            .map_err(|e| Status::unavailable(e.to_string()))?;
        let status = response.status().as_u16() as u32;
        let headers = response.headers().clone();
        let content_type = headers
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();
        let set_cookies: Vec<String> = headers
            .get_all(reqwest::header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok().map(|v| v.to_string()))
            .collect();

        let mut grpc_response = Response::new(ProxyResponse {
            status,
            body: response
                .bytes()
                .await
                .map_err(|e| Status::internal(e.to_string()))?
                .to_vec(),
            content_type,
        });

        for value in set_cookies {
            if let Ok(metadata) = MetadataValue::from_str(&value) {
                grpc_response.metadata_mut().append("set-cookie", metadata);
            }
        }

        Ok(grpc_response)
    }
}

pub fn grpc_service(base_url: String) -> FrontendServiceServer<FrontendGrpcService> {
    FrontendServiceServer::new(FrontendGrpcService::new(base_url))
}
