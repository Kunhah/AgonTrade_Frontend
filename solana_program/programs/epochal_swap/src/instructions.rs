//! Instruction handlers for the EpochalQuant swap program.
//!
//! The program is asset-agnostic: a deployer registers a
//! `settlement_mint` (and optionally a Pyth USD feed for that mint) at
//! init time, and the program then treats that mint as the canonical
//! settlement and accounting unit.
//!
//! * `swap_via_jupiter` routes funds through Jupiter v6 between any two
//!   mints the user holds. It does **not** charge a fee —
//!   `min_amount_out` is the only constraint. Fees realise only on
//!   settlement so intermediate hops aren't skimmed.
//! * `settle` is the realisation path: it routes a non-settlement mint
//!   into the settlement mint, then skims the per-user `fee_bps` as a
//!   volume fee on the realised settlement-asset notional (win or lose).
//!   HWM advances post-fee and is used only for the daily-loss breaker.
//! * Both instructions emit Anchor events that an off-chain indexer can
//!   consume to build the public treasury dashboard.
//!
//! All token movements use `anchor_spl::token` against SPL token accounts
//! whose authority is the `vault-authority` PDA, so only this program
//! can move user funds.

use anchor_lang::prelude::*;
use anchor_lang::solana_program::{
    instruction::{AccountMeta, Instruction},
    program::invoke_signed,
};
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};
use pyth_solana_receiver_sdk::price_update::{get_feed_id_from_hex, PriceUpdateV2};

use crate::error::EpochalSwapError;
use crate::state::{presets, seeds, ProtocolConfig, RiskConfig, UserVault, RISK_ALLOWLIST_MAX};

/// Hard cap on the per-settle volume fee, expressed in basis points. A volume
/// fee is charged on notional (win or lose), so the cap is deliberately tiny
/// — 100 bps (1%). Mirrors the EVM contract's `MAX_FEE_BPS = 100`.
pub const MAX_FEE_BPS: u16 = 100;

/// Length of the risk-config rolling-window in seconds (24 h). The window
/// resets implicitly on the first settle that lands after this elapses
/// from `daily_window_start`.
pub const DAILY_WINDOW_SECS: i64 = 86_400;

/* ------------------------------------------------------------------ */
/*                              events                                 */
/* ------------------------------------------------------------------ */

/// Emitted by `swap_via_jupiter` for every successful route. Indexers
/// use this to drive the treasury dashboard's "trades by user / by mint"
/// view. No settlement-asset value is recorded here — we only know that
/// at settlement.
#[event]
pub struct SwapExecuted {
    pub vault: Pubkey,
    pub user_owner: Pubkey,
    pub mint_in: Pubkey,
    pub mint_out: Pubkey,
    pub amount_in: u64,
    pub amount_out: u64,
}

/// Emitted by `relay_swap` for every successful no-fee, no-vault swap
/// the program routes for a user. Parallel to EVM `SwapNoFee` —
/// stateless wrapper that lets the bot tally free-tier activity in
/// the treasury indexer without taking custody of funds.
#[event]
pub struct RelaySwapExecuted {
    pub user: Pubkey,
    pub mint_in: Pubkey,
    pub mint_out: Pubkey,
    pub amount_in: u64,
    pub amount_out: u64,
}

