use anchor_lang::prelude::*;

/// Singleton config PDA. Holds the bot operator's authority key and the
/// destination of protocol-fee transfers. Mirrors the EVM contract's owner +
/// `ProtocolAddress`.
#[account]
#[derive(InitSpace)]
pub struct ProtocolConfig {
    /// PDA bump.
    pub bump: u8,
    /// Authority allowed to call `swap_via_jupiter` and admin instructions.
    pub authority: Pubkey,
    /// Receives the protocol fee. On EVM this defaulted to 0x0; on Solana we
    /// require a real account because lamports/tokens can't be sent to the
    /// system program null address.
    pub fee_receiver: Pubkey,
    /// Pinned Jupiter v6 program id. Set at init so a future Jupiter
    /// upgrade can be reviewed and re-pointed via `update_jupiter_program`.
    pub jupiter_program: Pubkey,
}

/// Per-user vault state. Tracks the high-water-mark used for performance-fee
/// computation; per-token balances are derived from the program-owned token
/// accounts (one per user/mint pair) rather than re-stored here, to avoid
/// unbounded growth on the PDA.
#[account]
#[derive(InitSpace)]
pub struct UserVault {
    pub bump: u8,
    pub owner: Pubkey,
    /// USD-scaled-1e6 portfolio value at last settlement. Mirrors the EVM
    /// `highWaterMark[user]`.
    pub high_water_mark: u64,
}

/// PDA seeds — kept centrally so client code can re-derive them.
pub mod seeds {
    pub const PROTOCOL_CONFIG: &[u8] = b"protocol-config";
    pub const USER_VAULT: &[u8] = b"user-vault";
    pub const VAULT_AUTHORITY: &[u8] = b"vault-authority";
    pub const VAULT_TOKEN_ACCOUNT: &[u8] = b"vault-token";
}
