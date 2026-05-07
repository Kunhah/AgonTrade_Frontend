//! Instruction handlers for the EpochalQuant swap program.
//!
//! The program mirrors `SwapPerformance.sol` on EVM: the bot-operator
//! deposits user funds into program-owned token accounts, then issues
//! `swap_via_jupiter` calls that CPI into Jupiter and skim a configurable
//! performance fee from any realized profit before crediting the user's
//! vault. `withdraw` releases tokens back to the user.
//!
//! All token movements use `anchor_spl::token` against SPL token accounts
//! whose authority is the `vault-authority` PDA, so only this program can
//! move user funds.

use anchor_lang::prelude::*;
use anchor_lang::solana_program::{
    instruction::{AccountMeta, Instruction},
    program::invoke_signed,
};
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};

use crate::error::EpochalSwapError;
use crate::state::{seeds, ProtocolConfig, UserVault};

/// Hard cap on per-swap fee, expressed in basis points. Mirrors the EVM
/// contract's `MAX_FEE_BPS = 2000` (20%).
pub const MAX_FEE_BPS: u16 = 2000;

/* ------------------------------------------------------------------ */
/*                          initialize_protocol                        */
/* ------------------------------------------------------------------ */

#[derive(Accounts)]
pub struct InitializeProtocol<'info> {
    #[account(mut)]
    pub deployer: Signer<'info>,
    #[account(
        init,
        payer = deployer,
        space = 8 + ProtocolConfig::INIT_SPACE,
        seeds = [seeds::PROTOCOL_CONFIG],
        bump,
    )]
    pub config: Account<'info, ProtocolConfig>,
    pub system_program: Program<'info, System>,
}

pub fn initialize_protocol(
    ctx: Context<InitializeProtocol>,
    fee_receiver: Pubkey,
    jupiter_program: Pubkey,
) -> Result<()> {
    let cfg = &mut ctx.accounts.config;
    cfg.bump = ctx.bumps.config;
    cfg.authority = ctx.accounts.deployer.key();
    cfg.fee_receiver = fee_receiver;
    cfg.jupiter_program = jupiter_program;
    Ok(())
}

/* ------------------------------------------------------------------ */
/*                          initialize_user_vault                      */
/* ------------------------------------------------------------------ */

#[derive(Accounts)]
pub struct InitializeUserVault<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(
        init,
        payer = user,
        space = 8 + UserVault::INIT_SPACE,
        seeds = [seeds::USER_VAULT, user.key().as_ref()],
        bump,
    )]
    pub vault: Account<'info, UserVault>,
    pub system_program: Program<'info, System>,
}

pub fn initialize_user_vault(ctx: Context<InitializeUserVault>) -> Result<()> {
    let vault = &mut ctx.accounts.vault;
    vault.bump = ctx.bumps.vault;
    vault.owner = ctx.accounts.user.key();
    vault.high_water_mark = 0;
    Ok(())
}

/* ------------------------------------------------------------------ */
/*                                deposit                              */
/* ------------------------------------------------------------------ */

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub user: Signer<'info>,
    #[account(
        mut,
        seeds = [seeds::USER_VAULT, user.key().as_ref()],
        bump = vault.bump,
        constraint = vault.owner == user.key() @ EpochalSwapError::UserMismatch,
    )]
    pub vault: Account<'info, UserVault>,
    pub mint: Account<'info, Mint>,
    /// User's source token account. Must be owned by `user` for the SPL
    /// transfer to authorize.
    #[account(
        mut,
        token::mint = mint,
        token::authority = user,
    )]
    pub user_token_account: Account<'info, TokenAccount>,
    /// Program-owned destination token account. Created on first deposit by
    /// the client (via the Associated Token Account program with
    /// `vault_authority` as owner).
    #[account(
        mut,
        token::mint = mint,
        token::authority = vault_authority,
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
    /// PDA that owns every per-user token account for this user. Derived
    /// off the vault PDA so a single signer can move every mint.
    /// CHECK: PDA used only as authority; no data accessed.
    #[account(
        seeds = [seeds::VAULT_AUTHORITY, vault.key().as_ref()],
        bump,
    )]
    pub vault_authority: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
}

pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<()> {
    let cpi_ctx = CpiContext::new(
        ctx.accounts.token_program.to_account_info(),
        Transfer {
            from: ctx.accounts.user_token_account.to_account_info(),
            to: ctx.accounts.vault_token_account.to_account_info(),
            authority: ctx.accounts.user.to_account_info(),
        },
    );
    token::transfer(cpi_ctx, amount)?;
    Ok(())
}