/// Emitted by `settle` when realised settlement-asset value is computed
/// and the volume fee has been skimmed. `settlement_profit` is the
/// post-HWM gain (positive only, informational), `settlement_fee` is the
/// volume fee actually transferred to the protocol fee receiver (a bps
/// slice of `settlement_balance_after_swap - settlement_balance_before`),
/// and `new_high_water_mark` is the settlement-asset value remaining in
/// the user's vault after the fee skim.
#[event]
pub struct Settled {
    pub vault: Pubkey,
    pub user_owner: Pubkey,
    pub mint_in: Pubkey,
    pub settlement_balance_before: u64,
    pub settlement_balance_after_swap: u64,
    pub settlement_profit: u64,
    pub settlement_fee: u64,
    pub fee_bps: u16,
    pub previous_high_water_mark: u64,
    pub new_high_water_mark: u64,
    /// Pyth settlement/USD price at settlement, expressed as
    /// `price * 10^expo`. Zero when the deployment disabled the oracle.
    pub settlement_usd_price: i64,
    pub settlement_usd_expo: i32,
}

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
    settlement_mint: Pubkey,
    settlement_decimals: u8,
    settlement_pyth_feed_id: [u8; 32],
    settlement_pyth_max_staleness_secs: u32,
) -> Result<()> {
    let cfg = &mut ctx.accounts.config;
    cfg.bump = ctx.bumps.config;
    cfg.authority = ctx.accounts.deployer.key();
    cfg.fee_receiver = fee_receiver;
    cfg.jupiter_program = jupiter_program;
    cfg.settlement_mint = settlement_mint;
    cfg.settlement_decimals = settlement_decimals;
    cfg.settlement_pyth_feed_id = settlement_pyth_feed_id;
    cfg.settlement_pyth_max_staleness_secs = if settlement_pyth_max_staleness_secs == 0 {
        presets::DEFAULT_PYTH_MAX_STALENESS_SECS
    } else {
        settlement_pyth_max_staleness_secs
    };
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
    /// Per-vault risk config. Created with permissive defaults (no caps,
    /// no allowlist) so the user isn't gated on configuring it before
    /// they can trade. They can tighten later via `update_risk_config`.
    #[account(
        init,
        payer = user,
        space = 8 + RiskConfig::INIT_SPACE,
        seeds = [seeds::RISK_CONFIG, vault.key().as_ref()],
        bump,
    )]
    pub risk_config: Account<'info, RiskConfig>,
    pub system_program: Program<'info, System>,
}

pub fn initialize_user_vault(ctx: Context<InitializeUserVault>) -> Result<()> {
    let vault = &mut ctx.accounts.vault;
    vault.bump = ctx.bumps.vault;
    vault.owner = ctx.accounts.user.key();
    vault.high_water_mark = 0;
    vault.lifetime_settlement_volume = 0;
    vault.lifetime_settlement_fees = 0;

    let rc = &mut ctx.accounts.risk_config;
    rc.bump = ctx.bumps.risk_config;
    rc.vault = vault.key();
    rc.max_position_per_settle = 0;
    rc.max_daily_loss = 0;
    rc.daily_loss_consumed = 0;
    rc.daily_window_start = Clock::get()?.unix_timestamp;
    rc.allowed_mints_count = 0;
    rc.allowed_mints = [Pubkey::default(); RISK_ALLOWLIST_MAX];
    Ok(())
}

/* ------------------------------------------------------------------ */
/*                          update_risk_config                         */
/* ------------------------------------------------------------------ */

/// User-signed risk-config mutation. The bot operator (program authority)
/// has no role here — this is the user's lever.
#[derive(Accounts)]
pub struct UpdateRiskConfig<'info> {
    pub user: Signer<'info>,
    #[account(
        seeds = [seeds::USER_VAULT, user.key().as_ref()],
        bump = vault.bump,
        constraint = vault.owner == user.key() @ EpochalSwapError::UserMismatch,
    )]
    pub vault: Account<'info, UserVault>,
    #[account(
        mut,
        seeds = [seeds::RISK_CONFIG, vault.key().as_ref()],
        bump = risk_config.bump,
        constraint = risk_config.vault == vault.key() @ EpochalSwapError::RiskConfigMismatch,
    )]
    pub risk_config: Account<'info, RiskConfig>,
}

