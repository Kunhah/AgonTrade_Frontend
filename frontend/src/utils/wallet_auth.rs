//! Wallet sign-in: connect the browser wallet, sign a one-time message, and
//! let the server decide whether that wallet already has an account.
//!
//! The message comes from `POST /api/auth/wallet/challenge`; signing it is an
//! EIP-191 `personal_sign`, which costs nothing and sends no transaction.
//! `POST /api/auth/wallet/verify` then either signs the user in (session
//! cookies set) or parks the wallet as a pending sign-up for `/register`.

use serde::Deserialize;

/// What the server said about a signed wallet.
#[derive(Debug, Clone, PartialEq)]
pub enum WalletSignIn {
    LoggedIn { post_login_path: String },
    /// No account for this wallet yet; the register form takes over.
    SignupRequired,
    /// The account has an authenticator app. Resend the same signature with
    /// the code via [`verify`].
    TotpRequired { address: String, signature: String },
}

/// A signature the user already produced, kept so a TOTP retry does not
/// ask the wallet again.
#[derive(Debug, Clone, PartialEq)]
pub struct SignedChallenge {
    pub address: String,
    pub signature: String,
}

#[derive(Deserialize)]
struct ActionChallengeResponse {
    address: String,
    message: String,
}

#[derive(Deserialize)]
struct ActionProofResponse {
    proof: String,
}

#[derive(Deserialize)]
struct ChallengeResponse {
    address: String,
    message: String,
}

#[derive(Deserialize)]
struct VerifyResponse {
    status: String,
    #[serde(default)]
    post_login_path: Option<String>,
}

/// Connect, fetch a challenge and sign it.
#[cfg(target_arch = "wasm32")]
pub async fn sign_challenge() -> Result<SignedChallenge, String> {
    use crate::utils::{evm_wallet, http::rest_json};

    if !evm_wallet::is_available().await.unwrap_or(false) {
        return Err("no_wallet".to_string());
    }
    let connected = evm_wallet::connect().await?;
    let body = serde_json::json!({ "address": connected.address }).to_string();
    let challenge: ChallengeResponse =
        rest_json("POST", "/api/auth/wallet/challenge", Some(body)).await?;
    let signed = evm_wallet::personal_sign(&challenge.message).await?;
    Ok(SignedChallenge {
        address: challenge.address,
        signature: signed.signature,
    })
}

/// Send a signed challenge (and a TOTP code when the account needs one).
#[cfg(target_arch = "wasm32")]
pub async fn verify(signed: &SignedChallenge, totp_code: Option<&str>) -> Result<WalletSignIn, String> {
    use crate::utils::http::rest_request_bytes;

    let body = serde_json::json!({
        "address": signed.address,
        "signature": signed.signature,
        "totp_code": totp_code,
    })
    .to_string();
    match rest_request_bytes("POST", "/api/auth/wallet/verify", Some(body)).await {
        Ok(bytes) => {
            let resp: VerifyResponse =
                serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            if resp.status == "signup_required" {
                Ok(WalletSignIn::SignupRequired)
            } else {
                Ok(WalletSignIn::LoggedIn {
                    post_login_path: resp
                        .post_login_path
                        .unwrap_or_else(|| "/dashboard".to_string()),
                })
            }
        }
        Err(err) => {
            // `rest_request_bytes` reduces a JSON error body to its `error`
            // text; the two-factor answer is recognizable by it.
            let lower = err.to_ascii_lowercase();
            if lower.contains("two-factor authentication required") {
                Ok(WalletSignIn::TotpRequired {
                    address: signed.address.clone(),
                    signature: signed.signature.clone(),
                })
            } else {
                Err(err)
            }
        }
    }
}

/// Link a wallet as a sign-in method to the signed-in account.
#[cfg(target_arch = "wasm32")]
pub async fn link_to_current_account() -> Result<String, String> {
    use crate::utils::http::rest_json;

    let signed = sign_challenge().await?;
    let body = serde_json::json!({
        "address": signed.address,
        "signature": signed.signature,
    })
    .to_string();
    let value: serde_json::Value =
        rest_json("POST", "/api/users/me/identities/wallet", Some(body)).await?;
    Ok(value
        .get("address")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string())
}

/// Ask the linked wallet to explicitly approve one sensitive account action.
/// The server returns a short-lived, one-use proof that is scoped to `action`.
#[cfg(target_arch = "wasm32")]
pub async fn authorize_sensitive_action(action: &str) -> Result<String, String> {
    use crate::utils::{evm_wallet, http::rest_json};

    if !evm_wallet::is_available().await.unwrap_or(false) {
        return Err("no_wallet".to_string());
    }
    let connected = evm_wallet::connect().await?;
    let body = serde_json::json!({ "address": connected.address, "action": action }).to_string();
    let challenge: ActionChallengeResponse = rest_json(
        "POST",
        "/api/users/me/re-auth/wallet/challenge",
        Some(body),
    )
    .await?;
    let signature = evm_wallet::personal_sign(&challenge.message).await?.signature;
    let body = serde_json::json!({
        "address": challenge.address,
        "action": action,
        "signature": signature,
    })
    .to_string();
    let proof: ActionProofResponse = rest_json(
        "POST",
        "/api/users/me/re-auth/wallet/verify",
        Some(body),
    )
    .await?;
    Ok(proof.proof)
}

/// `0x1234…abcd`
pub fn short_address(address: &str) -> String {
    if address.len() > 12 {
        format!("{}…{}", &address[..6], &address[address.len() - 4..])
    } else {
        address.to_string()
    }
}
