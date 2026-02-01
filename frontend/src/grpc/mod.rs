pub mod epochalquant_bot {
    tonic::include_proto!("epochalquant.bot");
}

pub mod epochalquant_frontend {
    tonic::include_proto!("epochalquant.frontend");
}

#[cfg(target_arch = "wasm32")]
fn grpc_base_url() -> Result<String, String> {
    let window = web_sys::window().ok_or("No window")?;
    let location = window.location();
    let protocol = location.protocol().map_err(|_| "Missing protocol")?;
    let host = location.hostname().map_err(|_| "Missing hostname")?;
    Ok(format!("{protocol}//{host}:5001"))
}

#[cfg(target_arch = "wasm32")]
fn frontend_grpc_base_url() -> Result<String, String> {
    let window = web_sys::window().ok_or("No window")?;
    let location = window.location();
    let protocol = location.protocol().map_err(|_| "Missing protocol")?;
    let host = location.hostname().map_err(|_| "Missing hostname")?;
    Ok(format!("{protocol}//{host}:5002"))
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
    let mut client = grpc_client().await?;
    let mut request = tonic::Request::new(epochalquant_bot::BotActionRequest {
        bot_id: bot_id.to_string(),
    });
    let response = client
        .start_bot(request)
        .await
        .map_err(|e| format!("gRPC start_bot failed: {e}"))?
        .into_inner();
    if response.ok {
        Ok(())
    } else {
        Err(response.message)
    }
}

#[cfg(target_arch = "wasm32")]
pub async fn stop_bot(bot_id: &str) -> Result<(), String> {
    let mut client = grpc_client().await?;
    let mut request = tonic::Request::new(epochalquant_bot::BotActionRequest {
        bot_id: bot_id.to_string(),
    });
    let response = client
        .stop_bot(request)
        .await
        .map_err(|e| format!("gRPC stop_bot failed: {e}"))?
        .into_inner();
    if response.ok {
        Ok(())
    } else {
        Err(response.message)
    }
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
    let mut client = frontend_grpc_client().await?;
    let mut header_map = std::collections::HashMap::new();
    for (key, value) in headers {
        if !key.trim().is_empty() {
            header_map.insert(key, value);
        }
    }
    let request = epochalquant_frontend::ProxyRequest {
        method: method.to_string(),
        path: path.to_string(),
        body: body.unwrap_or_default(),
        headers: header_map,
    };
    let response = client
        .proxy(tonic::Request::new(request))
        .await
        .map_err(|e| format!("gRPC proxy failed: {e}"))?;
    Ok(response.into_inner())
}
