# EpochalQuant Solana Program (`epochal_swap`)

Asset-agnostic trading + treasury infrastructure on Solana. The bot
operator deposits a user's tokens into program-owned vault accounts and
issues swap instructions that CPI Jupiter v6. Volume fees are
realised only on settlement (closing into the deployment's configured
settlement asset), so intermediate hops are fee-free.

The settlement asset is configured at `initialize_protocol` time. AUDD
is the first production target — see [AUDD_GRANT.md](../../AUDD_GRANT.md)
for the grant pitch. The plain-language technical reference is in
[SOLANA.md](../../SOLANA.md).

## Layout

```
solana_program/
├── Anchor.toml
├── Cargo.toml                                # workspace
└── programs/
    └── epochal_swap/
        ├── Cargo.toml                        # anchor-* + pyth-solana-receiver-sdk
        └── src/
            ├── lib.rs                        # #[program] entry, dispatches
            ├── instructions.rs               # per-instruction handlers + events
            ├── state.rs                      # ProtocolConfig, UserVault, RiskConfig, presets
            └── error.rs                      # error codes
```

## Build / deploy

Requires the Solana CLI (≥ 1.18) and Anchor (≥ 0.30):

```bash
sh -c "$(curl -sSfL https://release.anza.xyz/stable/install)"
cargo install --git https://github.com/coral-xyz/anchor avm --force
avm install 0.30.1 && avm use 0.30.1

cd EpochalQuant_Frontend/solana_program
anchor build
anchor deploy --provider.cluster devnet
anchor deploy --provider.cluster mainnet
```

After deploy, replace the placeholder program id in `Anchor.toml` and
`lib.rs` `declare_id!` with the deployed address, and run
`initialize_protocol` once per environment.

`initialize_protocol` arguments:

| Arg | Value (AUDD deployment example) |
|---|---|
| `fee_receiver` | wallet pubkey; settlement ATA derived |
| `jupiter_program` | `JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4` |
| `settlement_mint` | `AUDDttiEpCydTm7joUMbYddm72jAWXZnCpPZtDoxqBSw` (AUDD) |
| `settlement_decimals` | `6` |
| `settlement_pyth_feed_id` | Pyth FX.AUD/USD: `0x67a6f93030420c1c…2854a80` |
| `settlement_pyth_max_staleness_secs` | `60` |

For a USD-pegged stablecoin deployment (USDC, USDT, EURC), pass
`[0u8; 32]` as `settlement_pyth_feed_id` to skip the oracle entirely.

## Instructions

| Name | Caller | Purpose |
| --- | --- | --- |
| `initialize_protocol` | deployer | Bootstrap singleton config: authority, fee receiver, Jupiter id, settlement asset (mint + decimals + optional Pyth feed). |
| `initialize_user_vault` | user | Create the `UserVault` and `RiskConfig` PDAs in one transaction with permissive defaults. |
| `deposit` | user | Move tokens from user ATA into program-owned vault account. |
| `withdraw` | user | Move tokens back from vault to user ATA. |
| `swap_via_jupiter` | bot | CPI Jupiter; verify `min_amount_out`. **No fee.** Allowlist-gated. Emits `SwapExecuted`. |
| `settle` | bot | CPI Jupiter routing into the settlement mint; skim `fee_bps × settlement_received / 10_000` (a volume fee on realised notional) to fee receiver's settlement ATA; advance HWM. Emits `Settled` with realised settlement/USD price. |
| `update_jupiter_program` | bot | Re-point Jupiter program id after a Jupiter upgrade. |
| `update_risk_config` | user | Tighten/loosen max position, daily loss, mint allowlist. |

## Fee model

Volume fees realise **only** on `settle`. The handler takes `fee_bps`
per call (capped at 100 bps / 1% on-chain) and charges a bps slice of
the settlement-asset notional realised this settle — win or lose:

```
settlement_received = balance_after − balance_before
fee                 = settlement_received × fee_bps / 10_000
new_hwm             = max(prior_hwm, balance_after − fee)
```

The bot resolves `fee_bps` off-chain via
`api::billing_tiers::volume_fee_bps_for_tier` (Starter 0.25% →
Fund 0.03%) and passes the user's tier rate in. The fee is on volume,
not profit, so it is kept deliberately tiny; the high-water-mark is
retained only for the daily-loss circuit breaker and accounting.

## Events

`SwapExecuted` and `Settled` are Anchor events emitted on every swap
and settle. The `Settled` event carries the realised Pyth price (or
zeros when the oracle is disabled) and lifetime counters needed by the
public treasury dashboard at
[`GET /api/v1/solana/treasury`](../../EpochalQuant_Bot/src/api/solana_treasury.rs).

## Adding a new stablecoin

1. (Optional) drop a new preset module in
   [state.rs::presets](programs/epochal_swap/src/state.rs).
2. Deploy a fresh instance of the program (one settlement mint per
   deployment).
3. Run `initialize_protocol` with the new mint, decimals, and either a
   real Pyth `<X>/USD` feed id or `[0u8; 32]` to skip the oracle.

## Future work

* Persistent indexer for the treasury dashboard.
* `read_user_vault` / `update_risk_config` HTTP endpoints on the bot
  side so the agent's tools become operational.
* Direct Phoenix / Drift / Kamino integrations alongside Jupiter
  aggregation.
* Admin instruction to migrate the protocol authority for key rotation.
