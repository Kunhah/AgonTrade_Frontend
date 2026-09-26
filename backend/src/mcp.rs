//! Remote MCP server for the product APIs, served at `POST /mcp`.
//!
//! An AI agent (Claude Code, Cursor, Codex…) connects to `<site>/mcp` with the
//! person's product API key and gets the `/api/products/*` routes as tools.
//! Every tool call is forwarded to the bot service with that key, so auth,
//! tier limits and usage logging are exactly the REST path's — this module
//! adds no permissions of its own.
//!
//! Transport is MCP "Streamable HTTP" in its stateless form: each POST carries
//! one JSON-RPC message and gets one JSON response (no SSE stream, no session
//! id). `GET /mcp` answers 405, which the spec defines as "no server-initiated
//! stream here".

use axum::{
    extract::Extension,
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::api_client::ApiClient;

/// Written as the exact word so `scripts/apply_brand.sh` renames it per brand.
const BRAND_NAME: &str = "EpochalQuant";

/// Newest first. We answer with the client's version when we support it,
/// otherwise with our newest and let the client decide.
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

/// Lowercase, dash-separated brand, e.g. "epochalquant" or "axiom-finance".
/// Used as the MCP server name clients show and key their config on.
pub fn server_slug() -> String {
    BRAND_NAME.to_lowercase().replace(' ', "-")
}

pub async fn get_handler() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [(header::ALLOW, "POST")],
        "This MCP endpoint is stateless: send JSON-RPC over POST.",
    )
        .into_response()
}

pub async fn post_handler(
    Extension(api_client): Extension<Arc<ApiClient>>,
    headers: HeaderMap,
    body: String,
) -> Response {
    // DNS-rebinding guard from the MCP spec: a browser page on another origin
    // must not be able to drive this endpoint. Non-browser clients send no
    // Origin header and pass.
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        if !origin_allowed(origin) {
            return (StatusCode::FORBIDDEN, "Origin not allowed").into_response();
        }
    }

    let message: Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(e) => return rpc_error(Value::Null, PARSE_ERROR, &format!("Invalid JSON: {e}")),
    };
    if message.is_array() {
        // Batching was removed from the protocol in 2025-06-18.
        return rpc_error(Value::Null, INVALID_REQUEST, "JSON-RPC batches are not supported");
    }

    let method = message.get("method").and_then(Value::as_str).unwrap_or("");
    let Some(id) = message.get("id").cloned() else {
        // Notifications (e.g. notifications/initialized) and responses get
        // 202 with no body.
        return StatusCode::ACCEPTED.into_response();
    };
    let params = message.get("params").cloned().unwrap_or(Value::Null);

    match method {
        "initialize" => rpc_result(id, initialize_result(&params)),
        "ping" => rpc_result(id, json!({})),
        "tools/list" => rpc_result(id, json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return rpc_error(id, INVALID_PARAMS, "tools/call needs a tool name");
            };
            let Some(tool) = find_tool(name) else {
                return rpc_error(id, INVALID_PARAMS, &format!("Unknown tool: {name}"));
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            rpc_result(id, call_tool(&api_client, &headers, tool, args).await)
        }
        _ => rpc_error(id, METHOD_NOT_FOUND, &format!("Method not found: {method}")),
    }
}

fn initialize_result(params: &Value) -> Value {
    let requested = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or("");
    let version = SUPPORTED_PROTOCOL_VERSIONS
        .iter()
        .find(|v| **v == requested)
        .copied()
        .unwrap_or(SUPPORTED_PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": {
            "name": server_slug(),
            "title": BRAND_NAME,
            "version": env!("CARGO_PKG_VERSION"),
        },
        "instructions": format!(
            "{BRAND_NAME} research tools: backtest and Monte Carlo test trading strategies, read the \
             user's portfolio, and quote DEX swaps (quotes only; nothing is ever traded). Results \
             describe historical or simulated performance, never a forecast: report drawdown and \
             trade count next to return, and say plainly when a strategy fails to beat holding the \
             asset. Full guide: {}/SKILL.md",
            base_url()
        ),
    })
}