pub fn update_risk_config(
    ctx: Context<UpdateRiskConfig>,
    max_position_per_settle: u64,
    max_daily_loss: u64,
    allowed_mints: Vec<Pubkey>,
) -> Result<()> {
    require!(
        allowed_mints.len() <= RISK_ALLOWLIST_MAX,
        EpochalSwapError::AllowlistTooLarge
    );
    let rc = &mut ctx.accounts.risk_config;
    rc.max_position_per_settle = max_position_per_settle;
    rc.max_daily_loss = max_daily_loss;
    rc.daily_loss_consumed = 0;
    rc.daily_window_start = Clock::get()?.unix_timestamp;
    rc.allowed_mints_count = allowed_mints.len() as u8;
    rc.allowed_mints = [Pubkey::default(); RISK_ALLOWLIST_MAX];
    for (i, m) in allowed_mints.iter().enumerate() {
        rc.allowed_mints[i] = *m;
    }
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
    #[account(
        mut,
        token::mint = mint,
        token::authority = user,
    )]
    pub user_token_account: Account<'info, TokenAccount>,
    #[account(
        mut,
        token::mint = mint,
        token::authority = vault_authority,
    )]
    pub vault_token_account: Account<'info, TokenAccount>,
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
/// verifying realized output against `min_amount_out`. No fee is taken
/// here — volume fees realise only on `settle`.
#[derive(Accounts)]
pub struct SwapViaJupiter<'info> {
    #[account(
        seeds = [seeds::PROTOCOL_CONFIG],
        bump = config.bump,
        constraint = config.authority == authority.key() @ EpochalSwapError::Unauthorized,
    )]
    pub config: Account<'info, ProtocolConfig>,
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [seeds::USER_VAULT, user_owner.key().as_ref()],
        bump = vault.bump,
    )]
    pub vault: Account<'info, UserVault>,

    /// User's risk-config PDA. Read-only on this path; we only consult
    /// the mint allowlist.
    #[account(
        seeds = [seeds::RISK_CONFIG, vault.key().as_ref()],
        bump = risk_config.bump,
        constraint = risk_config.vault == vault.key() @ EpochalSwapError::RiskConfigMismatch,
    )]
    pub risk_config: Account<'info, RiskConfig>,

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

pub fn swap_via_jupiter(
    ctx: Context<SwapViaJupiter>,
    amount_in: u64,
    min_amount_out: u64,
    jupiter_swap_data: Vec<u8>,
) -> Result<()> {
    require!(
        ctx.accounts.jupiter_program.key() == ctx.accounts.config.jupiter_program,
        EpochalSwapError::JupiterProgramMismatch
    );
    require!(
        ctx.accounts.vault_token_in.amount >= amount_in,
        EpochalSwapError::InsufficientVaultBalance
    );
    let settlement_mint = ctx.accounts.config.settlement_mint;
    require!(
        ctx.accounts
            .risk_config
            .permits_mint(&ctx.accounts.mint_in.key(), &settlement_mint),
        EpochalSwapError::MintNotAllowed
    );
    require!(
        ctx.accounts
            .risk_config
            .permits_mint(&ctx.accounts.mint_out.key(), &settlement_mint),
        EpochalSwapError::MintNotAllowed
    );

    let balance_before = ctx.accounts.vault_token_out.amount;

    cpi_jupiter_swap(
        ctx.accounts.jupiter_program.key(),
        jupiter_swap_data,
        ctx.remaining_accounts,
        ctx.accounts.vault.key(),
        ctx.bumps.vault_authority,
    )?;

    ctx.accounts.vault_token_out.reload()?;
    let balance_after = ctx.accounts.vault_token_out.amount;

    let amount_out = balance_after
        .checked_sub(balance_before)
        .ok_or(error!(EpochalSwapError::OutputBelowMinimum))?;
    require!(amount_out >= min_amount_out, EpochalSwapError::OutputBelowMinimum);

    emit!(SwapExecuted {
        vault: ctx.accounts.vault.key(),
        user_owner: ctx.accounts.user_owner.key(),
        mint_in: ctx.accounts.mint_in.key(),
        mint_out: ctx.accounts.mint_out.key(),
        amount_in,
        amount_out,
    });

    Ok(())
}

/* ------------------------------------------------------------------ */
/*                              relay_swap                             */
/* ------------------------------------------------------------------ */

