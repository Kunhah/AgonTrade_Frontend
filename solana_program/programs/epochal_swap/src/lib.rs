//! EpochalQuant Solana swap program.
//!
//! Asset-agnostic trading and treasury infrastructure on Solana. The bot
//! operator deposits a user's tokens into program-owned vault accounts
//! and issues `swap_via_jupiter` instructions that CPI Jupiter v6.
//! Volume fees are realised only on `settle`, where a small bps slice of
//! the realised settlement-asset notional — denominated in the deployment's
//! configured settlement asset — is skimmed per the user's tier.
//!
//! The settlement asset is configured at `initialize_protocol` time. An
//! AUDD-settled deployment uses the AUDD mint and the Pyth FX.AUD/USD
//! feed (see [presets::audd]). A USDC- or USDT-settled deployment can
//! pass the disabled-feed sentinel and skip the oracle altogether.
//!
//! See `state.rs` for layouts + presets, `instructions.rs` for handlers
//! + events, and `error.rs` for failure modes. The grant proposal in
//! `AUDD_GRANT.md` (repo root) explains why an AUDD-settled deployment
//! is the first production target.

use anchor_lang::prelude::*;

pub mod error;
pub mod instructions;
pub mod state;

use crate::instructions::{
    Deposit, InitializeProtocol, InitializeUserVault, RelaySwap, Settle, SwapViaJupiter,
    UpdateJupiterProgram, UpdateRiskConfig, Withdraw,
};

declare_id!("EpochSWaP1111111111111111111111111111111111");

#[program]
pub mod epochal_swap {
    use super::*;

    /// Deploy-time bootstrap. Stores the bot operator's authority, the
    /// fee receiver, the Jupiter v6 program id, and the settlement
    /// asset for this deployment (mint + decimals + optional Pyth USD
    /// feed). Pass `[0u8; 32]` as `settlement_pyth_feed_id` to skip the
    /// oracle (USD-pegged stablecoins).
    pub fn initialize_protocol(
        ctx: Context<InitializeProtocol>,
        fee_receiver: Pubkey,
        jupiter_program: Pubkey,
        settlement_mint: Pubkey,
        settlement_decimals: u8,
        settlement_pyth_feed_id: [u8; 32],
        settlement_pyth_max_staleness_secs: u32,
    ) -> Result<()> {
        instructions::initialize_protocol(
            ctx,
            fee_receiver,
            jupiter_program,
            settlement_mint,
            settlement_decimals,
            settlement_pyth_feed_id,
            settlement_pyth_max_staleness_secs,
        )
    }

    pub fn initialize_user_vault(ctx: Context<InitializeUserVault>) -> Result<()> {
        instructions::initialize_user_vault(ctx)
    }

    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        instructions::deposit(ctx, amount)
    }

    pub fn withdraw(ctx: Context<Withdraw>, amount: u64) -> Result<()> {
        instructions::withdraw(ctx, amount)
    }

    /// Bot-only Jupiter swap. CPIs Jupiter, verifies the realized output
    /// against `min_amount_out`, and emits a `SwapExecuted` event. **No
    /// fee is charged here.**
    pub fn swap_via_jupiter(
        ctx: Context<SwapViaJupiter>,
        amount_in: u64,
        min_amount_out: u64,
        jupiter_swap_data: Vec<u8>,
    ) -> Result<()> {
        instructions::swap_via_jupiter(ctx, amount_in, min_amount_out, jupiter_swap_data)
    }

    /// User-signed, stateless, no-fee Jupiter relay. Parallel to EVM
    /// `SwapNoFee`. The user signs the outer transaction; the program
    /// CPIs Jupiter and emits a `RelaySwapExecuted` event for the
    /// treasury indexer. No vault, no HWM, no volume fee.
    pub fn relay_swap(
        ctx: Context<RelaySwap>,
        amount_in: u64,
        min_amount_out: u64,
        jupiter_swap_data: Vec<u8>,
    ) -> Result<()> {
        instructions::relay_swap(ctx, amount_in, min_amount_out, jupiter_swap_data)
    }

    /// Bot-only settlement. CPIs Jupiter to swap a non-settlement mint
    /// into the settlement mint, then skims `fee_bps * settlement_received
    /// / 10_000` (a volume fee on the realised notional, win or lose) to
    /// the protocol fee receiver's settlement ATA. HWM advances post-fee
    /// and is used only for the daily-loss breaker / accounting. Emits
    /// `Settled` with the realised settlement/USD price for off-chain
    /// accounting (zeros when the feed is disabled).
    pub fn settle(
        ctx: Context<Settle>,
        amount_in: u64,
        min_amount_out_settlement: u64,
        fee_bps: u16,
        jupiter_swap_data: Vec<u8>,
    ) -> Result<()> {
        instructions::settle(
            ctx,
            amount_in,
            min_amount_out_settlement,
            fee_bps,
            jupiter_swap_data,
        )
    }

    pub fn update_jupiter_program(
        ctx: Context<UpdateJupiterProgram>,
        new_program: Pubkey,
    ) -> Result<()> {
        instructions::update_jupiter_program(ctx, new_program)
    }

    /// User-only. Tighten or loosen the per-vault risk policy: max
    /// settlement-asset position per settle, max settlement-asset daily
    /// loss, and the mint allowlist (≤ 8 entries; the settlement mint
    /// is always implicitly allowed).
    pub fn update_risk_config(
        ctx: Context<UpdateRiskConfig>,
        max_position_per_settle: u64,
        max_daily_loss: u64,
        allowed_mints: Vec<Pubkey>,
    ) -> Result<()> {
        instructions::update_risk_config(ctx, max_position_per_settle, max_daily_loss, allowed_mints)
    }
}
