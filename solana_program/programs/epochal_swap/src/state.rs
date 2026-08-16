use anchor_lang::prelude::*;

/// Known stablecoin presets. The program itself is asset-agnostic — it
/// settles into whatever mint the deployer registers as
/// `ProtocolConfig.settlement_mint`. These presets are convenience
/// constants so a deployer can spin up an "AUDD-settled" or future
/// "USDC-settled" instance without re-typing addresses.
pub mod presets {
    use anchor_lang::prelude::Pubkey;

    /// AUDD on Solana mainnet — issued by AUDC Pty Ltd (AFSL 700123),
    /// a 1:1 AUD-backed stablecoin. Verified at integration time via
    /// `getTokenSupply`: 6 decimals, low-thousands supply.
    pub mod audd {
        use anchor_lang::prelude::Pubkey;

        pub const MAINNET_MINT: Pubkey =
            anchor_lang::solana_program::pubkey!("AUDDttiEpCydTm7joUMbYddm72jAWXZnCpPZtDoxqBSw");
        pub const DECIMALS: u8 = 6;

        /// Pyth `FX.AUD/USD` feed id (32 raw bytes, hex
        /// `67a6f93030420c1c…2854a80`). AUDD is fiat-pegged so this is
        /// the right rate for both USD-denominated reporting and depeg
        /// detection.
        pub const PYTH_FEED_ID: [u8; 32] = [
            0x67, 0xa6, 0xf9, 0x30, 0x30, 0x42, 0x0c, 0x1c, 0x9e, 0x3f, 0xe3, 0x7c, 0x1a, 0xb6,
            0xb7, 0x79, 0x66, 0xaf, 0x82, 0xf9, 0x95, 0x94, 0x4a, 0x9f, 0xef, 0xce, 0x35, 0x7a,
            0x22, 0x85, 0x4a, 0x80,
        ];
    }

    // To add another stablecoin (e.g. USDC, USDT, EURC), drop another
    // module here with `MAINNET_MINT`, `DECIMALS`, and either a real
    // Pyth `<X>/USD` feed id or `PYTH_FEED_ID_DISABLED` below to skip
    // the oracle. Then `initialize_protocol` for a fresh deployment
    // pointing at the new preset.

    /// Sentinel feed id meaning "no oracle wired". Used by deployments
    /// where the settlement asset is already USD-pegged (USDC/USDT) and
    /// a Pyth read is unnecessary; the program then skips the oracle
    /// gate and emits zeros for the price in events.
    pub const PYTH_FEED_ID_DISABLED: [u8; 32] = [0u8; 32];

    pub const fn pyth_feed_disabled(id: &[u8; 32]) -> bool {
        let mut i = 0;
        while i < 32 {
            if id[i] != 0 {
                return false;
            }
            i += 1;
        }
        true
    }

    /// Default Pyth staleness ceiling we ship with — Pyth's standard
    /// recommendation for user-facing settlement is 60 s.
    pub const DEFAULT_PYTH_MAX_STALENESS_SECS: u32 = 60;

    /// Re-export the AUDD bag at module root for backwards-compatible
    /// imports. New code should prefer `presets::audd::*`.
    pub use audd::{
        DECIMALS as AUDD_DECIMALS, MAINNET_MINT as AUDD_MAINNET_MINT,
        PYTH_FEED_ID as AUDD_PYTH_FEED_ID,
    };
}

/// Singleton config PDA. Holds the bot operator's authority key, the
/// destination of protocol-fee transfers, the pinned Jupiter v6 program
/// id, and the *settlement asset* this deployment uses (mint, decimals,
/// optional Pyth USD feed). The settlement asset is the currency users
/// "cash out" into — AUDD for an Australian-fiat deployment, but the
/// program itself is asset-agnostic.
#[account]
#[derive(InitSpace)]
pub struct ProtocolConfig {
    /// PDA bump.
    pub bump: u8,
    /// Authority allowed to call swap/settle and admin instructions.
    pub authority: Pubkey,
    /// Receives the protocol fee. Its settlement-asset ATA is the
    /// destination of every fee skim.
    pub fee_receiver: Pubkey,
    /// Pinned Jupiter v6 program id. Set at init so a future Jupiter
    /// upgrade can be reviewed and re-pointed via `update_jupiter_program`.
    pub jupiter_program: Pubkey,

