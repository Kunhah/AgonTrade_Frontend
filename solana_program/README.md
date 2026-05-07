# EpochalQuant Solana Program (`epochal_swap`)

Solana counterpart to the EVM `SwapPerformance` contract. The bot operator
deposits a user's tokens into program-owned vault accounts and then issues
`swap_via_jupiter` instructions that CPI into Jupiter v6 to perform the
actual swap. Realized output stays in the user's vault; a per-user
`fee_bps` is skimmed from the realized profit and forwarded to the
protocol's fee receiver, matching the inverted-ladder fee model on EVM
(Starter 19.9% → Fund 2.9%).

## Layout

```
solana_program/
├── Anchor.toml
├── Cargo.toml                                # workspace
└── programs/
    └── epochal_swap/
        ├── Cargo.toml
        └── src/
            ├── lib.rs                        # #[program] entry, dispatches
            ├── instructions.rs               # per-instruction handlers
            ├── state.rs                      # ProtocolConfig + UserVault PDAs
            └── error.rs                      # error codes
```

## Build / deploy

Requires the Solana CLI (≥ 1.18) and Anchor (≥ 0.30):

```bash
# install once:
sh -c "$(curl -sSfL https://release.anza.xyz/stable/install)"
cargo install --git https://github.com/coral-xyz/anchor avm --force
avm install 0.30.1 && avm use 0.30.1

cd EpochalQuant_Frontend/solana_program
anchor build                                  # produces target/deploy/epochal_swap.so + idl
anchor deploy --provider.cluster mainnet      # writes the on-chain program id

# After deploy, replace the placeholder program id in Anchor.toml + lib.rs
# `declare_id!` with the actual deployed address.
```

Then run, once per environment, the `initialize_protocol` instruction to
set the fee receiver and Jupiter v6 program id (`JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4`
on mainnet).

## Instructions

| Name                     | Caller   | Purpose                                                       |
| ------------------------ | -------- | ------------------------------------------------------------- |
| `initialize_protocol`    | deployer | Bootstrap singleton config (authority + fee receiver + Jupiter id). |
| `initialize_user_vault`  | user     | Create the user's `UserVault` PDA.                            |
| `deposit`                | user     | Move tokens from user ATA into program-owned vault account.    |
| `withdraw`               | user     | Move tokens back from vault to user ATA.                       |
| `swap_via_jupiter`       | bot      | CPI Jupiter; verify min-out; skim `fee_bps` to fee receiver.   |
| `update_jupiter_program` | bot      | Re-point Jupiter program id after a Jupiter upgrade.           |

## Fee model

`swap_via_jupiter` takes `fee_bps` per call, capped at 2000 bps (20%) — the
same `MAX_FEE_BPS` enforced by the EVM contract. The bot resolves
`fee_bps` off-chain via `api::billing_tiers::performance_fee_bps_for_tier`
and passes the user's tier rate in. Fee is computed as
`fee_amount = (amount_out * fee_bps) / 10_000` and transferred to the
configured `fee_receiver_token_account` in the same transaction.

The fee comes out of the realized output, not the user's wallet — the
user's vault credits the post-fee amount only. This mirrors the EVM
`SwapPerformance._Swap` flow after the PR2-A fix.

## Future work

* Replace the placeholder `EpochSWaP111…` program id in `lib.rs` and
  `Anchor.toml` with the deployed mainnet address once `anchor deploy`
  completes.
* Wire a Pyth (or Switchboard) price feed so `swap_via_jupiter` can
  compute USD-denominated profit and apply `fee_bps` only to the gain
  above the high-water-mark, matching the EVM `_settlePerformanceFee`.
* Add an admin instruction to migrate the protocol authority for key
  rotation.
