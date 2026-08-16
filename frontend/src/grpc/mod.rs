pub mod epochalquant_bot {
    tonic::include_proto!("epochalquant.bot");
}

pub mod epochalquant_frontend {
    tonic::include_proto!("epochalquant.frontend");
}

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsValue;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::JsFuture;

#[cfg(target_arch = "wasm32")]
fn grpc_base_url() -> Result<String, String> {
    // Same-origin gRPC: Traefik routes /epochalquant.bot.* on the frontend
    // apex to the backend container's port 5001 (see dokploy/backend.compose.yml).
    // No port suffix → no separate listener required, no CORS preflight, and
    // cookies are sent automatically. In dev (port 8080) the browser call
    // goes to localhost:8080 which proxies to the bot via the same scheme.
    //
    // Local dev override: set window.EPOCHALQUANT_GRPC_BASE on the page to
    // point at e.g. "http://localhost:5001" if you want to bypass the proxy.
    let window = web_sys::window().ok_or("No window")?;
    if let Ok(value) =
        js_sys::Reflect::get(&window, &JsValue::from_str("EPOCHALQUANT_GRPC_BASE"))
    {
        if let Some(base) = value.as_string() {
            if !base.is_empty() {
                return Ok(base.trim_end_matches('/').to_string());
            }
        }
    }
    let location = window.location();
    let protocol = location.protocol().map_err(|_| "Missing protocol")?;
    let host = location.host().map_err(|_| "Missing host")?;
    Ok(format!("{protocol}//{host}"))
}

#[cfg(target_arch = "wasm32")]
fn frontend_grpc_base_url() -> Result<String, String> {
    // Same convention as grpc_base_url. The frontend's own gRPC port (5002)
    // would need its own Traefik PathPrefix router if/when it's actually used
    // (currently `frontend_grpc_client` is dead code).
    let window = web_sys::window().ok_or("No window")?;
    if let Ok(value) =
        js_sys::Reflect::get(&window, &JsValue::from_str("EPOCHALQUANT_FRONTEND_GRPC_BASE"))
    {
        if let Some(base) = value.as_string() {
            if !base.is_empty() {
                return Ok(base.trim_end_matches('/').to_string());
            }
        }
    }
    let location = window.location();
    let protocol = location.protocol().map_err(|_| "Missing protocol")?;
    let host = location.host().map_err(|_| "Missing host")?;
    Ok(format!("{protocol}//{host}"))
}

#[cfg(target_arch = "wasm32")]
async fn grpc_client(
) -> Result<epochalquant_bot::bot_service_client::BotServiceClient<tonic_web_wasm_client::Client>, String> {
    let url = grpc_base_url()?;
    let options = tonic_web_wasm_client::options::FetchOptions::new()
        .credentials(tonic_web_wasm_client::options::Credentials::Include);
    Ok(epochalquant_bot::bot_service_client::BotServiceClient::new(
        tonic_web_wasm_client::Client::new_with_options(url, options),
    ))
}

#[cfg(target_arch = "wasm32")]
async fn frontend_grpc_client(
) -> Result<
    epochalquant_frontend::frontend_service_client::FrontendServiceClient<
        tonic_web_wasm_client::Client,
    >,
    String,
> {
    let url = frontend_grpc_base_url()?;
    let options = tonic_web_wasm_client::options::FetchOptions::new()
        .credentials(tonic_web_wasm_client::options::Credentials::Include);
    Ok(
        epochalquant_frontend::frontend_service_client::FrontendServiceClient::new(
            tonic_web_wasm_client::Client::new_with_options(url, options),
        ),
    )
}

#[cfg(target_arch = "wasm32")]
pub async fn list_bots() -> Result<Vec<epochalquant_bot::BotSummary>, String> {
    let mut client = grpc_client().await?;
    let mut request = tonic::Request::new(epochalquant_bot::ListBotsRequest {
        user_id: String::new(),
        symbol: String::new(),
        active_only: false,
    });
    let response = client
        .list_bots(request)
        .await
        .map_err(|e| format!("gRPC list_bots failed: {e}"))?;
    Ok(response.into_inner().bots)
}

