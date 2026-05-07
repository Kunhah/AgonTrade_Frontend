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
}
