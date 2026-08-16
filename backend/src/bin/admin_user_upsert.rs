use std::env;

use chrono::Utc;
use dotenvy::dotenv;
use sqlx::{postgres::PgPoolOptions, PgPool};
use uuid::Uuid;

#[path = "../passwords.rs"]
mod passwords;
#[path = "../shared/postgres.rs"]
mod postgres;

use passwords::hash_password;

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
  --account <email>|<username> [--account <email>|<username> ...]\n\
Or: admin_user_upsert --from-env"
        );
        std::process::exit(2);
    }

    let database_url = postgres::database_url_from_env()
        .map_err(|_| "POSTGRES_DATABASE_URL or DATABASE_URL must be set")?;
    let pool = PgPoolOptions::new()
        .min_connections(1)
        .max_connections(5)
        .connect(&database_url)
        .await?;

    initialize_auth_schema(&pool).await?;

    for account in accounts {
        upsert_admin_user(&pool, account).await?;
    }

    println!("Done.");
    Ok(())
}

async fn initialize_auth_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query("CREATE EXTENSION IF NOT EXISTS pgcrypto")
        .execute(pool)
        .await?;
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS users (
            id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
            username VARCHAR(255) UNIQUE NOT NULL,
            password_hash TEXT NOT NULL,
            email VARCHAR(255),
            tier INTEGER NOT NULL DEFAULT 0,
            created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .execute(pool)
    .await?;
    for statement in [
        "ALTER TABLE users ALTER COLUMN password_hash TYPE TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS roles TEXT[] NOT NULL DEFAULT ARRAY['10001']::TEXT[]",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS is_active BOOLEAN NOT NULL DEFAULT TRUE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS email_verified BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS confirmation_token TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS password_reset_token_hash TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS password_reset_sent_at TIMESTAMPTZ",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS password_reset_expires_at TIMESTAMPTZ",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS two_factor_enabled BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS last_login_at TIMESTAMPTZ",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS last_login_ip TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS last_machine_fingerprint TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS terms_accepted BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS privacy_accepted BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS risk_acknowledged BOOLEAN NOT NULL DEFAULT FALSE",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS terms_version TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS privacy_version TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS consent_language TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS consented_at TIMESTAMPTZ",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS consent_ip TEXT",
        "ALTER TABLE users ADD COLUMN IF NOT EXISTS consent_user_agent TEXT",
    ] {
        sqlx::query(statement).execute(pool).await?;
    }
    sqlx::query(
        "CREATE UNIQUE INDEX IF NOT EXISTS auth_users_email_unique ON users(email) WHERE email IS NOT NULL",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "CREATE UNIQUE INDEX IF NOT EXISTS auth_users_confirmation_token_unique ON users(confirmation_token) WHERE confirmation_token IS NOT NULL",
    )
    .execute(pool)
    .await?;
    sqlx::query(
        "CREATE UNIQUE INDEX IF NOT EXISTS auth_users_password_reset_token_hash_unique ON users(password_reset_token_hash) WHERE password_reset_token_hash IS NOT NULL",
    )
    .execute(pool)
    .await?;
    Ok(())
}

async fn upsert_admin_user(
    pool: &PgPool,
    account: AccountInput,
) -> Result<(), Box<dyn std::error::Error>> {
    let email = account.email.trim().to_lowercase();
    let username = account.username.trim().to_string();
    if email.is_empty() || username.is_empty() || account.password.is_empty() {
        return Err("email, username and password are required".into());
    }

    let password_hash = hash_password(&account.password)?;
    let now = Utc::now();
    let roles = vec![ROLE_USER_CODE.to_string(), ROLE_ADMIN_CODE.to_string()];
    let existing_id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE email = $1")
        .bind(&email)
        .fetch_optional(pool)
        .await?;
    let user_id = existing_id.unwrap_or_else(Uuid::new_v4);

    sqlx::query(
        r#"
        INSERT INTO users (
            id, username, email, password_hash, tier, roles, is_active, email_verified,
            confirmation_token, two_factor_enabled, created_at, updated_at
        ) VALUES (
            $1, $2, $3, $4, 0, $5, TRUE, TRUE,
            NULL, FALSE, $6, $6
        )
        ON CONFLICT (id) DO UPDATE
        SET username = EXCLUDED.username,
            email = EXCLUDED.email,
            password_hash = EXCLUDED.password_hash,
            tier = EXCLUDED.tier,
            roles = EXCLUDED.roles,
            is_active = EXCLUDED.is_active,
            email_verified = EXCLUDED.email_verified,
            confirmation_token = EXCLUDED.confirmation_token,
            two_factor_enabled = EXCLUDED.two_factor_enabled,
            updated_at = EXCLUDED.updated_at
        "#,
    )
    .bind(user_id)
    .bind(&username)
    .bind(&email)
    .bind(password_hash)
    .bind(&roles)
    .bind(now)
    .execute(pool)
    .await?;

    println!("Upserted admin user: {} ({}) [{}]", username, email, user_id);
    Ok(())
}

fn parse_accounts(args: Vec<String>) -> Result<Vec<AccountInput>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "--account" {
            let raw = args
                .get(i + 1)
                .ok_or("missing value for --account")?
                .to_string();
            let parts: Vec<&str> = raw.split('|').collect();
            if parts.len() != 2 {
                return Err("invalid --account format; expected email|username".into());
            }
            let email = parts[0].trim().to_string();
            let username = parts[1].trim().to_string();
            let password =
                read_password_prompt(&format!("Password for {} ({}): ", username, email))?;
            out.push(AccountInput {
                email,
                username,
                password,
            });
            i += 2;
            continue;
        }
        return Err(format!("unexpected argument: {}", args[i]).into());
    }
    Ok(out)
}

fn parse_accounts_from_env() -> Result<Vec<AccountInput>, Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    for suffix in ["73194", "84217"] {
        let email_key = format!("VAULT_{}_EMAIL", suffix);
        let password_key = format!("VAULT_{}_PASSWORD", suffix);
        let username_key = format!("VAULT_{}_USERNAME", suffix);

        let email = env::var(&email_key).unwrap_or_default().trim().to_string();
        let password = env::var(&password_key).unwrap_or_default();
        if email.is_empty() || password.is_empty() {
            continue;
        }
        let username = env::var(&username_key)
            .unwrap_or_else(|_| normalize_username(&email))
            .trim()
            .to_string();
        out.push(AccountInput {
            email,
            username,
            password,
        });
    }
    Ok(out)
}

fn normalize_username(email: &str) -> String {
    let local_part = email.split('@').next().unwrap_or(email);
    local_part
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
        .collect::<String>()
        .to_lowercase()
}

fn read_password_prompt(prompt: &str) -> Result<String, Box<dyn std::error::Error>> {
    let status = std::process::Command::new("stty").arg("-echo").status()?;
    if !status.success() {
        return Err("failed to disable terminal echo".into());
    }
    eprint!("{prompt}");
    let mut password = String::new();
    std::io::stdin().read_line(&mut password)?;
    let _ = std::process::Command::new("stty").arg("echo").status();
    eprintln!();
    Ok(password.trim_end_matches(['\n', '\r']).to_string())
}