/// Stateless, no-vault, no-fee Jupiter relay. Parallel to EVM
/// `SwapNoFee`: the user signs the outer transaction themselves and
/// owns both the input and output token accounts. The program's job
/// is to CPI Jupiter and emit a `RelaySwapExecuted` event so the
/// treasury indexer can attribute free-tier volume.
///
/// Note that no vault PDA, no risk config, and no protocol fee are
/// involved. A user who only wants one-off swaps (and not bot-managed
/// position management) can use this path without `initialize_user_vault`.
#[derive(Accounts)]
pub struct RelaySwap<'info> {
    #[account(
        seeds = [seeds::PROTOCOL_CONFIG],
        bump = config.bump,
    )]
    pub config: Account<'info, ProtocolConfig>,

    /// User is the principal — signs the outer tx, owns both token
    /// accounts, and is the only signer Jupiter sees. Marked `mut`
    /// only to keep the option open for future rent-payer features;
    /// it's read-only in this handler.
    #[account(mut)]
    pub user: Signer<'info>,

    pub mint_in: Account<'info, Mint>,
    pub mint_out: Account<'info, Mint>,

    #[account(
        mut,
        token::mint = mint_in,
        token::authority = user,
    )]
    pub user_token_in: Account<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = mint_out,
        token::authority = user,
    )]
    pub user_token_out: Account<'info, TokenAccount>,

    /// CHECK: must equal `config.jupiter_program`. Validated in handler.
    pub jupiter_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
}

pub fn relay_swap(
    ctx: Context<RelaySwap>,
    amount_in: u64,
    min_amount_out: u64,
    jupiter_swap_data: Vec<u8>,
) -> Result<()> {
    require!(
        ctx.accounts.jupiter_program.key() == ctx.accounts.config.jupiter_program,
        EpochalSwapError::JupiterProgramMismatch
    );
    require!(
        ctx.accounts.user_token_in.amount >= amount_in,
        EpochalSwapError::InsufficientVaultBalance
    );

    let balance_before = ctx.accounts.user_token_out.amount;

    // Plain `invoke` (not `invoke_signed`): the user is already a
    // signer on the outer transaction and signer attributes propagate
    // through CPI. No PDA seeds needed because the user owns the
    // token accounts directly.
    let mut metas: Vec<AccountMeta> = Vec::with_capacity(ctx.remaining_accounts.len());
    for acct in ctx.remaining_accounts.iter() {
        metas.push(AccountMeta {
            pubkey: *acct.key,
            is_signer: acct.is_signer,
            is_writable: acct.is_writable,
        });
    }
    let ix = anchor_lang::solana_program::instruction::Instruction {
        program_id: ctx.accounts.jupiter_program.key(),
        accounts: metas,
        data: jupiter_swap_data,
    };
    anchor_lang::solana_program::program::invoke(&ix, ctx.remaining_accounts)?;

    ctx.accounts.user_token_out.reload()?;
    let balance_after = ctx.accounts.user_token_out.amount;
    let amount_out = balance_after
        .checked_sub(balance_before)
        .ok_or(error!(EpochalSwapError::OutputBelowMinimum))?;
    require!(amount_out >= min_amount_out, EpochalSwapError::OutputBelowMinimum);

    emit!(RelaySwapExecuted {
        user: ctx.accounts.user.key(),
        mint_in: ctx.accounts.mint_in.key(),
        mint_out: ctx.accounts.mint_out.key(),
        amount_in,
        amount_out,
    });

    Ok(())
}

/* ------------------------------------------------------------------ */
/*                                 settle                              */
/* ------------------------------------------------------------------ */

