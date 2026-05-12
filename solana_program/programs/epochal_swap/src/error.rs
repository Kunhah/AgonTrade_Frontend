use anchor_lang::prelude::*;

#[error_code]
pub enum EpochalSwapError {
    #[msg("Caller is not the protocol authority")]
    Unauthorized,
    #[msg("Performance fee in basis points exceeds the 2000 bps cap")]
    FeeBpsAboveCap,
    #[msg("Insufficient balance in user vault")]
    InsufficientVaultBalance,
    #[msg("Realized output is below the supplied minimum")]
    OutputBelowMinimum,
    #[msg("Jupiter CPI program account does not match the configured Jupiter program ID")]
    JupiterProgramMismatch,
    #[msg("Vault PDA owner does not match the supplied user")]
    UserMismatch,
    #[msg("Settlement requires the output mint to be the configured settlement mint")]
    OutputMintNotSettlement,
    #[msg("Pyth price update is older than the maximum allowed staleness")]
    PythPriceStale,
    #[msg("Pyth price account does not match the configured settlement feed id")]
    PythFeedMismatch,
    #[msg("Pyth price is unavailable, malformed, or non-positive")]
    PythPriceUnavailable,
    #[msg("Settlement mint passed by the caller does not match the protocol config")]
    SettlementMintMismatch,
    #[msg("Math overflow while computing settlement-denominated profit")]
    MathOverflow,
    #[msg("Mint is not on the user's risk-config allowlist")]
    MintNotAllowed,
    #[msg("Trade size exceeds the user's max-position limit")]
    PositionExceedsLimit,
    #[msg("Vault has reached its daily loss circuit breaker")]
    DailyLossLimitExceeded,
    #[msg("Risk-config allowlist is larger than the supported maximum")]
    AllowlistTooLarge,
    #[msg("Risk-config PDA does not match the vault it was supplied for")]
    RiskConfigMismatch,
}
