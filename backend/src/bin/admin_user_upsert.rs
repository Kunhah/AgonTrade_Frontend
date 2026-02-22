use std::env;

use bcrypt::{hash, DEFAULT_COST};
use chrono::Utc;
use dotenvy::dotenv;
use scylla::client::session_builder::SessionBuilder;
use uuid::Uuid;

const ROLE_USER_CODE: &str = "10001";
const ROLE_ADMIN_CODE: &str = "941732879";

#[derive(Debug, Clone)]
struct AccountInput {
    email: String,
    username: String,
    password: String,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();
    let raw_args: Vec<String> = env::args().skip(1).collect();
    let from_env = raw_args.iter().any(|arg| arg == "--from-env");
    let accounts = if from_env {
        parse_accounts_from_env()?
    } else {
        parse_accounts(raw_args)?
    };
    if accounts.is_empty() {
        if from_env {
            println!("No VAULT seed accounts found in environment; skipping.");
            return Ok(());
        }
        eprintln!(
            "Usage: cargo run --bin admin_user_upsert -- \\
  --account <email>|<username>|<password> [--account <email>|<username>|<password> ...]\n\
Or: admin_user_upsert --from-env"
        );
        std::process::exit(2);
    }

    let contact_points = env::var("CASSANDRA_CONTACT_POINTS")
        .unwrap_or_else(|_| "127.0.0.1:9042".to_string());
    let keyspace = env::var("CASSANDRA_KEYSPACE").unwrap_or_else(|_| "epochalquant".to_string());
    validate_keyspace(&keyspace)?;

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
    session.use_keyspace(keyspace, true).await?;

    // Ensure required tables/columns exist.
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS users (user_id uuid PRIMARY KEY, username text, email text, password_hash text, tier text, roles set<text>, is_active boolean, email_verified boolean, confirmation_token text, two_factor_enabled boolean, created_at timestamp, updated_at timestamp, last_login_at timestamp, last_login_ip text, last_machine_fingerprint text, terms_accepted boolean, privacy_accepted boolean, risk_acknowledged boolean, terms_version text, privacy_version text, consent_language text, consented_at timestamp, consent_ip text, consent_user_agent text)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS users_by_email (email text PRIMARY KEY, user_id uuid)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS users_by_username (username text PRIMARY KEY, user_id uuid)",
            &[],
        )
        .await;

    for account in accounts {
        upsert_admin_user(&session, account).await?;
    }

    println!("Done.");
    Ok(())
}

async fn upsert_admin_user(
    session: &scylla::client::session::Session,
    account: AccountInput,
) -> Result<(), Box<dyn std::error::Error>> {
    let email = account.email.trim().to_lowercase();
    let username = account.username.trim().to_string();
    if email.is_empty() || username.is_empty() || account.password.is_empty() {
        return Err("email, username and password are required".into());
    }
    let password_hash = hash(account.password, DEFAULT_COST)?;
    let now = Utc::now();
    let roles = vec![ROLE_USER_CODE.to_string(), ROLE_ADMIN_CODE.to_string()];

    let existing = session
        .query_unpaged("SELECT user_id FROM users_by_email WHERE email = ?", (email.clone(),))
        .await?;
    let rows_result = existing.into_rows_result()?;
    let mut rows = rows_result.rows::<(Uuid,)>()?;
    let user_id = match rows.next() {
        Some(row) => row?.0,
        None => {
            let new_id = Uuid::new_v4();
            session
                .query_unpaged(
                    "INSERT INTO users_by_email (email, user_id) VALUES (?, ?)",
                    (email.clone(), new_id),
                )
                .await?;
            new_id
        }
    };

    // Upsert username index and primary user row.
    session
        .query_unpaged(
            "INSERT INTO users_by_username (username, user_id) VALUES (?, ?)",
            (username.clone(), user_id),
        )
        .await?;

    let user_exists = session
        .query_unpaged("SELECT user_id FROM users WHERE user_id = ?", (user_id,))
        .await?;
    let has_user = user_exists.into_rows_result()?.rows::<(Uuid,)>()?.next().is_some();

    if has_user {
        session
            .query_unpaged(
                "UPDATE users SET username = ?, email = ?, password_hash = ?, tier = ?, roles = ?, is_active = ?, email_verified = ?, confirmation_token = ?, two_factor_enabled = ?, updated_at = ? WHERE user_id = ?",
                (
                    username.clone(),
                    email.clone(),
                    password_hash,
                    "Free".to_string(),
                    roles,
                    true,
                    true,
                    Option::<String>::None,
                    false,
                    now,
                    user_id,
                ),
            )
            .await?;
        println!("Updated admin user: {} ({}) [{}]", username, email, user_id);
    } else {
        session
            .query_unpaged(
                "INSERT INTO users (user_id, username, email, password_hash, tier, roles, is_active, email_verified, confirmation_token, two_factor_enabled, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                (
                    user_id,
                    username.clone(),
                    email.clone(),
                    password_hash,
                    "Free".to_string(),
                    roles,
                    true,
                    true,
                    Option::<String>::None,
                    false,
                    now,
                    now,
                ),
            )
            .await?;
        println!("Created admin user: {} ({}) [{}]", username, email, user_id);
    }

    Ok(())
}

fn parse_accounts(args: Vec<String>) -> Result<Vec<AccountInput>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "--account" {
            let raw = args.get(i + 1).ok_or("missing value for --account")?.to_string();
            let parts: Vec<&str> = raw.split('|').collect();
            if parts.len() != 3 {
                return Err("invalid --account format; expected email|username|password".into());
            }
            out.push(AccountInput {
                email: parts[0].trim().to_string(),
                username: parts[1].trim().to_string(),
                password: parts[2].to_string(),
            });
            i += 2;
            continue;
        }
        if args[i] == "--from-env" {
            i += 1;
            continue;
        }
        return Err(format!("unknown argument: {}", args[i]).into());
    }
    Ok(out)
}

fn parse_accounts_from_env() -> Result<Vec<AccountInput>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    for suffix in ["73194", "84217"] {
        let email_key = format!("VAULT_{}_EMAIL", suffix);
        let password_key = format!("VAULT_{}_PASSWORD", suffix);
        let username_key = format!("VAULT_{}_USERNAME", suffix);

        let email = env::var(&email_key).unwrap_or_default().trim().to_lowercase();
        let password = env::var(&password_key).unwrap_or_default();
        if email.is_empty() && password.is_empty() {
            continue;
        }
        if email.is_empty() || password.is_empty() {
            return Err(format!(
                "Both {} and {} must be set together",
                email_key, password_key
            )
            .into());
        }
        let username = env::var(&username_key)
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| {
                email
                    .split('@')
                    .next()
                    .unwrap_or("admin")
                    .chars()
                    .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-' || *ch == '.')
                    .collect()
            });
        out.push(AccountInput {
            email,
            username,
            password,
        });
    }
    Ok(out)
}

fn validate_keyspace(keyspace: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut chars = keyspace.chars();
    let first = chars.next().ok_or("Keyspace name is empty")?;
    if !(first.is_ascii_alphabetic() || first == '_') {
        return Err("Invalid keyspace name: must start with letter or underscore".into());
    }
    for ch in chars {
        if !(ch.is_ascii_alphanumeric() || ch == '_') {
            return Err("Invalid keyspace name: only letters, numbers, underscores".into());
        }
    }
    Ok(())
}