#[cfg(target_arch = "wasm32")]
pub async fn list_brokers() -> Result<Vec<epochalquant_bot::BrokerInfo>, String> {
    let mut client = grpc_client().await?;
    let mut request = tonic::Request::new(epochalquant_bot::ListBrokersRequest {});
    let response = client
        .list_brokers(request)
        .await
        .map_err(|e| format!("gRPC list_brokers failed: {e}"))?;
    Ok(response.into_inner().brokers)
}

#[cfg(target_arch = "wasm32")]
pub async fn start_bot(bot_id: &str) -> Result<(), String> {
    // gRPC first; fall back to REST when the gRPC port is firewalled off
    // (production behind Traefik returns 403 on /epochalquant.bot.BotService/*).
    let grpc_err = match grpc_client().await {
        Ok(mut client) => {
            let request = tonic::Request::new(epochalquant_bot::BotActionRequest {
                bot_id: bot_id.to_string(),
            });
            match client.start_bot(request).await {
                Ok(resp) => {
                    let inner = resp.into_inner();
                    if inner.ok {
                        return Ok(());
                    }
                    return Err(inner.message);
                }
                Err(e) => format!("gRPC start_bot failed: {e}"),
            }
        }
        Err(e) => e,
    };
    web_sys::console::warn_1(
        &format!("start_bot: gRPC failed ({grpc_err}); falling back to REST").into(),
    );
    start_bot_rest(bot_id).await
}

