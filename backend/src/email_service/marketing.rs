//! Marketing email compliance (CDC art. 39 III and 43 §2, LGPD art. 8 §5 and
//! 18 IX, Decreto 7.962/2013 art. 2).
//!
//! Every marketing message goes out through [`EmailService::send_marketing`]:
//!
//! - one message per recipient, so nobody sees anyone else's address;
//! - addresses that unsubscribed are skipped;
//! - a footer with a personal one-click unsubscribe link and the company's
//!   legal name, CNPJ and address is added to every message.
//!
//! The company details come from `COMPANY_LEGAL_NAME`, `COMPANY_CNPJ` and
//! `COMPANY_ADDRESS`; the unsubscribe links are signed with
//! `EMAIL_UNSUBSCRIBE_SECRET`. Marketing mail is refused (logged, not sent)
//! while any of them is missing. Account and billing mail is unaffected.

use std::sync::{Arc, OnceLock};

use axum::{
    extract::Query,
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    Extension,
};
use chrono::Utc;
use hmac::{Hmac, Mac};
use scylla::statement::Statement;
use serde::Deserialize;
use sha2::Sha256;

use super::{email_site_url, EmailError, EmailService, EMAIL_CONSISTENCY};

type HmacSha256 = Hmac<Sha256>;

struct SenderIdentity {
    legal_name: String,
    cnpj: String,
    address: String,
}

fn sender_identity() -> Result<&'static SenderIdentity, EmailError> {
    static IDENTITY: OnceLock<Option<SenderIdentity>> = OnceLock::new();
    IDENTITY
        .get_or_init(|| {
            let read = |key: &str| {
                std::env::var(key)
                    .ok()
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty())
            };
            let identity = SenderIdentity {
                legal_name: read("COMPANY_LEGAL_NAME")?,
                cnpj: read("COMPANY_CNPJ")?,
                address: read("COMPANY_ADDRESS")?,
            };
            if !is_valid_cnpj(&identity.cnpj) {
                tracing::error!(cnpj = %identity.cnpj, "COMPANY_CNPJ fails the check digits");
                return None;
            }
            Some(identity)
        })
        .as_ref()
        .ok_or_else(|| {
            EmailError::Configuration(
                "marketing email needs COMPANY_LEGAL_NAME, COMPANY_CNPJ (valid) and COMPANY_ADDRESS"
                    .into(),
            )
        })
}

fn unsubscribe_secret() -> Result<&'static [u8], EmailError> {
    static SECRET: OnceLock<Option<String>> = OnceLock::new();
    SECRET
        .get_or_init(|| {
            std::env::var("EMAIL_UNSUBSCRIBE_SECRET")
                .ok()
                .filter(|v| v.trim().len() >= 32)
        })
        .as_deref()
        .map(str::as_bytes)
        .ok_or_else(|| {
            EmailError::Configuration(
                "EMAIL_UNSUBSCRIBE_SECRET (32+ chars) is required for marketing email".into(),
            )
        })
}

fn normalize(email: &str) -> String {
    email.trim().to_ascii_lowercase()
}

fn mac_for(secret: &[u8], email: &str) -> HmacSha256 {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(b"unsubscribe:");
    mac.update(normalize(email).as_bytes());
    mac
}

fn unsubscribe_token(secret: &[u8], email: &str) -> String {
    hex::encode(mac_for(secret, email).finalize().into_bytes())
}

fn token_matches(secret: &[u8], email: &str, token: &str) -> bool {
    let Ok(raw) = hex::decode(token.trim()) else {
        return false;
    };
    mac_for(secret, email).verify_slice(&raw).is_ok()
}