// ---------------------------------------------------------------------------
// Tools
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum Upstream {
    Get(&'static str),
    Post(&'static str),
}

struct Tool {
    name: &'static str,
    title: &'static str,
    description: &'static str,
    upstream: Upstream,
    /// Argument substituted for `{id}` / `{bot_id}` in the path. It is taken
    /// out of the arguments; whatever remains becomes the POST body.
    path_arg: Option<&'static str>,
    read_only: bool,
    schema: fn() -> Value,
}

const TOOLS: &[Tool] = &[
    Tool {
        name: "run_backtest",
        title: "Run backtest",
        description: "Backtest a trading strategy on historical data. Omit bot_id to run a preview \
            from the strategy in `parameters` (results returned inline, nothing saved); pass a \
            saved bot's bot_id to backtest that bot and save the run. Include realistic fees and \
            slippage in parameters.backtest. Bot fields are documented at <site>/bot-json-guide.",
        upstream: Upstream::Post("/api/products/research/backtests"),
        path_arg: None,
        read_only: false,
        schema: backtest_schema,
    },
    Tool {
        name: "get_backtest",
        title: "Get backtest",
        description: "Fetch a saved backtest by its id.",
        upstream: Upstream::Get("/api/products/research/backtests/{id}"),
        path_arg: Some("id"),
        read_only: true,
        schema: id_schema,
    },
    Tool {
        name: "list_bot_backtests",
        title: "List bot backtests",
        description: "List saved backtests for one of the user's bots.",
        upstream: Upstream::Get("/api/products/research/backtests/bot/{bot_id}"),
        path_arg: Some("bot_id"),
        read_only: true,
        schema: bot_id_schema,
    },
    Tool {
        name: "run_monte_carlo",
        title: "Run Monte Carlo",
        description: "Stress-test over many simulated price paths. mode \"strategy_replay\" runs \
            the strategy in parameters.bot on every path (\"does this strategy hold up?\"); mode \
            \"stochastic\" models the asset only and ignores the strategy (\"what range of \
            outcomes does this market allow?\"). Omit bot_id for a preview.",
        upstream: Upstream::Post("/api/products/research/monte-carlo"),
        path_arg: None,
        read_only: false,
        schema: monte_carlo_schema,
    },
    Tool {
        name: "get_monte_carlo",
        title: "Get Monte Carlo run",
        description: "Fetch a saved Monte Carlo simulation by its id.",
        upstream: Upstream::Get("/api/products/research/monte-carlo/{id}"),
        path_arg: Some("id"),
        read_only: true,
        schema: id_schema,
    },
    Tool {
        name: "list_bot_monte_carlo",
        title: "List bot Monte Carlo runs",
        description: "List saved Monte Carlo simulations for one of the user's bots.",
        upstream: Upstream::Get("/api/products/research/monte-carlo/bot/{bot_id}"),
        path_arg: Some("bot_id"),
        read_only: true,
        schema: bot_id_schema,
    },
    Tool {
        name: "portfolio_summary",
        title: "Portfolio summary",
        description: "The user's holdings and totals across connected exchanges.",
        upstream: Upstream::Get("/api/products/portfolio/summary"),
        path_arg: None,
        read_only: true,
        schema: empty_schema,
    },
    Tool {
        name: "portfolio_sync",
        title: "Sync portfolio",
        description: "Refresh the user's holdings from their connected exchanges. Reads balances \
            only; places no orders.",
        upstream: Upstream::Post("/api/products/portfolio/sync"),
        path_arg: None,
        read_only: false,
        schema: empty_schema,
    },
    Tool {
        name: "quote_evm_swap",
        title: "Quote EVM swap",
        description: "Price a token swap on an EVM chain through DEX aggregators. Returns a quote \
            only; never signs or sends a transaction. Quotes expire after about 60 seconds.",
        upstream: Upstream::Post("/api/products/dex/evm/quote"),
        path_arg: None,
        read_only: true,
        schema: evm_quote_schema,
    },
    Tool {
        name: "quote_solana_swap",
        title: "Quote Solana swap",
        description: "Price a token swap on Solana. Returns a quote only; never signs or sends a \
            transaction. Quotes expire after about 60 seconds.",
        upstream: Upstream::Post("/api/products/dex/solana/quote"),
        path_arg: None,
        read_only: true,
        schema: solana_quote_schema,
    },
];

fn find_tool(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.name == name)
}

fn tool_definitions() -> Vec<Value> {
    let site = base_url();
    TOOLS
        .iter()
        .map(|t| {
            json!({
                "name": t.name,
                "title": t.title,
                "description": t.description.replace("<site>", &site),
                "inputSchema": (t.schema)(),
                "annotations": {
                    "title": t.title,
                    "readOnlyHint": t.read_only,
                    // Nothing here moves funds or deletes data.
                    "destructiveHint": false,
                    // These reach third-party services (DEX aggregators,
                    // the user's exchanges); the rest stay on our data.
                    "openWorldHint": t.name.starts_with("quote_") || t.name == "portfolio_sync",
                },
            })
        })
        .collect()
}

async fn call_tool(
    api_client: &ApiClient,
    headers: &HeaderMap,
    tool: &Tool,
    mut args: Value,
) -> Value {
    let Some(api_key) = extract_product_key(headers) else {
        return tool_error(format!(
            "No API key. Create one at {}/profile (Developer API keys) and send it as the \
             `x-api-key` header, or as `Authorization: Bearer eqapi_live_...`.",
            base_url()
        ));
    };
    if !args.is_object() {
        return tool_error("Arguments must be a JSON object.".to_string());
    }

    let path = match build_path(tool, &mut args) {
        Ok(p) => p,
        Err(message) => return tool_error(message),
    };

    let result = match tool.upstream {
        Upstream::Get(_) => api_client.get_json_with_api_key(&api_key, &path).await,
        Upstream::Post(_) => {
            api_client
                .post_json_with_api_key(&api_key, &path, &args)
                .await
        }
    };

    match result {
        Ok(value) => json!({
            "content": [{
                "type": "text",
                "text": serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string()),
            }],
            "isError": false,
        }),
        Err(e) => {
            let (status, detail) = crate::parse_upstream_error(&e);
            tracing::warn!(tool = tool.name, status, "mcp tool call failed upstream");
            tool_error(explain_upstream_error(status, &detail))
        }
    }
}

