//! Notice before every automatic renewal (CDC art. 6 III and 46, Decreto
//! 7.962/2013 art. 4; the card networks require it too).
//!
//! Only card subscriptions renew on their own (Stripe, Paddle, FastSpring);
//! the PIX/boleto/crypto rails in [`EXPIRING_SUBSCRIPTION_SOURCES`] simply lapse.
//! Each paid charge on an auto-renewing rail stamps the next renewal date, the
//! plan and the amount on the user row ([`record_charge`]); the worker emails
//! the subscriber [`NOTICE_DAYS_MONTHLY`] (monthly) or [`NOTICE_DAYS_ANNUAL`]
//! (annual) days before it, once per renewal, with the price, the period, the
//! date and how to cancel.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Months, Utc};
use sqlx::{PgPool, Row};

use crate::auth::EXPIRING_SUBSCRIPTION_SOURCES;
use crate::email_service::{brand_email_document_public, EmailService};

pub const NOTICE_DAYS_MONTHLY: i32 = 7;
pub const NOTICE_DAYS_ANNUAL: i32 = 30;

pub const SCHEMA: [&str; 5] = [
    "ALTER TABLE users ADD COLUMN IF NOT EXISTS subscription_renews_at TIMESTAMPTZ",
    "ALTER TABLE users ADD COLUMN IF NOT EXISTS subscription_billing_period TEXT",
    "ALTER TABLE users ADD COLUMN IF NOT EXISTS subscription_plan_name TEXT",
    "ALTER TABLE users ADD COLUMN IF NOT EXISTS subscription_amount_cents BIGINT",
    // The renewal date the last notice was sent for, so each renewal is
    // announced exactly once.
    "ALTER TABLE users ADD COLUMN IF NOT EXISTS renewal_notice_sent_for TIMESTAMPTZ",
];

pub fn auto_renews(source: &str) -> bool {
    let source = source.to_ascii_lowercase();
    !EXPIRING_SUBSCRIPTION_SOURCES.contains(&source.as_str())
}

fn is_annual(billing_period: &str) -> bool {
    matches!(
        billing_period.trim().to_ascii_lowercase().as_str(),
        "annual" | "yearly" | "year"
    )
}

/// When a charge made at `charged_at` renews. Annual installments are billed
/// monthly, so they renew monthly.
pub fn next_renewal(charged_at: DateTime<Utc>, billing_period: &str) -> DateTime<Utc> {
    let months = if is_annual(billing_period) { 12 } else { 1 };
    charged_at
        .checked_add_months(Months::new(months))
        .unwrap_or(charged_at)
}

/// A charge succeeded (first payment or renewal). `billing_period`,
/// `plan_name` and `amount_cents` are kept from the previous charge when the
/// event doesn't carry them.
pub async fn record_charge(
    pool: &PgPool,
    email: &str,
    source: &str,
    billing_period: Option<&str>,
    plan_name: Option<&str>,
    amount_cents: Option<i64>,
) {
    if !auto_renews(source) {
        return;
    }
    let stored: Option<String> = sqlx::query(
        "SELECT subscription_billing_period FROM users WHERE LOWER(email) = LOWER($1)",
    )
    .bind(email)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
    .and_then(|row| row.try_get("subscription_billing_period").ok().flatten());
    let period = billing_period
        .map(str::to_string)
        .or(stored)
        .unwrap_or_else(|| "monthly".to_string());
    let renews_at = next_renewal(Utc::now(), &period);
    if let Err(err) = sqlx::query(
        r#"
        UPDATE users
        SET subscription_renews_at = $2,
            subscription_billing_period = $3,
            subscription_plan_name = COALESCE($4, subscription_plan_name),
            subscription_amount_cents = COALESCE($5, subscription_amount_cents)
        WHERE LOWER(email) = LOWER($1)
        "#,
    )
    .bind(email)
    .bind(renews_at)
    .bind(&period)
    .bind(plan_name)
    .bind(amount_cents.filter(|a| *a > 0))
    .execute(pool)
    .await
    {
        tracing::error!(error = %err, "renewal date not recorded; no notice will be sent");
    }
}