/// Realise a position into the settlement asset and apply the per-user
/// volume fee on the realised notional.
///
/// The Jupiter route is built off-chain to swap `mint_in` → settlement
/// mint; we forward it the same way `swap_via_jupiter` does. After the
/// CPI we measure the settlement-asset delta in the user's settlement
/// vault account (`settlement_received`), skim `fee_bps * settlement_received
/// / 10_000` to the protocol fee receiver's settlement ATA, and bump HWM to
/// the post-fee balance. The fee is charged on volume regardless of profit;
/// HWM and the profit figure are kept for the daily-loss breaker and
/// off-chain accounting only.
#[derive(Accounts)]
pub struct Settle<'info> {
    #[account(
        seeds = [seeds::PROTOCOL_CONFIG],
        bump = config.bump,
        constraint = config.authority == authority.key() @ EpochalSwapError::Unauthorized,
    )]
    pub config: Account<'info, ProtocolConfig>,
    pub authority: Signer<'info>,

    #[account(
        mut,
        seeds = [seeds::USER_VAULT, user_owner.key().as_ref()],
        bump = vault.bump,
    )]
    pub vault: Account<'info, UserVault>,

    /// User's risk-config PDA. Mutated to advance daily-loss accounting.
    #[account(
        mut,
        seeds = [seeds::RISK_CONFIG, vault.key().as_ref()],
        bump = risk_config.bump,
        constraint = risk_config.vault == vault.key() @ EpochalSwapError::RiskConfigMismatch,
    )]
    pub risk_config: Account<'info, RiskConfig>,

    /// CHECK: only used to derive the vault PDA, no data accessed.
    pub user_owner: UncheckedAccount<'info>,

    pub mint_in: Account<'info, Mint>,

    /// Settlement mint as configured at protocol init. Must equal
    /// `config.settlement_mint`.
    #[account(
        constraint = settlement_mint.key() == config.settlement_mint @ EpochalSwapError::SettlementMintMismatch,
    )]
    pub settlement_mint: Account<'info, Mint>,

    #[account(
        mut,
        token::mint = mint_in,
        token::authority = vault_authority,
    )]
    pub vault_token_in: Account<'info, TokenAccount>,

    #[account(
        mut,
        token::mint = settlement_mint,
        token::authority = vault_authority,
    )]
    pub vault_settlement_account: Account<'info, TokenAccount>,

    /// Protocol fee receiver's settlement-asset token account. Skim
    /// lands here.
    #[account(
        mut,
        token::mint = settlement_mint,
    )]
    pub fee_receiver_settlement_account: Account<'info, TokenAccount>,

    /// CHECK: PDA used as transfer authority for the user's token accounts.
    #[account(
        seeds = [seeds::VAULT_AUTHORITY, vault.key().as_ref()],
        bump,
    )]
    pub vault_authority: UncheckedAccount<'info>,

    /// Pyth `PriceUpdateV2` account holding a fresh settlement/USD
    /// update. Required only when the deployment configured a non-zero
    /// `settlement_pyth_feed_id`. When the feed is disabled, the bot
    /// can still pass any account here — it won't be read.
    pub settlement_price_update: Account<'info, PriceUpdateV2>,

    /// CHECK: must equal `config.jupiter_program`. Validated in the handler.
    pub jupiter_program: UncheckedAccount<'info>,

    pub token_program: Program<'info, Token>,
}