/// Fill the path placeholder from the arguments. Ids are checked as UUIDs so
/// nothing but a UUID is ever spliced into the upstream path.
fn build_path(tool: &Tool, args: &mut Value) -> Result<String, String> {
    let template = match tool.upstream {
        Upstream::Get(p) | Upstream::Post(p) => p,
    };
    let Some(arg) = tool.path_arg else {
        return Ok(template.to_string());
    };
    let raw = args
        .as_object_mut()
        .and_then(|m| m.remove(arg))
        .and_then(|v| v.as_str().map(str::to_string))
        .ok_or_else(|| format!("`{arg}` is required."))?;
    let id = uuid::Uuid::parse_str(raw.trim()).map_err(|_| format!("`{arg}` must be a UUID."))?;
    Ok(template.replace(&format!("{{{arg}}}"), &id.to_string()))
}

/// Turn the upstream status into a next step an agent can act on; the raw
/// detail follows so nothing is hidden.
fn explain_upstream_error(status: u16, detail: &str) -> String {
    let hint = match status {
        400 if detail.contains("research_policy_violation") => {
            "A plan limit was reached (see `field`, `requested`, `allowed`). Shrink the request or tell the user; don't retry unchanged."
        }
        400 => "The request was rejected. Fix the arguments using the detail below.",
        401 => "The API key is missing, unknown, revoked or expired. Ask the user for a working key.",
        403 if detail.contains("paid_plan_required") => {
            "API access needs a paid plan and this account is on the free plan. Tell the user; retrying won't help."
        }
        403 => "The key lacks permission for this tool, or the bot belongs to someone else.",
        404 => "Not found. Check the id.",
        502 => "An upstream service (exchange, market data, DEX) failed. Retry once, then report it.",
        503 => "Research capacity is busy or a backend is down. Wait a minute and retry once.",
        _ => "The request failed.",
    };
    format!("HTTP {status}. {hint}\n\n{detail}")
}

fn tool_error(message: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": message }],
        "isError": true,
    })
}

/// `x-api-key`, `Authorization: ApiKey …`, or `Authorization: Bearer
/// eqapi_live_…` — the last because many MCP clients can only set a bearer
/// token. A bearer value that is not a product key (a session JWT) is ignored
/// on purpose: this endpoint is for keys the user can see and revoke.
fn extract_product_key(headers: &HeaderMap) -> Option<String> {
    if let Some(key) = headers
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|k| !k.is_empty())
    {
        return Some(key.to_string());
    }
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())?
        .trim();
    let key = auth
        .strip_prefix("ApiKey ")
        .or_else(|| auth.strip_prefix("Bearer ").filter(|k| k.trim().starts_with("eqapi_")))?
        .trim();
    (!key.is_empty()).then(|| key.to_string())
}

