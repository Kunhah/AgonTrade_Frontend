use std::env;

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use thiserror::Error;

const ARGON2_MEMORY_COST_KIB: u32 = 65_536;
const ARGON2_TIME_COST: u32 = 3;
const ARGON2_THREADS: u32 = 2;
const PASSWORD_PEPPER_ENV: &str = "PASSWORD_PEPPER";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordVerification {
    Valid,
    Invalid,
}

#[derive(Debug, Error)]
pub enum PasswordError {
    #[error("missing required {PASSWORD_PEPPER_ENV} environment variable")]
    MissingPepper,
    #[error("password hash error: {0}")]
    Hash(String),
}

pub fn hash_password(password: &str) -> Result<String, PasswordError> {
    let peppered = peppered_password(password)?;
    let salt = SaltString::generate(&mut OsRng);
    configured_argon2()?
        .hash_password(&peppered, &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| PasswordError::Hash(err.to_string()))
}

pub fn verify_password(
    password: &str,
    stored_hash: &str,
) -> Result<PasswordVerification, PasswordError> {
    if is_argon2_hash(stored_hash) {
        let parsed =
            PasswordHash::new(stored_hash).map_err(|err| PasswordError::Hash(err.to_string()))?;

        match verify_argon2_bytes(&peppered_password(password)?, &parsed)? {
            true => return Ok(PasswordVerification::Valid),
            false => {}
        }

        return Ok(PasswordVerification::Invalid);
    }

    Ok(PasswordVerification::Invalid)
}

fn configured_argon2() -> Result<Argon2<'static>, PasswordError> {
    let params = Params::new(
        ARGON2_MEMORY_COST_KIB,
        ARGON2_TIME_COST,
        ARGON2_THREADS,
        Some(32),
    )
    .map_err(|err| PasswordError::Hash(err.to_string()))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

fn peppered_password(password: &str) -> Result<Vec<u8>, PasswordError> {
    let pepper = env::var(PASSWORD_PEPPER_ENV).map_err(|_| PasswordError::MissingPepper)?;
    let mut combined = Vec::with_capacity(pepper.len() + password.len() + 1);
    combined.extend_from_slice(pepper.as_bytes());
    combined.push(0);
    combined.extend_from_slice(password.as_bytes());
    Ok(combined)
}

fn verify_argon2_bytes(password: &[u8], parsed: &PasswordHash<'_>) -> Result<bool, PasswordError> {
    match configured_argon2()?.verify_password(password, parsed) {
        Ok(()) => Ok(true),
        Err(argon2::password_hash::Error::Password) => Ok(false),
        Err(err) => Err(PasswordError::Hash(err.to_string())),
    }
}

fn is_argon2_hash(value: &str) -> bool {
    value.starts_with("$argon2")
}
