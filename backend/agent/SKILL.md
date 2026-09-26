---
name: epochalquant
description: Backtest and stress-test trading strategies, read a portfolio, and price DEX swaps through the EpochalQuant API. Use when a person asks you to test a trading idea, check how a strategy would have performed, run a Monte Carlo on it, summarise their EpochalQuant portfolio, or quote an on-chain swap.
---

# EpochalQuant for AI agents

EpochalQuant is a platform for building, validating and automating trading
strategies. This file tells you, an AI agent, how to use its API on behalf of
the person you are working for.

Base URL: `{{BASE_URL}}`

## 1. Get access

You need an API key that belongs to the person you are helping. API keys come
with EpochalQuant's paid plans; on the free plan the page offers an upgrade
instead of a key.

1. Ask them to sign in at {{BASE_URL}}/profile and open **Developer API keys**.
   If they have no account, they sign up at {{BASE_URL}}/register first. Signup
   is for people: it asks them to accept the terms and pass a captcha, so do not
   try to create an account yourself.
2. They click **Create key**, then give you the key. It starts with
   `eqapi_live_` and is shown to them only once.
3. Send it on every request:

```
x-api-key: eqapi_live_...
```

`Authorization: ApiKey eqapi_live_...` also works.

Rules for the key:
- Never ask for the person's password or session token. The key is all you need.
- Keep the key out of anything you publish: commits, logs, chat transcripts, issue text.
- If a key leaks, tell the person to revoke it on the same page and make a new one.

API access costs nothing beyond the plan. A key acts as its owner, with the owner's plan
limits (backtest length, Monte Carlo iterations, how many runs can happen at once).
If you hit a limit, the error says which one (see section 7).

## Prefer MCP? Connect once, get tools

If your client supports remote MCP servers, you can skip the raw HTTP below.
The same key works at `{{BASE_URL}}/mcp` (Streamable HTTP). Claude Code:

```bash
claude mcp add --transport http {{MCP_NAME}} {{BASE_URL}}/mcp --header "x-api-key: $EQ_API_KEY"
```

Other clients: point them at `{{BASE_URL}}/mcp` and send the key as
`x-api-key`, or as `Authorization: Bearer eqapi_live_...` if a bearer token is
all the client can set. The tools are `run_backtest`, `get_backtest`,
`list_bot_backtests`, `run_monte_carlo`, `get_monte_carlo`,
`list_bot_monte_carlo`, `portfolio_summary`, `portfolio_sync`,
`quote_evm_swap` and `quote_solana_swap`. They take the same arguments as the
routes below, and sections 7 and 8 apply to them too.

## 2. Check the key works

```bash
curl -s {{BASE_URL}}/api/products/portfolio/summary -H "x-api-key: $EQ_API_KEY"
```

A JSON portfolio summary means you are in. `401` means the key is wrong,
revoked or expired.

`GET {{BASE_URL}}/api/products/catalog` needs no key and lists every product route.

## 3. Backtest a strategy

`POST /api/products/research/backtests`

Leave out `bot_id` to run a **preview**: the strategy comes from the request,
results come back in the response, and nothing is saved. This is the normal path
for an agent.

```bash
curl -s {{BASE_URL}}/api/products/research/backtests \
  -H "x-api-key: $EQ_API_KEY" -H "content-type: application/json" \
  -d '{
    "backtest_name": "btc-1h-default",
    "initial_balance": 10000,
    "start_date": "2025-01-01",
    "end_date": "2025-12-31",
    "parameters": {
      "symbol": "BTCUSDT",
      "timeframe": "1h",
      "bot": {
        "name": "btc-sim",
        "broker": "binance_spot",
        "symbol": "BTCUSDT",
        "quantity": 0.01
      },
      "backtest": { "broker_fee_bps": 10, "slippage_bps": 5 }
    }
  }'
```

- Dates are `YYYY-MM-DD`, and `end_date` must be after `start_date`.
- `parameters.bot` takes the same fields as a bot in the app. Every field, with
  examples for futures, grids and on-chain bots, is at {{BASE_URL}}/bot-json-guide.