fn origin_allowed(origin: &str) -> bool {
    let origin = origin.trim_end_matches('/');
    origin == base_url() || origin.starts_with("http://localhost") || origin.starts_with("http://127.0.0.1")
}

fn base_url() -> String {
    std::env::var("APP_BASE_URL")
        .ok()
        .map(|v| v.trim().trim_end_matches('/').to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "http://localhost:5000".to_string())
}

fn rpc_result(id: Value, result: Value) -> Response {
    Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })).into_response()
}

fn rpc_error(id: Value, code: i64, message: &str) -> Response {
    Json(json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    }))
    .into_response()
}

// ---------------------------------------------------------------------------
// Input schemas
// ---------------------------------------------------------------------------

fn empty_schema() -> Value {
    json!({ "type": "object", "properties": {}, "additionalProperties": false })
}

fn id_schema() -> Value {
    json!({
        "type": "object",
        "properties": { "id": { "type": "string", "format": "uuid", "description": "Run id returned when the run was saved." } },
        "required": ["id"],
        "additionalProperties": false
    })
}

fn bot_id_schema() -> Value {
    json!({
        "type": "object",
        "properties": { "bot_id": { "type": "string", "format": "uuid", "description": "Id of one of the user's saved bots." } },
        "required": ["bot_id"],
        "additionalProperties": false
    })
}

fn strategy_parameters_schema() -> Value {
    json!({
        "type": "object",
        "description": "Strategy envelope: { symbol, timeframe, bot: {name, broker, symbol, quantity, ...}, backtest: {broker_fee_bps, slippage_bps} }.",
        "properties": {
            "symbol": { "type": "string", "examples": ["BTCUSDT"] },
            "timeframe": { "type": "string", "examples": ["1h", "15m", "1d"] },
            "bot": {
                "type": "object",
                "description": "Same fields as a bot in the app, e.g. {\"name\":\"btc-sim\",\"broker\":\"binance_spot\",\"symbol\":\"BTCUSDT\",\"quantity\":0.01}."
            },
            "backtest": {
                "type": "object",
                "properties": {
                    "broker_fee_bps": { "type": "number" },
                    "slippage_bps": { "type": "number" }
                }
            }
        }
    })
}

fn backtest_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "backtest_name": { "type": "string" },
            "initial_balance": { "type": "number", "exclusiveMinimum": 0 },
            "start_date": { "type": "string", "format": "date", "description": "YYYY-MM-DD" },
            "end_date": { "type": "string", "format": "date", "description": "YYYY-MM-DD, after start_date" },
            "parameters": strategy_parameters_schema(),
            "bot_id": { "type": "string", "format": "uuid", "description": "Optional saved bot; omit for a preview run." }
        },
        "required": ["backtest_name", "initial_balance", "start_date", "end_date", "parameters"]
    })
}

fn monte_carlo_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "simulation_name": { "type": "string" },
            "iterations": { "type": "integer", "minimum": 1, "description": "Capped by the user's plan." },
            "initial_balance": { "type": "number", "exclusiveMinimum": 0 },
            "mode": { "type": "string", "enum": ["strategy_replay", "stochastic"], "default": "stochastic" },
            "parameters": strategy_parameters_schema(),
            "bot_id": { "type": "string", "format": "uuid", "description": "Optional saved bot; omit for a preview run." }
        },
        "required": ["simulation_name", "iterations", "initial_balance", "parameters"]
    })
}

fn evm_quote_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "chain": { "type": "string", "enum": ["ethereum", "bsc", "polygon", "arbitrum", "optimism", "base", "avalanche"] },
            "from_token": { "type": "string", "description": "Token contract address." },
            "to_token": { "type": "string", "description": "Token contract address." },
            "amount": { "type": "string", "description": "Whole number in the token's smallest unit (e.g. wei), as a string." },
            "slippage": { "type": "number", "description": "Percent; 0.5 means 0.5%." },
            "wallet_address": { "type": "string" }
        },
        "required": ["chain", "from_token", "to_token", "amount", "wallet_address"],
        "additionalProperties": false
    })
}