/* ------------------------------------------------------------------ */
/*                                withdraw                             */
/* ------------------------------------------------------------------ */

#[derive(Accounts)]
pub struct Withdraw<'info> {
    pub user: Signer<'info>,
    #[account(
        mut,
        seeds = [seeds::USER_VAULT, user.key().as_ref()],
        bump = vault.bump,
        constraint = vault.owner == user.key() @ EpochalSwapError::UserMismatch,
    )]
    pub vault: Account<'info, UserVault>,
    pub mint: Account<'info, Mint>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = vault_authority,
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = user,
    )]
    pub user_token_account: Account<'info, TokenAccount>,
    /// CHECK: PDA used only as transfer authority.
    #[account(
        seeds = [seeds::VAULT_AUTHORITY, vault.key().as_ref()],
        bump,
    )]
    pub vault_authority: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
}

pub fn withdraw(ctx: Context<Withdraw>, amount: u64) -> Result<()> {
    if ctx.accounts.vault_token_account.amount < amount {
        return err!(EpochalSwapError::InsufficientVaultBalance);
    }
    let vault_key = ctx.accounts.vault.key();
    let bump = ctx.bumps.vault_authority;
    let signer_seeds: &[&[&[u8]]] = &[&[
        seeds::VAULT_AUTHORITY,
        vault_key.as_ref(),
        &[bump],
    ]];
    let cpi_ctx = CpiContext::new_with_signer(
        ctx.accounts.token_program.to_account_info(),
        Transfer {
            from: ctx.accounts.vault_token_account.to_account_info(),
            to: ctx.accounts.user_token_account.to_account_info(),
            authority: ctx.accounts.vault_authority.to_account_info(),
        },
        signer_seeds,
    );
    token::transfer(cpi_ctx, amount)?;
    Ok(())
}

/* ------------------------------------------------------------------ */
/*                          swap_via_jupiter                           */
/* ------------------------------------------------------------------ */

/// Perform a Jupiter v6 swap from `vault_token_in` to `vault_token_out`,
/// then skim `fee_bps` of the realized output to the protocol fee account.
///
/// Jupiter's swap instruction takes a variable account list; we accept the
/// account metas in `remaining_accounts` and forward them verbatim. The
/// `jupiter_swap_data` argument is the pre-encoded instruction data the
/// caller fetched from Jupiter's `/swap` endpoint.
#[derive(Accounts)]
pub struct SwapViaJupiter<'info> {
    #[account(
        seeds = [seeds::PROTOCOL_CONFIG],
        bump = config.bump,
        constraint = config.authority == authority.key() @ EpochalSwapError::Unauthorized,
    )]
    pub config: Account<'info, ProtocolConfig>,
    pub authority: Signer<'info>,

    /// Vault PDA of the user whose funds are being swapped. The bot reads
    /// `owner` off-chain to confirm it matches the API request.
    #[account(
        mut,
        seeds = [seeds::USER_VAULT, user_owner.key().as_ref()],
        bump = vault.bump,
    )]
    pub vault: Account<'info, UserVault>,

    /// CHECK: only used to derive the vault PDA, no data accessed.
    pub user_owner: UncheckedAccount<'info>,

    pub mint_in: Account<'info, Mint>,
    pub mint_out: Account<'info, Mint>,

    #[account(
        mut,
        token::mint = mint_in,
        token::authority = vault_authority,
    )]
    pub vault_token_in: Account<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = mint_out,
        token::authority = vault_authority,
    )]
    pub vault_token_out: Account<'info, TokenAccount>,

    /// Protocol fee receiver's token account for `mint_out`. Tokens skimmed
    /// from realized profit land here and never enter the user's vault.
    #[account(
        mut,
        token::mint = mint_out,
    )]
    pub fee_receiver_token_account: Account<'info, TokenAccount>,

    /// CHECK: PDA used as transfer authority for the user's token accounts.
    #[account(
        seeds = [seeds::VAULT_AUTHORITY, vault.key().as_ref()],
        bump,
    )]
    pub vault_authority: UncheckedAccount<'info>,

    /// CHECK: must equal `config.jupiter_program`. Validated in the handler.
    pub jupiter_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
}