#[cfg(target_arch = "wasm32")]
async fn start_bot_rest(bot_id: &str) -> Result<(), String> {
    let _ = crate::utils::http::rest_text(
        "POST",
        &format!("/api/bots/{bot_id}/start"),
        None,
    )
    .await?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub async fn stop_bot(bot_id: &str) -> Result<(), String> {
    let grpc_err = match grpc_client().await {
        Ok(mut client) => {
            let request = tonic::Request::new(epochalquant_bot::BotActionRequest {
                bot_id: bot_id.to_string(),
            });
            match client.stop_bot(request).await {
                Ok(resp) => {
                    let inner = resp.into_inner();
                    if inner.ok {
                        return Ok(());
                    }
                    return Err(inner.message);
                }
                Err(e) => format!("gRPC stop_bot failed: {e}"),
            }
        }
        Err(e) => e,
    };
    web_sys::console::warn_1(
        &format!("stop_bot: gRPC failed ({grpc_err}); falling back to REST").into(),
    );
    stop_bot_rest(bot_id).await
}

#[cfg(target_arch = "wasm32")]
async fn stop_bot_rest(bot_id: &str) -> Result<(), String> {
    let _ = crate::utils::http::rest_text(
        "POST",
        &format!("/api/bots/{bot_id}/stop"),
        None,
    )
    .await?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub async fn delete_bot(bot_id: &str) -> Result<(), String> {
    // No gRPC method for delete — go straight to REST.
    let _ = crate::utils::http::rest_text(
        "DELETE",
        &format!("/api/bots/{bot_id}"),
        None,
    )
    .await?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub async fn stream_bot_events(
    bot_id: &str,
) -> Result<tonic::codec::Streaming<epochalquant_bot::BotStreamEvent>, String> {
    let mut client = grpc_client().await?;
    let request = tonic::Request::new(epochalquant_bot::BotStreamRequest {
        bot_id: bot_id.to_string(),
        include_welcome: true,
    });
    let response = client
        .stream_bot_events(request)
        .await
        .map_err(|e| format!("gRPC stream_bot_events failed: {e}"))?;
    Ok(response.into_inner())
}

#[cfg(target_arch = "wasm32")]
pub async fn get_dashboard_snapshot(
) -> Result<epochalquant_bot::DashboardSnapshotResponse, String> {
    let mut client = grpc_client().await?;
    let request = tonic::Request::new(epochalquant_bot::DashboardSnapshotRequest {});
    let response = client
        .get_dashboard_snapshot(request)
        .await
        .map_err(|e| format!("gRPC get_dashboard_snapshot failed: {e}"))?;
    Ok(response.into_inner())
}

#[cfg(target_arch = "wasm32")]
pub async fn proxy_request(
    method: &str,
    path: &str,
    body: Option<Vec<u8>>,
    headers: Vec<(String, String)>,
) -> Result<epochalquant_frontend::ProxyResponse, String> {
    let window = web_sys::window().ok_or("No window")?;
    let mut last_error = String::new();
    let urls = candidate_proxy_urls(path);

    for (index, url) in urls.iter().enumerate() {
        let mut init = web_sys::RequestInit::new();
        init.set_method(method);
        init.set_credentials(web_sys::RequestCredentials::Include);

        if let Some(body_bytes) = body.as_ref() {
            if !body_bytes.is_empty() {
                let array = js_sys::Uint8Array::from(body_bytes.as_slice());
                init.set_body(&array.into());
            }
        }

        let request = match web_sys::Request::new_with_str_and_init(url, &init) {
            Ok(req) => req,
            Err(e) => {
                last_error = format!("request build error: {e:?}");
                continue;
            }
        };
        let request_headers = request.headers();
        for (key, value) in headers.iter() {
            if !key.trim().is_empty() {
                let _ = request_headers.set(key, value);
            }
        }

        let response_value = match JsFuture::from(window.fetch_with_request(&request)).await {
            Ok(value) => value,
            Err(e) => {
                let raw = format!("{e:?}");
                if raw.to_lowercase().contains("failed to fetch") {
                    last_error = "fetch failed: network/CORS error reaching backend".to_string();
                } else {
                    last_error = format!("fetch failed: {raw}");
                }
                continue;
            }
        };
        let response: web_sys::Response = match response_value.dyn_into() {
            Ok(resp) => resp,
            Err(_) => {
                last_error = "Failed to cast response".to_string();
                continue;
            }
        };
        let status = response.status();
        let content_type = response
            .headers()
            .get("content-type")
            .ok()
            .flatten()
            .unwrap_or_default();

        let buffer = JsFuture::from(
            response
                .array_buffer()
                .map_err(|e| format!("array_buffer failed: {e:?}"))?,
        )
            .await
            .map_err(|e| format!("array_buffer await failed: {e:?}"))?;
        let bytes = js_sys::Uint8Array::new(&buffer).to_vec();

        let should_retry_next =
            index + 1 < urls.len() && matches!(status, 404 | 405 | 501);
        if should_retry_next {
            continue;
        }

        return Ok(epochalquant_frontend::ProxyResponse {
            status: status.into(),
            body: bytes,
            content_type,
        });
    }

    Err(if last_error.is_empty() {
        "All request targets failed".to_string()
    } else {
        last_error
    })
}

#[cfg(target_arch = "wasm32")]
fn candidate_proxy_urls(path: &str) -> Vec<String> {
    let normalized = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    let mut urls = vec![normalized.clone()];

    if let Some(window) = web_sys::window() {
        if let Ok(value) = js_sys::Reflect::get(&window, &JsValue::from_str("EPOCHALQUANT_API_BASE"))
        {
            if let Some(base) = value.as_string() {
                let candidate = format!("{}{}", base.trim_end_matches('/'), normalized);
                if !urls.contains(&candidate) {
                    urls.push(candidate);
                }
            }
        }

        let location = window.location();
        if let (Ok(protocol), Ok(hostname), Ok(port)) =
            (location.protocol(), location.hostname(), location.port())
        {
            if port != "5000" {
                let candidate = format!("{protocol}//{hostname}:5000{normalized}");
                if !urls.contains(&candidate) {
                    urls.push(candidate);
                }
            }
        }
    }

    urls
}