fn solana_quote_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "from_token": { "type": "string", "description": "Token mint address." },
            "to_token": { "type": "string", "description": "Token mint address." },
            "amount": { "type": "string", "description": "Whole number in the token's smallest unit (e.g. lamports), as a string." },
            "slippage": { "type": "number", "description": "Percent; 0.5 means 0.5%." },
            "wallet_address": { "type": "string" }
        },
        "required": ["from_token", "to_token", "amount"],
        "additionalProperties": false
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn tool_names_are_unique_and_schemas_are_objects() {
        let mut names: Vec<_> = TOOLS.iter().map(|t| t.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), TOOLS.len());
        for t in TOOLS {
            assert_eq!((t.schema)()["type"], "object", "{}", t.name);
        }
    }

    #[test]
    fn path_arg_must_be_a_uuid() {
        let tool = find_tool("get_backtest").unwrap();
        let mut ok = json!({ "id": "7f1c1d8e-6a0b-4a4e-9a57-0c7c9a0e3b11" });
        assert_eq!(
            build_path(tool, &mut ok).unwrap(),
            "/api/products/research/backtests/7f1c1d8e-6a0b-4a4e-9a57-0c7c9a0e3b11"
        );
        assert!(ok.as_object().unwrap().is_empty());
        let mut traversal = json!({ "id": "../../admin/users" });
        assert!(build_path(tool, &mut traversal).is_err());
        assert!(build_path(tool, &mut json!({})).is_err());
    }

    #[test]
    fn bearer_only_counts_when_it_is_a_product_key() {
        let mut h = HeaderMap::new();
        h.insert(header::AUTHORIZATION, HeaderValue::from_static("Bearer eyJhbGciOi.jwt"));
        assert_eq!(extract_product_key(&h), None);
        h.insert(header::AUTHORIZATION, HeaderValue::from_static("Bearer eqapi_live_abc"));
        assert_eq!(extract_product_key(&h).as_deref(), Some("eqapi_live_abc"));
        h.insert("x-api-key", HeaderValue::from_static("eqapi_live_xyz"));
        assert_eq!(extract_product_key(&h).as_deref(), Some("eqapi_live_xyz"));
    }

    #[test]
    fn initialize_negotiates_version() {
        let known = initialize_result(&json!({ "protocolVersion": "2025-06-18" }));
        assert_eq!(known["protocolVersion"], "2025-06-18");
        let unknown = initialize_result(&json!({ "protocolVersion": "1999-01-01" }));
        assert_eq!(unknown["protocolVersion"], SUPPORTED_PROTOCOL_VERSIONS[0]);
        assert!(known["capabilities"]["tools"].is_object());
    }

    async fn rpc(headers: HeaderMap, body: Value) -> (StatusCode, Value) {
        // Nothing below reaches the upstream: an unused address is fine.
        let client = Arc::new(ApiClient::new("http://127.0.0.1:9".to_string()));
        let resp = post_handler(Extension(client), headers, body.to_string()).await;
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, json)
    }

    #[tokio::test]
    async fn handshake_list_and_keyless_call() {
        let (status, init) = rpc(
            HeaderMap::new(),
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(init["id"], 1);
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");

        let (status, _) = rpc(
            HeaderMap::new(),
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);

        let (_, list) = rpc(HeaderMap::new(), json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).await;
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), TOOLS.len());

        let (_, call) = rpc(
            HeaderMap::new(),
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"portfolio_summary","arguments":{}}}),
        )
        .await;
        assert_eq!(call["result"]["isError"], true);
        assert!(call["result"]["content"][0]["text"].as_str().unwrap().contains("No API key"));

        let (_, unknown) = rpc(HeaderMap::new(), json!({"jsonrpc":"2.0","id":4,"method":"nope"})).await;
        assert_eq!(unknown["error"]["code"], METHOD_NOT_FOUND);
    }

    #[tokio::test]
    async fn foreign_browser_origin_is_refused() {
        let mut h = HeaderMap::new();
        h.insert(header::ORIGIN, HeaderValue::from_static("https://evil.example"));
        let (status, _) = rpc(h, json!({"jsonrpc":"2.0","id":1,"method":"ping"})).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    #[test]
    fn slug_is_lowercase_and_dashed() {
        let slug = server_slug();
        assert!(!slug.contains(' '));
        assert_eq!(slug, slug.to_lowercase());
    }
}