/// Off-chain caller passes:
///   * `amount_in` — what we asked Jupiter to sell
///   * `min_amount_out` — slippage floor we'll accept on the buy side
///   * `fee_bps` — per-user performance fee from the inverted ladder
///   * `jupiter_swap_data` — opaque Jupiter route calldata
pub fn swap_via_jupiter(
    ctx: Context<SwapViaJupiter>,
    amount_in: u64,
    min_amount_out: u64,
    fee_bps: u16,
    jupiter_swap_data: Vec<u8>,
) -> Result<()> {
    require!(fee_bps <= MAX_FEE_BPS, EpochalSwapError::FeeBpsAboveCap);
    require!(
        ctx.accounts.jupiter_program.key() == ctx.accounts.config.jupiter_program,
        EpochalSwapError::JupiterProgramMismatch
    );
    require!(
        ctx.accounts.vault_token_in.amount >= amount_in,
        EpochalSwapError::InsufficientVaultBalance
    );

    let balance_before = ctx.accounts.vault_token_out.amount;

    // Build the AccountMeta list for the Jupiter CPI. Anchor accounts are
    // statically positioned for our own instruction; remaining accounts are
    // whatever Jupiter's route requires (v6 typically wants the source/dest
    // token accounts, route plan accounts, swap mode, etc.).
    let mut metas: Vec<AccountMeta> = Vec::with_capacity(ctx.remaining_accounts.len());
    for acct in ctx.remaining_accounts.iter() {
        metas.push(AccountMeta {
            pubkey: *acct.key,
            is_signer: acct.is_signer,
            is_writable: acct.is_writable,
        });
    }

    let ix = Instruction {
        program_id: ctx.accounts.jupiter_program.key(),
        accounts: metas,
        data: jupiter_swap_data,
    };

    let vault_key = ctx.accounts.vault.key();
    let bump = ctx.bumps.vault_authority;
    let signer_seeds: &[&[&[u8]]] = &[&[
        seeds::VAULT_AUTHORITY,
        vault_key.as_ref(),
        &[bump],
    ]];

    invoke_signed(
        &ix,
        ctx.remaining_accounts,
        signer_seeds,
    )?;

    // Re-read the post-CPI balance. `Account<'_, TokenAccount>` wrappers
    // are static views of pre-call data, so we have to reload to see the
    // delta the CPI produced.
    ctx.accounts.vault_token_out.reload()?;
    let balance_after = ctx.accounts.vault_token_out.amount;

    let amount_out = balance_after
        .checked_sub(balance_before)
        .ok_or(error!(EpochalSwapError::OutputBelowMinimum))?;

    require!(amount_out >= min_amount_out, EpochalSwapError::OutputBelowMinimum);

    // Performance-fee math mirrors the EVM contract: the fee comes out of
    // the *realized output*, not the user's wallet. Profit is the entire
    // amount_out for now (the EVM contract computes profit against
    // tokenAmountFromValue, but Solana doesn't have a native price oracle
    // wired in yet — the bot's off-chain settle path can compute the
    // dollar-denominated profit and pass it back through `fee_bps` if we
    // want stricter accounting later).
    let fee_amount = (amount_out as u128)
        .saturating_mul(fee_bps as u128)
        / 10_000u128;
    let fee_amount = fee_amount as u64;

    if fee_amount > 0 {
        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            Transfer {
                from: ctx.accounts.vault_token_out.to_account_info(),
                to: ctx.accounts.fee_receiver_token_account.to_account_info(),
                authority: ctx.accounts.vault_authority.to_account_info(),
            },
            signer_seeds,
        );
        token::transfer(cpi_ctx, fee_amount)?;
    }

    Ok(())
}

/* ------------------------------------------------------------------ */
/*                       update_jupiter_program (admin)                */
/* ------------------------------------------------------------------ */

#[derive(Accounts)]
pub struct UpdateJupiterProgram<'info> {
    pub authority: Signer<'info>,
    #[account(
        mut,
        seeds = [seeds::PROTOCOL_CONFIG],
        bump = config.bump,
        constraint = config.authority == authority.key() @ EpochalSwapError::Unauthorized,
    )]
    pub config: Account<'info, ProtocolConfig>,
}

pub fn update_jupiter_program(ctx: Context<UpdateJupiterProgram>, new_program: Pubkey) -> Result<()> {
    ctx.accounts.config.jupiter_program = new_program;
    Ok(())
}
