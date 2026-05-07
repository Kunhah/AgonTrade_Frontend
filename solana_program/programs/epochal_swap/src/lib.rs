//! EpochalQuant Solana swap program.
//!
//! Solana counterpart to `SwapPerformance.sol`. The bot operator deposits a
//! user's tokens into program-owned vault accounts and then issues
//! `swap_via_jupiter` instructions that CPI into Jupiter v6 to perform the
//! actual swap. Realized output stays in the user's vault; a per-user
//! `fee_bps` is skimmed from the realized profit and forwarded to the
//! protocol's fee receiver, matching the inverted-ladder fee model on EVM.
//!
//! See `instructions.rs` for the per-instruction account contexts and
//! handlers, `state.rs` for the on-chain layouts, and `error.rs` for
//! failure modes.

use anchor_lang::prelude::*;

pub mod error;
pub mod instructions;
pub mod state;

use crate::instructions::{
    Deposit, InitializeProtocol, InitializeUserVault, SwapViaJupiter, UpdateJupiterProgram,
    Withdraw,
};

declare_id!("EpochSWaP1111111111111111111111111111111111");

#[program]
pub mod epochal_swap {
    use super::*;

    /// Deploy-time bootstrap. Stores the bot operator's authority, the
    /// protocol fee receiver, and the Jupiter v6 program id.
    pub fn initialize_protocol(
        ctx: Context<InitializeProtocol>,
        fee_receiver: Pubkey,
        jupiter_program: Pubkey,
    ) -> Result<()> {
        instructions::initialize_protocol(ctx, fee_receiver, jupiter_program)
    }

    /// First-time setup for a new user. Creates their `UserVault` PDA so
    /// subsequent deposits/swaps have somewhere to track high-water-mark.
    pub fn initialize_user_vault(ctx: Context<InitializeUserVault>) -> Result<()> {
        instructions::initialize_user_vault(ctx)
    }

    /// Move `amount` of `mint` from the user's ATA into their vault token
    /// account. Authority is the user themselves; the bot doesn't sign.
    pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
        instructions::deposit(ctx, amount)
    }

    /// Withdraw `amount` of `mint` back to the user's ATA. Authority is the
    /// user themselves.
    pub fn withdraw(ctx: Context<Withdraw>, amount: u64) -> Result<()> {
        instructions::withdraw(ctx, amount)
    }

    /// Bot-only Jupiter swap with parametric performance fee. The bot
    /// fetches a Jupiter v6 swap calldata + accounts off-chain, then
    /// invokes this with the encoded data and the Jupiter accounts as
    /// `remaining_accounts`. The program forwards the CPI, verifies the
    /// realized output against `min_amount_out`, then transfers
    /// `fee_bps`/10_000 of the realized output to the protocol receiver.
    pub fn swap_via_jupiter(
        ctx: Context<SwapViaJupiter>,
        amount_in: u64,
        min_amount_out: u64,
        fee_bps: u16,
        jupiter_swap_data: Vec<u8>,
    ) -> Result<()> {
        instructions::swap_via_jupiter(ctx, amount_in, min_amount_out, fee_bps, jupiter_swap_data)
    }

    /// Admin: re-point the Jupiter program id when Jupiter ships a
    /// versioned program upgrade and the new id has been audited by us.
    pub fn update_jupiter_program(
        ctx: Context<UpdateJupiterProgram>,
        new_program: Pubkey,
    ) -> Result<()> {
        instructions::update_jupiter_program(ctx, new_program)
    }
}