/// The subscription ended: nothing left to announce.
pub async fn clear(pool: &PgPool, email: &str) {
    let _ = sqlx::query(
        "UPDATE users SET subscription_renews_at = NULL WHERE LOWER(email) = LOWER($1)",
    )
    .bind(email)
    .execute(pool)
    .await;
}

struct DueNotice {
    id: uuid::Uuid,
    email: String,
    language: String,
    plan: String,
    period: String,
    amount_cents: Option<i64>,
    renews_at: DateTime<Utc>,
}

async fn due_notices(pool: &PgPool) -> Result<Vec<DueNotice>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT id, email, consent_language, subscription_plan_name,
               subscription_billing_period, subscription_amount_cents, subscription_renews_at
        FROM users
        WHERE tier > 0
          AND email IS NOT NULL
          AND anonymized_at IS NULL
          AND subscription_renews_at > NOW()
          AND subscription_renews_at <= NOW() + make_interval(days =>
                CASE WHEN LOWER(COALESCE(subscription_billing_period, '')) IN ('annual', 'yearly', 'year')
                     THEN $1 ELSE $2 END)
          AND renewal_notice_sent_for IS DISTINCT FROM subscription_renews_at
        LIMIT 200
        "#,
    )
    .bind(NOTICE_DAYS_ANNUAL)
    .bind(NOTICE_DAYS_MONTHLY)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| DueNotice {
            id: row.get("id"),
            email: row.get("email"),
            language: row
                .try_get::<Option<String>, _>("consent_language")
                .ok()
                .flatten()
                .unwrap_or_else(|| "en-us".into()),
            plan: row
                .try_get::<Option<String>, _>("subscription_plan_name")
                .ok()
                .flatten()
                .unwrap_or_else(|| "EpochalQuant".into()),
            period: row
                .try_get::<Option<String>, _>("subscription_billing_period")
                .ok()
                .flatten()
                .unwrap_or_else(|| "monthly".into()),
            amount_cents: row.try_get("subscription_amount_cents").ok().flatten(),
            renews_at: row.get("subscription_renews_at"),
        })
        .collect())
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Subject and HTML for one notice, in the subscriber's language.
fn notice_email(notice: &DueNotice, site: &str) -> (String, String) {
    let lang = match notice.language.as_str() {
        "pt-br" => "pt-br",
        "es" => "es",
        _ => "en-us",
    };
    let annual = is_annual(&notice.period);
    let date = notice.renews_at.format("%d/%m/%Y").to_string();
    let amount = notice
        .amount_cents
        .map(|c| format!("US$ {:.2}", c as f64 / 100.0));
    let manage = format!("{site}/{lang}/profile");
    let plan = escape(&notice.plan);
    let (subject, heading, period, price_line, body, cta) = match lang {
        "pt-br" => (
            format!("Sua assinatura renova em {date}"),
            "Aviso de renovação automática",
            if annual { "anual" } else { "mensal" },
            amount.map(|a| format!("<p>Valor: <span class=\"highlight\">{a}</span> (o mesmo da última cobrança, mais impostos aplicáveis)</p>")),
            format!("Sua assinatura será renovada automaticamente em <span class=\"highlight\">{date}</span> e cobrada no mesmo cartão. Se não quiser renovar, cancele antes dessa data no seu perfil; o acesso continua até o fim do período já pago."),
            "Gerenciar ou cancelar",
        ),
        "es" => (
            format!("Tu suscripción se renueva el {date}"),
            "Aviso de renovación automática",
            if annual { "anual" } else { "mensual" },
            amount.map(|a| format!("<p>Importe: <span class=\"highlight\">{a}</span> (el mismo del último cobro, más impuestos aplicables)</p>")),
            format!("Tu suscripción se renovará automáticamente el <span class=\"highlight\">{date}</span> y se cobrará en la misma tarjeta. Si no quieres renovar, cancela antes de esa fecha en tu perfil; el acceso sigue hasta el final del período ya pagado."),
            "Gestionar o cancelar",
        ),
        _ => (
            format!("Your subscription renews on {date}"),
            "Automatic renewal notice",
            if annual { "annual" } else { "monthly" },
            amount.map(|a| format!("<p>Amount: <span class=\"highlight\">{a}</span> (same as your last charge, plus applicable taxes)</p>")),
            format!("Your subscription renews automatically on <span class=\"highlight\">{date}</span> and will be charged to the same card. To stop it, cancel before that date in your profile; you keep access until the end of the period you already paid for."),
            "Manage or cancel",
        ),
    };
    let period_label = match lang {
        "pt-br" => "Periodicidade",
        "es" => "Periodicidad",
        _ => "Billing period",
    };
    let plan_label = match lang {
        "pt-br" | "es" => "Plano",
        _ => "Plan",
    };
    let html = brand_email_document_public(
        &subject,
        &format!(
            r#"<div class="hero">
  <h1>{heading}</h1>
  <p>{plan_label}: <span class="highlight">{plan}</span></p>
  <p>{period_label}: <span class="highlight">{period}</span></p>
  {price_line}
  <p>{body}</p>
  <a class="cta" href="{manage}">{cta}</a>
</div>"#,
            price_line = price_line.unwrap_or_default(),
        ),
    );
    (subject, html)
}