- Include realistic `broker_fee_bps` and `slippage_bps`. A backtest with no costs
  flatters the strategy.

The response includes `final_balance`, `return_pct`, `max_drawdown`,
`sharpe_ratio`, `total_trades`, `win_rate`, `slippage_paid`, `funding_paid` and a
plain-language `summary`.

To backtest a bot the person already saved in the app, pass its `bot_id`
instead. That run is saved and can be read back later:
- `GET /api/products/research/backtests/{id}`
- `GET /api/products/research/backtests/bot/{bot_id}`

## 4. Stress-test with Monte Carlo

`POST /api/products/research/monte-carlo`

```json
{
  "simulation_name": "btc-1h-replay",
  "iterations": 200,
  "initial_balance": 10000,
  "mode": "strategy_replay",
  "parameters": {
    "symbol": "BTCUSDT",
    "timeframe": "1h",
    "bot": { "name": "btc-sim", "broker": "binance_spot", "symbol": "BTCUSDT", "quantity": 0.01 }
  }
}
```

There are two modes:
- `"strategy_replay"` runs the strategy itself over many simulated price paths.
  Use it to answer "does this strategy hold up?"
- `"stochastic"` (the default) models the asset only and ignores the strategy.
  Use it to answer "what range of outcomes should I expect on this market?"

Saved runs can be read back with `GET /api/products/research/monte-carlo/{id}`
and `GET /api/products/research/monte-carlo/bot/{bot_id}`.

## 5. Portfolio

- `GET /api/products/portfolio/summary` returns the person's holdings and totals.
- `POST /api/products/portfolio/sync` refreshes holdings from their connected exchanges.

## 6. DEX swap quotes

These routes only return prices. They never sign or send a transaction.

`POST /api/products/dex/evm/quote`

```json
{
  "chain": "base",
  "from_token": "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913",
  "to_token": "0x4200000000000000000000000000000000000006",
  "amount": "100000000",
  "slippage": 0.5,
  "wallet_address": "0x..."
}
```

`chain` is one of `ethereum`, `bsc`, `polygon`, `arbitrum`, `optimism`, `base`,
`avalanche`.

`POST /api/products/dex/solana/quote`

```json
{
  "from_token": "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v",
  "to_token": "So11111111111111111111111111111111111111112",
  "amount": "100000000",
  "slippage": 0.5
}
```

For both routes:
- `amount` is a whole number in the token's smallest unit (wei, lamports, or 6
  decimals for USDC), sent as a string.
- `slippage` is a percentage (`0.5` means 0.5%).
- Quotes expire after about 60 seconds.

## 7. Errors

| Status | Meaning | What to do |
|---|---|---|
| 400 with `"error": "research_policy_violation"` | A plan limit was reached; `field`, `requested` and `allowed` say which | Shrink the request to fit, or tell the person; don't retry unchanged |
| 400 (other) | The request is malformed (bad date, missing field) | Fix the request using the message |
| 401 | The key is missing, unknown, revoked or expired | Ask the person for a working key |
| 403 with `"error": "paid_plan_required"` | The account is on the free plan | Tell the person; API access needs a paid plan |
| 403 (other) | The key lacks permission for this product, or the `bot_id` belongs to someone else | Ask for a key that includes it, or check the id |
| 404 | The id doesn't exist | Check the id |
| 502 | An upstream service (exchange, market data, DEX) failed | Retry once, then report it |
| 503 | Research capacity for the plan is busy, or a backend is down | Wait a minute and retry once |

## 8. How to report results

These are research tools. The numbers describe the past, not the future.

- Call a backtest result what it is: how the strategy **would have** performed
  on historical data, after the costs you set. It is not a forecast.
- Never tell the person a strategy "will make money" or quote a backtest return
  as expected profit.
- Report drawdown and trade count next to return. A high return from a handful of
  trades, or with a deep drawdown, is weak evidence.
- Before calling a strategy robust, check it on a period it wasn't tuned on
  (backtest a later date range) and with Monte Carlo `strategy_replay`.
- If the strategy doesn't beat simply holding the asset over the same period,
  say so plainly.