    /// The mint this deployment treats as the settlement asset. Every
    /// position closes into this asset; the volume fee is skimmed from it;
    /// the high-water-mark is denominated in this asset's raw mint units.
    pub settlement_mint: Pubkey,
    /// Decimals of `settlement_mint`. Stored on-chain so off-chain
    /// readers and event consumers don't need a separate `getMint` call.
    pub settlement_decimals: u8,
    /// Pyth feed id (raw 32 bytes) for settlement_mint / USD. All zeros
    /// disables the oracle path entirely (use this when settling into a
    /// USD-pegged stablecoin where a Pyth read adds no value).
    pub settlement_pyth_feed_id: [u8; 32],
    /// Maximum staleness in seconds the program will accept on the Pyth
    /// price update. Ignored when `settlement_pyth_feed_id` is the
    /// disabled sentinel.
    pub settlement_pyth_max_staleness_secs: u32,
}

/// Per-user vault state. Tracks the high-water-mark (retained for the
/// daily-loss breaker and off-chain accounting); per-token balances live in
/// the program-owned token accounts (one per user/mint pair) rather than on
/// this PDA, so the PDA stays bounded.
#[account]
#[derive(InitSpace)]
pub struct UserVault {
    pub bump: u8,
    pub owner: Pubkey,
    /// Portfolio peak at last settlement, denominated in the settlement
    /// asset's raw mint units (settlement_decimals). The volume fee in
    /// `settle` is charged on realised notional (win or lose), so this no
    /// longer gates the fee — it advances to the post-fee balance and feeds
    /// the daily-loss circuit breaker only.
    pub high_water_mark: u64,
    /// Cumulative settlement-asset volume the vault has settled. Used
    /// by the public treasury indexer.
    pub lifetime_settlement_volume: u64,
    /// Cumulative settlement-asset volume fees this vault has paid.
    pub lifetime_settlement_fees: u64,
}

/// Maximum number of mints a user can include on their `RiskConfig`
/// allowlist. Picked to keep the PDA bounded under 1 KiB (8 × 32 = 256 B
/// for the array plus the rest of the struct).
pub const RISK_ALLOWLIST_MAX: usize = 8;

/// Per-vault risk-control PDA. The user owns and signs every change;
/// the bot operator cannot mutate this account, only read it. Both
/// `swap_via_jupiter` and `settle` consult this account before executing.
///
/// Sentinel semantics:
/// * `max_position_per_settle == 0` → no per-trade size cap.
/// * `max_daily_loss == 0`         → no daily-loss circuit breaker.
/// * `allowed_mints_count == 0`    → open mode, any mint allowed.
///
/// All limits are denominated in the settlement asset's raw mint units.
#[account]
#[derive(InitSpace)]
pub struct RiskConfig {
    pub bump: u8,
    /// Vault this config belongs to. Re-derivable from seeds, but kept
    /// inline so off-chain readers don't need to recompute.
    pub vault: Pubkey,
    /// Hard cap on the settlement-asset value of any single `settle`
    /// realisation. `0` disables.
    pub max_position_per_settle: u64,
    /// Hard cap on the cumulative settlement-asset loss the vault may
    /// realise inside one rolling 24 h window. `0` disables.
    pub max_daily_loss: u64,
    /// Running counter of settlement-asset units lost in the current
    /// window. Reset to 0 on the first settle that lands after
    /// `daily_window_start + 86400`.
    pub daily_loss_consumed: u64,
    /// Unix timestamp (seconds) when the current 24 h window started.
    pub daily_window_start: i64,
    /// Number of valid entries in `allowed_mints`. Bounded by
    /// `RISK_ALLOWLIST_MAX`. `0` means "no allowlist; open mode".
    pub allowed_mints_count: u8,
    /// Fixed-size mint allowlist. Only the first `allowed_mints_count`
    /// entries are meaningful. The settlement mint is always implicitly
    /// allowed regardless of this list.
    pub allowed_mints: [Pubkey; RISK_ALLOWLIST_MAX],
}

impl RiskConfig {
    /// Whether `mint` is permitted under this config. The settlement
    /// mint is always permitted (a user can never lock themselves out
    /// of settlement).
    pub fn permits_mint(&self, mint: &Pubkey, settlement_mint: &Pubkey) -> bool {
        if mint == settlement_mint {
            return true;
        }
        if self.allowed_mints_count == 0 {
            return true;
        }
        let n = (self.allowed_mints_count as usize).min(RISK_ALLOWLIST_MAX);
        self.allowed_mints[..n].iter().any(|m| m == mint)
    }
}

/// PDA seeds — kept centrally so client code can re-derive them.
pub mod seeds {
    pub const PROTOCOL_CONFIG: &[u8] = b"protocol-config";
    pub const USER_VAULT: &[u8] = b"user-vault";
    pub const VAULT_AUTHORITY: &[u8] = b"vault-authority";
    pub const VAULT_TOKEN_ACCOUNT: &[u8] = b"vault-token";
    pub const RISK_CONFIG: &[u8] = b"risk-config";
}
