use std::env;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::statement::{Consistency, Statement};
use uuid::Uuid;

const WALLET_CONSISTENCY: Consistency = Consistency::Quorum;

#[derive(Debug, Clone)]
pub struct LinkedWallet {
    pub wallet_address: String,
    pub chain: String,
    pub linked_at: DateTime<Utc>,
}

#[derive(Debug, thiserror::Error)]
pub enum WalletError {
    #[error("wallet storage unavailable")]
    Unavailable,
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("database error: {0}")]
    Database(String),
}

pub struct WalletService {
    session: Option<Arc<Session>>,
    keyspace: String,
}

impl WalletService {
    pub async fn new_from_env() -> Self {
        let contact_points =
            env::var("CASSANDRA_CONTACT_POINTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace =
            env::var("CASSANDRA_KEYSPACE").unwrap_or_else(|_| "epochalquant".to_string());

        let session = match build_session(&contact_points, &keyspace).await {
            Ok(s) => {
                tracing::info!("📦 WalletService initialized with Cassandra database");
                Some(Arc::new(s))
            }
            Err(e) => {
                tracing::warn!(
                    "⚠️  WalletService: Cassandra unavailable ({}); on-chain wallet linking disabled",
                    e
                );
                None
            }
        };

        Self { session, keyspace }
    }

    fn session_ref(&self) -> Result<&Arc<Session>, WalletError> {
        self.session.as_ref().ok_or(WalletError::Unavailable)
    }

    pub fn keyspace(&self) -> &str {
        &self.keyspace
    }

    pub async fn link_wallet(
        &self,
        user_id: Uuid,
        chain: &str,
        wallet_address: &str,
    ) -> Result<LinkedWallet, WalletError> {
        let chain = normalize_chain(chain)?;
        let wallet = normalize_wallet_address(wallet_address)?;
        let linked_at = Utc::now();

        let mut stmt = Statement::new(
            "INSERT INTO user_wallets (user_id, chain, wallet_address, linked_at) VALUES (?, ?, ?, ?)"
                .to_string(),
        );
        stmt.set_consistency(WALLET_CONSISTENCY);

        self.session_ref()?
            .query_unpaged(stmt, (user_id, &chain, &wallet, linked_at))
            .await
            .map_err(|e| WalletError::Database(e.to_string()))?;

        Ok(LinkedWallet {
            wallet_address: wallet,
            chain,
            linked_at,
        })
    }

    pub async fn get_wallet(
        &self,
        user_id: Uuid,
        chain: &str,
    ) -> Result<Option<LinkedWallet>, WalletError> {
        let chain = normalize_chain(chain)?;
        let mut stmt = Statement::new(
            "SELECT wallet_address, linked_at FROM user_wallets WHERE user_id = ? AND chain = ?"
                .to_string(),
        );
        stmt.set_consistency(WALLET_CONSISTENCY);

        let result = self
            .session_ref()?
            .query_unpaged(stmt, (user_id, &chain))
            .await
            .map_err(|e| WalletError::Database(e.to_string()))?;

        let rows = result
            .into_rows_result()
            .map_err(|e| WalletError::Database(e.to_string()))?;
        let mut iter = rows
            .rows::<(String, DateTime<Utc>)>()
            .map_err(|e| WalletError::Database(e.to_string()))?;
        match iter.next() {
            Some(Ok((wallet_address, linked_at))) => Ok(Some(LinkedWallet {
                wallet_address,
                chain,
                linked_at,
            })),
            Some(Err(e)) => Err(WalletError::Database(e.to_string())),
            None => Ok(None),
        }
    }
}

fn normalize_chain(chain: &str) -> Result<String, WalletError> {
    let trimmed = chain.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return Err(WalletError::Invalid("chain is required".into()));
    }
    Ok(trimmed)
}

fn normalize_wallet_address(address: &str) -> Result<String, WalletError> {
    let trimmed = address.trim();
    let stripped = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .ok_or_else(|| WalletError::Invalid("wallet address must start with 0x".into()))?;
    if stripped.len() != 40 {
        return Err(WalletError::Invalid(
            "wallet address must be 20 bytes (40 hex chars)".into(),
        ));
    }
    if !stripped.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(WalletError::Invalid(
            "wallet address contains non-hex characters".into(),
        ));
    }
    Ok(format!("0x{}", stripped.to_ascii_lowercase()))
}

async fn build_session(
    contact_points: &str,
    keyspace: &str,
) -> Result<Session, scylla::errors::NewSessionError> {
    let mut builder = SessionBuilder::new();
    for point in contact_points
        .split(',')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
    {
        builder = builder.known_node(point);
    }
    let session = builder.build().await?;
    let _ = session
        .query_unpaged(
            format!(
                "CREATE KEYSPACE IF NOT EXISTS {} WITH REPLICATION = {{ 'class' : 'SimpleStrategy', 'replication_factor' : 1 }}",
                keyspace
            ),
            &[],
        )
        .await;
    let _ = session.use_keyspace(keyspace, true).await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS user_wallets (user_id uuid, chain text, wallet_address text, linked_at timestamp, PRIMARY KEY (user_id, chain))",
            &[],
        )
        .await;
    Ok(session)
}