fn unsubscribe_url(secret: &[u8], email: &str) -> String {
    format!(
        "{}/api/email/unsubscribe?e={}&t={}",
        email_site_url(),
        urlencoding::encode(&normalize(email)),
        unsubscribe_token(secret, email)
    )
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// CNPJ check digits, numeric or the alphanumeric format the Receita Federal
/// issues from July 2026 (each character counts as its ASCII code minus 48).
pub fn is_valid_cnpj(raw: &str) -> bool {
    let chars: Vec<char> = raw
        .chars()
        .filter(|c| !matches!(c, '.' | '/' | '-' | ' '))
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if chars.len() != 14
        || !chars[..12].iter().all(|c| c.is_ascii_alphanumeric())
        || !chars[12..].iter().all(|c| c.is_ascii_digit())
    {
        return false;
    }
    let values: Vec<u32> = chars.iter().map(|c| *c as u32 - 48).collect();
    if values.iter().all(|v| *v == values[0]) {
        return false;
    }
    let digit = |len: usize| {
        let sum: u32 = values[..len]
            .iter()
            .rev()
            .enumerate()
            .map(|(i, v)| v * (2 + (i as u32 % 8)))
            .sum();
        let rest = sum % 11;
        if rest < 2 {
            0
        } else {
            11 - rest
        }
    };
    digit(12) == values[12] && digit(13) == values[13]
}

fn compliance_footer(identity: &SenderIdentity, unsubscribe: &str) -> String {
    format!(
        r#"<div style="max-width:640px;margin:0 auto;padding:16px 20px 28px;font-family:Arial,sans-serif;font-size:12px;line-height:1.6;color:#8b9cb3;text-align:center;">
  <p style="margin:0 0 8px;">Você recebe este e-mail porque se cadastrou na nossa plataforma. Para não receber mais comunicações de marketing, <a href="{unsubscribe}" style="color:#00b2fc;">descadastre-se aqui</a>.<br>You are receiving this because you signed up. <a href="{unsubscribe}" style="color:#00b2fc;">Unsubscribe</a>.</p>
  <p style="margin:0;">{name} · CNPJ {cnpj} · {address}</p>
</div>"#,
        unsubscribe = escape(unsubscribe),
        name = escape(&identity.legal_name),
        cnpj = escape(&identity.cnpj),
        address = escape(&identity.address),
    )
}

/// Insert the footer before `</body>`, or append it when the HTML (an
/// admin-written campaign, say) has no body tag.
fn with_footer(html: &str, footer: &str) -> String {
    match html.to_ascii_lowercase().rfind("</body>") {
        Some(at) => format!("{}{}{}", &html[..at], footer, &html[at..]),
        None => format!("{html}{footer}"),
    }
}

impl EmailService {
    /// Send marketing mail: see the module docs. Recipients are sent one by
    /// one; the call fails only when nothing could be delivered.
    pub(super) async fn send_marketing(
        &self,
        recipients: &[String],
        subject: &str,
        html: &str,
    ) -> Result<(), EmailError> {
        let identity = sender_identity().inspect_err(|e| tracing::error!("{e}"))?;
        let secret = unsubscribe_secret().inspect_err(|e| tracing::error!("{e}"))?;
        let mut delivered = 0usize;
        let mut first_err = None;
        for recipient in recipients {
            if self.is_opted_out(recipient).await {
                tracing::info!(recipient = %recipient, "skipping marketing email: unsubscribed");
                continue;
            }
            let footer = compliance_footer(identity, &unsubscribe_url(secret, recipient));
            match self
                .deliver(
                    std::slice::from_ref(recipient),
                    subject,
                    &with_footer(html, &footer),
                    false,
                )
                .await
            {
                Ok(()) => delivered += 1,
                Err(err) => {
                    tracing::warn!(recipient = %recipient, error = %err, "marketing email failed");
                    first_err.get_or_insert(err);
                }
            }
        }
        match first_err {
            Some(err) if delivered == 0 => Err(err),
            _ => Ok(()),
        }
    }

    /// Fails closed: when the opt-out list can't be read we don't know whether
    /// the person unsubscribed, so we don't send.
    async fn is_opted_out(&self, address: &str) -> bool {
        let Some(session) = self.session.as_ref() else {
            tracing::warn!("opt-out list unavailable (no Cassandra); withholding marketing email");
            return true;
        };
        let mut query =
            Statement::new("SELECT address FROM email_marketing_optout WHERE address = ?");
        query.set_consistency(EMAIL_CONSISTENCY);
        match session.query_unpaged(query, (normalize(address),)).await {
            Ok(result) => match result.into_rows_result() {
                Ok(rows) => rows.rows_num() > 0,
                Err(_) => true,
            },
            Err(err) => {
                tracing::warn!(error = %err, "opt-out lookup failed; withholding marketing email");
                true
            }
        }
    }

    async fn opt_out(&self, address: &str) -> Result<(), EmailError> {
        let address = normalize(address);
        let mut insert = Statement::new(
            "INSERT INTO email_marketing_optout (address, created_at) VALUES (?, ?)",
        );
        insert.set_consistency(EMAIL_CONSISTENCY);
        self.session_ref()?
            .query_unpaged(insert, (address.as_str(), Utc::now()))
            .await
            .map_err(|e| EmailError::Database(e.to_string()))?;
        if let Err(err) = self.unsubscribe_newsletter(&address).await {
            tracing::warn!(error = %err, "opt-out recorded but newsletter flag not cleared");
        }
        tracing::info!(address = %address, "marketing opt-out recorded");
        Ok(())
    }
}

#[derive(Deserialize)]
pub struct UnsubscribeQuery {
    e: String,
    t: String,
}

fn page(title: &str, body: &str) -> Response {
    let html = format!(
        r#"<!doctype html><html lang="pt-BR"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="robots" content="noindex"><title>{title}</title></head>
<body style="margin:0;background:#060a10;color:#e5eef8;font-family:Arial,sans-serif;">
<main style="max-width:520px;margin:12vh auto;padding:0 20px;line-height:1.6;">{body}</main></body></html>"#
    );
    ([(header::CACHE_CONTROL, "no-store")], Html(html)).into_response()
}

fn invalid_link() -> Response {
    (
        StatusCode::BAD_REQUEST,
        page(
            "Link inválido",
            "<h1>Link inválido</h1><p>Este link de descadastro não é válido. Use o link do e-mail mais recente ou escreva para contato@agontrade.io.</p><p>This unsubscribe link is not valid.</p>",
        ),
    )
        .into_response()
}

/// `GET /api/email/unsubscribe?e=..&t=..`: a confirmation page. The opt-out
/// itself is a POST so mail scanners that prefetch links don't trigger it.
pub async fn unsubscribe_page(Query(q): Query<UnsubscribeQuery>) -> Response {
    let Ok(secret) = unsubscribe_secret() else {
        return invalid_link();
    };
    if !token_matches(secret, &q.e, &q.t) {
        return invalid_link();
    }
    let action = format!(
        "/api/email/unsubscribe?e={}&t={}",
        urlencoding::encode(&normalize(&q.e)),
        escape(q.t.trim())
    );
    page(
        "Descadastrar",
        &format!(
            r#"<h1 style="font-size:24px;">Descadastrar de e-mails de marketing</h1>
<p>Endereço: <strong>{email}</strong></p>
<p>Você continuará recebendo e-mails da sua conta e de cobrança.<br><span style="color:#8b9cb3;">Account and billing emails will still arrive.</span></p>
<form method="post" action="{action}"><button type="submit" style="padding:12px 18px;border:0;border-radius:10px;background:#00b2fc;color:#04130f;font-weight:700;cursor:pointer;">Confirmar descadastro / Unsubscribe</button></form>"#,
            email = escape(&normalize(&q.e)),
        ),
    )
}

/// `POST /api/email/unsubscribe?e=..&t=..`: records the opt-out. Also the
/// RFC 8058 one-click target.
pub async fn unsubscribe_confirm(
    Extension(email_service): Extension<Arc<EmailService>>,
    Query(q): Query<UnsubscribeQuery>,
) -> Response {
    let Ok(secret) = unsubscribe_secret() else {
        return invalid_link();
    };
    if !token_matches(secret, &q.e, &q.t) {
        return invalid_link();
    }
    if let Err(err) = email_service.opt_out(&q.e).await {
        tracing::error!(error = %err, "marketing opt-out failed");
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            page(
                "Tente novamente",
                "<h1>Não foi possível concluir</h1><p>Tente novamente em alguns minutos ou escreva para contato@agontrade.io.</p>",
            ),
        )
            .into_response();
    }
    page(
        "Descadastrado",
        "<h1>Pronto, você foi descadastrado</h1><p>Não enviaremos mais e-mails de marketing para este endereço.</p><p style=\"color:#8b9cb3;\">You have been unsubscribed from marketing emails.</p>",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cnpj_check_digits() {
        assert!(is_valid_cnpj("11.222.333/0001-81"));
        assert!(is_valid_cnpj("11222333000181"));
        assert!(!is_valid_cnpj("11.222.333/0001-82"));
        assert!(!is_valid_cnpj("00.000.000/0000-00"));
        assert!(!is_valid_cnpj("123"));
        // Receita Federal's published alphanumeric example.
        assert!(is_valid_cnpj("12.ABC.345/01DE-35"));
        assert!(!is_valid_cnpj("12.ABC.345/01DE-36"));
    }

    #[test]
    fn unsubscribe_token_is_bound_to_the_address() {
        let secret = b"0123456789abcdef0123456789abcdef";
        let token = unsubscribe_token(secret, "Trader@Example.com ");
        assert!(token_matches(secret, "trader@example.com", &token));
        assert!(!token_matches(secret, "other@example.com", &token));
        assert!(!token_matches(b"another-secret-another-secret-xx", "trader@example.com", &token));
        assert!(!token_matches(secret, "trader@example.com", "not-hex"));
    }

    #[test]
    fn footer_goes_before_body_close() {
        let html = "<html><BODY><p>hi</p></Body></html>";
        assert_eq!(
            with_footer(html, "<f/>"),
            "<html><BODY><p>hi</p><f/></Body></html>"
        );
        assert_eq!(with_footer("<p>x</p>", "<f/>"), "<p>x</p><f/>");
    }
}