pub fn settle(
    ctx: Context<Settle>,
    amount_in: u64,
    min_amount_out_settlement: u64,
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
    let settlement_mint_pk = ctx.accounts.config.settlement_mint;
    require!(
        ctx.accounts
            .risk_config
            .permits_mint(&ctx.accounts.mint_in.key(), &settlement_mint_pk),
        EpochalSwapError::MintNotAllowed
    );

    // Pyth read — only when the deployment configured a feed. USD-pegged
    // stablecoin deployments (USDC / USDT) can leave the feed id zero
    // and skip the oracle entirely.
    let clock = Clock::get()?;
    let (price_value, price_expo): (i64, i32) = {
        let feed_id_bytes = ctx.accounts.config.settlement_pyth_feed_id;
        if presets::pyth_feed_disabled(&feed_id_bytes) {
            (0, 0)
        } else {
            let feed_id = get_feed_id_from_hex(&hex_lower(&feed_id_bytes))
                .map_err(|_| error!(EpochalSwapError::PythFeedMismatch))?;
            let staleness = ctx.accounts.config.settlement_pyth_max_staleness_secs as u64;
            let price = ctx
                .accounts
                .settlement_price_update
                .get_price_no_older_than(&clock, staleness, &feed_id)
                .map_err(|_| error!(EpochalSwapError::PythPriceStale))?;
            require!(price.price > 0, EpochalSwapError::PythPriceUnavailable);
            (price.price, price.exponent)
        }
    };

    let settlement_before = ctx.accounts.vault_settlement_account.amount;

    cpi_jupiter_swap(
        ctx.accounts.jupiter_program.key(),
        jupiter_swap_data,
        ctx.remaining_accounts,
        ctx.accounts.vault.key(),
        ctx.bumps.vault_authority,
    )?;

    ctx.accounts.vault_settlement_account.reload()?;
    let settlement_after_swap = ctx.accounts.vault_settlement_account.amount;

    let settlement_received = settlement_after_swap
        .checked_sub(settlement_before)
        .ok_or(error!(EpochalSwapError::OutputBelowMinimum))?;
    require!(
        settlement_received >= min_amount_out_settlement,
        EpochalSwapError::OutputBelowMinimum
    );

    let max_pos = ctx.accounts.risk_config.max_position_per_settle;
    require!(
        max_pos == 0 || settlement_received <= max_pos,
        EpochalSwapError::PositionExceedsLimit
    );

    let prior_hwm = ctx.accounts.vault.high_water_mark;
    let profit = settlement_after_swap.saturating_sub(prior_hwm);

    let daily_cap = ctx.accounts.risk_config.max_daily_loss;
    if daily_cap > 0 {
        let now = clock.unix_timestamp;
        let rc = &mut ctx.accounts.risk_config;
        if now.saturating_sub(rc.daily_window_start) >= DAILY_WINDOW_SECS {
            rc.daily_window_start = now;
            rc.daily_loss_consumed = 0;
        }
        let loss = prior_hwm.saturating_sub(settlement_after_swap);
        if loss > 0 {
            let new_consumed = rc.daily_loss_consumed.saturating_add(loss);
            require!(
                new_consumed <= daily_cap,
                EpochalSwapError::DailyLossLimitExceeded
            );
            rc.daily_loss_consumed = new_consumed;
        }
    }

    // Volume fee: skimmed from the settlement-asset notional realised this
    // settle (`settlement_received`), not from profit. It applies whether the
    // position won or lost — which is why the rate is kept tiny (see
    // `MAX_FEE_BPS` and the off-chain `billing_tiers` volume ladder). The
    // high-water-mark below is retained for the daily-loss breaker and
    // lifetime accounting; it no longer gates the fee.
    let fee: u64 = (settlement_received as u128)
        .checked_mul(fee_bps as u128)
        .ok_or(error!(EpochalSwapError::MathOverflow))?
        .checked_div(10_000u128)
        .unwrap_or(0) as u64;

    if fee > 0 {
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
                from: ctx.accounts.vault_settlement_account.to_account_info(),
                to: ctx.accounts.fee_receiver_settlement_account.to_account_info(),
                authority: ctx.accounts.vault_authority.to_account_info(),
            },
            signer_seeds,
        );
        token::transfer(cpi_ctx, fee)?;
    }

    let new_hwm = settlement_after_swap.saturating_sub(fee).max(prior_hwm);

    let vault = &mut ctx.accounts.vault;
    vault.high_water_mark = new_hwm;
    vault.lifetime_settlement_volume = vault
        .lifetime_settlement_volume
        .saturating_add(settlement_received);
    vault.lifetime_settlement_fees = vault.lifetime_settlement_fees.saturating_add(fee);

    emit!(Settled {
        vault: vault.key(),
        user_owner: ctx.accounts.user_owner.key(),
        mint_in: ctx.accounts.mint_in.key(),
        settlement_balance_before: settlement_before,
        settlement_balance_after_swap: settlement_after_swap,
        settlement_profit: profit,
        settlement_fee: fee,
        fee_bps,
        previous_high_water_mark: prior_hwm,
        new_high_water_mark: new_hwm,
        settlement_usd_price: price_value,
        settlement_usd_expo: price_expo,
    });

    Ok(())
}

/* ------------------------------------------------------------------ */
/*                           shared CPI helper                          */
/* ------------------------------------------------------------------ */

fn cpi_jupiter_swap(
    jupiter_program: Pubkey,
    jupiter_swap_data: Vec<u8>,
    remaining_accounts: &[AccountInfo],
    vault_key: Pubkey,
    vault_authority_bump: u8,
) -> Result<()> {
    let mut metas: Vec<AccountMeta> = Vec::with_capacity(remaining_accounts.len());
    for acct in remaining_accounts.iter() {
        metas.push(AccountMeta {
            pubkey: *acct.key,
            is_signer: acct.is_signer,
            is_writable: acct.is_writable,
        });
    }

    let ix = Instruction {
        program_id: jupiter_program,
        accounts: metas,
        data: jupiter_swap_data,
    };

    let signer_seeds: &[&[&[u8]]] = &[&[
        seeds::VAULT_AUTHORITY,
        vault_key.as_ref(),
        &[vault_authority_bump],
    ]];

    invoke_signed(&ix, remaining_accounts, signer_seeds)?;
    Ok(())
}

fn hex_lower(bytes: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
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