async fn send_due(pool: &PgPool, email_service: &EmailService, site: &str) {
    let due = match due_notices(pool).await {
        Ok(due) => due,
        Err(err) => {
            tracing::error!(error = %err, "renewal notice scan failed");
            return;
        }
    };
    for notice in due {
        let (subject, html) = notice_email(&notice, site);
        match email_service
            .send_account_notice(&notice.email, &subject, &html)
            .await
        {
            Ok(()) => {
                let _ = sqlx::query(
                    "UPDATE users SET renewal_notice_sent_for = $1 WHERE id = $2",
                )
                .bind(notice.renews_at)
                .bind(notice.id)
                .execute(pool)
                .await;
                tracing::info!(user_id = %notice.id, renews_at = %notice.renews_at, "renewal notice sent");
            }
            Err(err) => {
                tracing::error!(user_id = %notice.id, error = %err, "renewal notice failed; will retry");
            }
        }
    }
}

/// Hourly sweep. Run on exactly one instance (`BACKGROUND_WORKERS_ENABLED`).
pub async fn run_worker(pool: PgPool, email_service: Arc<EmailService>) {
    let site = std::env::var("APP_BASE_URL")
        .unwrap_or_else(|_| "http://localhost:5000".into())
        .trim_end_matches('/')
        .to_string();
    let mut interval = tokio::time::interval(Duration::from_secs(3600));
    loop {
        interval.tick().await;
        send_due(&pool, &email_service, &site).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn renewal_follows_calendar_months() {
        let jan31 = Utc.with_ymd_and_hms(2026, 1, 31, 12, 0, 0).unwrap();
        assert_eq!(
            next_renewal(jan31, "monthly"),
            Utc.with_ymd_and_hms(2026, 2, 28, 12, 0, 0).unwrap()
        );
        assert_eq!(
            next_renewal(jan31, "annual"),
            Utc.with_ymd_and_hms(2027, 1, 31, 12, 0, 0).unwrap()
        );
        assert_eq!(
            next_renewal(jan31, "annual_installments"),
            Utc.with_ymd_and_hms(2026, 2, 28, 12, 0, 0).unwrap()
        );
    }

    #[test]
    fn only_card_rails_auto_renew() {
        assert!(auto_renews("stripe"));
        assert!(auto_renews("Paddle"));
        assert!(auto_renews("fastspring"));
        assert!(!auto_renews("asaas"));
        assert!(!auto_renews("crypto"));
        assert!(!auto_renews("mercadopago"));
    }

    #[test]
    fn notice_states_price_period_date_and_cancel() {
        let notice = DueNotice {
            id: uuid::Uuid::nil(),
            email: "a@b.c".into(),
            language: "pt-br".into(),
            plan: "Pro".into(),
            period: "monthly".into(),
            amount_cents: Some(3470),
            renews_at: Utc.with_ymd_and_hms(2026, 11, 3, 0, 0, 0).unwrap(),
        };
        let (subject, html) = notice_email(&notice, "https://x.io");
        assert_eq!(subject, "Sua assinatura renova em 03/11/2026");
        assert!(html.contains("US$ 34.70"));
        assert!(html.contains("mensal"));
        assert!(html.contains("cancele antes dessa data"));
        assert!(html.contains("https://x.io/pt-br/profile"));
    }
}
