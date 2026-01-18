pub mod epochalquant_bot {
    tonic::include_proto!("epochalquant.bot");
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
async fn grpc_client(
) -> Result<epochalquant_bot::bot_service_client::BotServiceClient<tonic_web_wasm_client::Client>, String> {
    let url = grpc_base_url()?;
    Ok(epochalquant_bot::bot_service_client::BotServiceClient::new(
        tonic_web_wasm_client::Client::new(url),
    ))
}

#[cfg(target_arch = "wasm32")]
fn set_auth_metadata(token: &str, request: &mut tonic::Request<impl Send + Sync>) -> Result<(), String> {
    let value = format!("Bearer {token}")
        .parse()
        .map_err(|_| "Invalid auth token")?;
    request.metadata_mut().insert("authorization", value);
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub async fn list_bots(token: &str) -> Result<Vec<epochalquant_bot::BotSummary>, String> {
    let mut client = grpc_client().await?;
    let mut request = tonic::Request::new(epochalquant_bot::ListBotsRequest {
        user_id: String::new(),
        symbol: String::new(),
        active_only: false,
    });
    set_auth_metadata(token, &mut request)?;
    let response = client
        .list_bots(request)
        .await
        .map_err(|e| format!("gRPC list_bots failed: {e}"))?;
    Ok(response.into_inner().bots)
}

#[cfg(target_arch = "wasm32")]
pub async fn list_brokers(token: &str) -> Result<Vec<epochalquant_bot::BrokerInfo>, String> {
    let mut client = grpc_client().await?;
    let mut request = tonic::Request::new(epochalquant_bot::ListBrokersRequest {});
    set_auth_metadata(token, &mut request)?;
    let response = client
        .list_brokers(request)
        .await
        .map_err(|e| format!("gRPC list_brokers failed: {e}"))?;
    Ok(response.into_inner().brokers)
}

#[cfg(target_arch = "wasm32")]
pub async fn start_bot(token: &str, bot_id: &str) -> Result<(), String> {
    let mut client = grpc_client().await?;
    let mut request = tonic::Request::new(epochalquant_bot::BotActionRequest {
        bot_id: bot_id.to_string(),
    });
    set_auth_metadata(token, &mut request)?;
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
pub async fn stop_bot(token: &str, bot_id: &str) -> Result<(), String> {
    let mut client = grpc_client().await?;
    let mut request = tonic::Request::new(epochalquant_bot::BotActionRequest {
        bot_id: bot_id.to_string(),
    });
    set_auth_metadata(token, &mut request)?;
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
