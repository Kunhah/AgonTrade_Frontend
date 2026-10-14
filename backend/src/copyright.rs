//! Copyright notices and takedown (Lei 9.610/1998; Marco Civil art. 19 §2 and
//! 21 as a reference for notice-and-takedown).
//!
//! Anyone can file a notice at `/{lang}/copyright` (or `POST
//! /api/copyright/notices`). It gets a protocol number, the claimant gets an
//! acknowledgement and the team gets an alert. An admin then decides:
//!
//! - **remove**: a marketplace strategy named in the notice is unpublished
//!   (`moderation_status = 'removed'`, not public); the author is told why and
//!   how to contest; the claimant is told it was removed. Content elsewhere is
//!   marked removed here and taken down by hand.
//! - **reject**: the claimant is told why.
//! - **restore**: after a valid counter-notice, the strategy goes back to how
//!   it was and both sides are told.
//!
//! Every step is stored on the notice row, which is the record for any later
//! dispute.

use std::{net::SocketAddr, sync::Arc};

use axum::{
    extract::{ConnectInfo, Path},
    http::{HeaderMap, StatusCode},
    Extension, Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::auth::AuthService;
use crate::email_service::{brand_email_document_public, EmailService};

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS copyright_notices (
    id UUID PRIMARY KEY,
    protocol TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    claimant_name TEXT NOT NULL,
    claimant_email TEXT NOT NULL,
    claimant_role TEXT NOT NULL,
    rights_holder TEXT NOT NULL,
    work_description TEXT NOT NULL,
    content_urls TEXT[] NOT NULL,
    details TEXT NOT NULL DEFAULT '',
    good_faith BOOLEAN NOT NULL,
    accurate BOOLEAN NOT NULL,
    signature TEXT NOT NULL,
    submitter_ip TEXT,
    strategy_id UUID,
    status TEXT NOT NULL DEFAULT 'received',
    prev_is_public BOOLEAN,
    decided_at TIMESTAMPTZ,
    decision_note TEXT
)
"#;

pub async fn initialize_schema(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(SCHEMA).execute(pool).await?;
    sqlx::query(
        "CREATE INDEX IF NOT EXISTS copyright_notices_created_idx ON copyright_notices(created_at DESC)",
    )
    .execute(pool)
    .await?;
    Ok(())
}

const MAX_URLS: usize = 10;

fn ops_email() -> String {
    std::env::var("COPYRIGHT_EMAIL")
        .or_else(|_| std::env::var("OPS_EMAIL"))
        .unwrap_or_else(|_| "contato@agontrade.io".to_string())
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn looks_like_email(value: &str) -> bool {
    let value = value.trim();
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    !local.is_empty() && domain.contains('.') && value.len() <= 254 && !value.contains(' ')
}

/// First UUID found in any of the URLs (marketplace links carry the strategy
/// id in the path).
fn strategy_id_in(urls: &[String]) -> Option<Uuid> {
    urls.iter().find_map(|url| {
        url.split(|c: char| !(c.is_ascii_hexdigit() || c == '-'))
            .find_map(|part| Uuid::parse_str(part).ok())
    })
}

fn protocol_for(id: Uuid) -> String {
    format!(
        "DA-{}-{}",
        Utc::now().format("%Y"),
        id.simple().to_string()[..8].to_ascii_uppercase()
    )
}

#[derive(Deserialize)]
pub struct NoticeRequest {
    pub claimant_name: String,
    pub claimant_email: String,
    /// `owner` (the rights holder) or `agent` (acting for one).
    pub claimant_role: String,
    pub rights_holder: String,
    pub work_description: String,
    pub content_urls: Vec<String>,
    #[serde(default)]
    pub details: String,
    pub good_faith: bool,
    pub accurate: bool,
    pub signature: String,
    #[serde(default)]
    pub cf_turnstile_token: Option<String>,
}

struct ValidNotice {
    claimant_name: String,
    claimant_email: String,
    claimant_role: &'static str,
    rights_holder: String,
    work_description: String,
    content_urls: Vec<String>,
    details: String,
    signature: String,
}

fn clip(value: &str, max: usize) -> String {
    value.trim().chars().take(max).collect()
}

fn validate(req: &NoticeRequest) -> Result<ValidNotice, String> {
    let claimant_name = clip(&req.claimant_name, 200);
    let claimant_email = clip(&req.claimant_email, 254).to_ascii_lowercase();
    let rights_holder = clip(&req.rights_holder, 200);
    let work_description = clip(&req.work_description, 4000);
    let details = clip(&req.details, 4000);
    let signature = clip(&req.signature, 200);
    if claimant_name.is_empty() || rights_holder.is_empty() || signature.is_empty() {
        return Err("Name, rights holder and signature are required.".into());
    }
    if !looks_like_email(&claimant_email) {
        return Err("Enter a valid email address.".into());
    }
    let claimant_role = match req.claimant_role.as_str() {
        "owner" => "owner",
        "agent" => "agent",
        _ => return Err("Say whether you are the rights holder or acting for one.".into()),
    };
    if work_description.chars().count() < 20 {
        return Err("Describe the protected work (at least 20 characters).".into());
    }
    let content_urls: Vec<String> = req
        .content_urls
        .iter()
        .map(|u| clip(u, 2000))
        .filter(|u| !u.is_empty())
        .collect();
    if content_urls.is_empty() || content_urls.len() > MAX_URLS {
        return Err(format!("List between 1 and {MAX_URLS} links to the content."));
    }
    if content_urls
        .iter()
        .any(|u| !(u.starts_with("https://") || u.starts_with("http://")))
    {
        return Err("Each link must start with https://".into());
    }
    if !req.good_faith || !req.accurate {
        return Err("Both statements are required.".into());
    }
    Ok(ValidNotice {
        claimant_name,
        claimant_email,
        claimant_role,
        rights_holder,
        work_description,
        content_urls,
        details,
        signature,
    })
}

fn notice_summary_html(protocol: &str, n: &ValidNotice) -> String {
    let urls = n
        .content_urls
        .iter()
        .map(|u| format!("<li>{}</li>", escape(u)))
        .collect::<String>();
    format!(
        r#"<p>Protocolo: <span class="highlight">{protocol}</span></p>
<p>Titular: {holder}<br>Notificante: {name} ({role}) &lt;{email}&gt;</p>
<p>Obra: {work}</p>
<ul class="list">{urls}</ul>
<p>{details}</p>
<p class="subtle">Assinatura: {signature}</p>"#,
        protocol = escape(protocol),
        holder = escape(&n.rights_holder),
        name = escape(&n.claimant_name),
        role = n.claimant_role,
        email = escape(&n.claimant_email),
        work = escape(&n.work_description),
        details = escape(&n.details),
        signature = escape(&n.signature),
    )
}

fn client_ip(headers: &HeaderMap, addr: SocketAddr) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| addr.ip().to_string())
}

/// `POST /api/copyright/notices`
pub async fn submit_notice(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(req): Json<NoticeRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let ip = client_ip(&headers, addr);
    crate::turnstile::verify(req.cf_turnstile_token.as_deref(), Some(&ip))
        .await
        .map_err(|m| (StatusCode::BAD_REQUEST, m))?;
    let notice = validate(&req).map_err(|m| (StatusCode::BAD_REQUEST, m))?;
    let id = Uuid::new_v4();
    let protocol = protocol_for(id);
    let pool = auth_service.pool();
    let strategy_id = match strategy_id_in(&notice.content_urls) {
        Some(candidate) => sqlx::query("SELECT id FROM marketplace_strategies WHERE id = $1")
            .bind(candidate)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()
            .map(|_| candidate),
        None => None,
    };
    sqlx::query(
        r#"
        INSERT INTO copyright_notices (
            id, protocol, claimant_name, claimant_email, claimant_role, rights_holder,
            work_description, content_urls, details, good_faith, accurate, signature,
            submitter_ip, strategy_id
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, TRUE, TRUE, $10, $11, $12)
        "#,
    )
    .bind(id)
    .bind(&protocol)
    .bind(&notice.claimant_name)
    .bind(&notice.claimant_email)
    .bind(notice.claimant_role)
    .bind(&notice.rights_holder)
    .bind(&notice.work_description)
    .bind(&notice.content_urls)
    .bind(&notice.details)
    .bind(&notice.signature)
    .bind(&ip)
    .bind(strategy_id)
    .execute(pool)
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "copyright notice not stored");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not register the notice. Please email contato@agontrade.io.".to_string(),
        )
    })?;

    let summary = notice_summary_html(&protocol, &notice);
    let ops = brand_email_document_public(
        "Nova notificação de direitos autorais",
        &format!(
            r#"<div class="hero"><h1>Notificação de direitos autorais</h1>{summary}<p>Conteúdo do marketplace identificado: {found}</p><p>Decida em até 48 horas pelo painel admin.</p></div>"#,
            found = if strategy_id.is_some() { "sim" } else { "não (remoção manual)" },
        ),
    );
    if let Err(err) = email_service
        .send_account_notice(&ops_email(), &format!("[Direitos autorais] {protocol}"), &ops)
        .await
    {
        tracing::error!(protocol = %protocol, error = %err, "copyright ops alert failed");
    }
    let ack = brand_email_document_public(
        "Recebemos sua notificação",
        &format!(
            r#"<div class="hero"><h1>Recebemos sua notificação</h1><p>Vamos analisar e responder em até 5 dias úteis. Guarde o protocolo abaixo.</p>{summary}<p class="subtle">We received your copyright notice and will reply within 5 business days.</p></div>"#
        ),
    );
    if let Err(err) = email_service
        .send_account_notice(&notice.claimant_email, &format!("Protocolo {protocol}"), &ack)
        .await
    {
        tracing::warn!(protocol = %protocol, error = %err, "copyright acknowledgement failed");
    }
    tracing::info!(protocol = %protocol, strategy = ?strategy_id, "copyright notice received");
    Ok(Json(serde_json::json!({ "protocol": protocol })))
}

#[derive(Serialize)]
pub struct NoticeRow {
    id: Uuid,
    protocol: String,
    created_at: DateTime<Utc>,
    claimant_name: String,
    claimant_email: String,
    claimant_role: String,
    rights_holder: String,
    work_description: String,
    content_urls: Vec<String>,
    details: String,
    signature: String,
    strategy_id: Option<Uuid>,
    status: String,
    decided_at: Option<DateTime<Utc>>,
    decision_note: Option<String>,
}

/// `GET {admin}/copyright/notices`
pub async fn admin_list(
    Extension(auth_service): Extension<Arc<AuthService>>,
) -> Result<Json<Vec<NoticeRow>>, StatusCode> {
    let rows = sqlx::query(
        r#"
        SELECT id, protocol, created_at, claimant_name, claimant_email, claimant_role,
               rights_holder, work_description, content_urls, details, signature,
               strategy_id, status, decided_at, decision_note
        FROM copyright_notices ORDER BY created_at DESC LIMIT 200
        "#,
    )
    .fetch_all(auth_service.pool())
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(
        rows.into_iter()
            .map(|r| NoticeRow {
                id: r.get("id"),
                protocol: r.get("protocol"),
                created_at: r.get("created_at"),
                claimant_name: r.get("claimant_name"),
                claimant_email: r.get("claimant_email"),
                claimant_role: r.get("claimant_role"),
                rights_holder: r.get("rights_holder"),
                work_description: r.get("work_description"),
                content_urls: r.get("content_urls"),
                details: r.get("details"),
                signature: r.get("signature"),
                strategy_id: r.get("strategy_id"),
                status: r.get("status"),
                decided_at: r.get("decided_at"),
                decision_note: r.get("decision_note"),
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct Decision {
    /// `remove`, `reject` or `restore`.
    pub action: String,
    /// Reason, sent to the people involved.
    #[serde(default)]
    pub note: String,
}

/// `POST {admin}/copyright/notices/{id}/decision`
pub async fn admin_decide(
    Extension(auth_service): Extension<Arc<AuthService>>,
    Extension(email_service): Extension<Arc<EmailService>>,
    Path(id): Path<Uuid>,
    Json(decision): Json<Decision>,
) -> Result<StatusCode, (StatusCode, String)> {
    let pool = auth_service.pool();
    let db_err = |e: sqlx::Error| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string());
    let row = sqlx::query(
        "SELECT protocol, claimant_email, status, strategy_id, prev_is_public, work_description FROM copyright_notices WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(db_err)?
    .ok_or((StatusCode::NOT_FOUND, "notice not found".to_string()))?;
    let protocol: String = row.get("protocol");
    let claimant_email: String = row.get("claimant_email");
    let status: String = row.get("status");
    let strategy_id: Option<Uuid> = row.get("strategy_id");
    let prev_is_public: Option<bool> = row.get("prev_is_public");
    let work: String = row.get("work_description");
    let note = clip(&decision.note, 2000);

    let mut tx = pool.begin().await.map_err(db_err)?;
    let (new_status, author_notice, claimant_notice) = match (decision.action.as_str(), status.as_str()) {
        ("remove", "received" | "rejected" | "restored") => {
            let mut prev = None;
            if let Some(sid) = strategy_id {
                prev = sqlx::query(
                    "SELECT is_public FROM marketplace_strategies WHERE id = $1 FOR UPDATE",
                )
                .bind(sid)
                .fetch_optional(&mut *tx)
                .await
                .map_err(db_err)?
                .map(|r| r.get::<bool, _>("is_public"));
                sqlx::query(
                    "UPDATE marketplace_strategies SET moderation_status = 'removed', is_public = FALSE, updated_at = NOW() WHERE id = $1",
                )
                .bind(sid)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            }
            sqlx::query("UPDATE copyright_notices SET prev_is_public = $2 WHERE id = $1")
                .bind(id)
                .bind(prev)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            (
                "removed",
                Some(format!(
                    "<p>Sua estratégia foi retirada do marketplace após uma notificação de direitos autorais (protocolo <span class=\"highlight\">{p}</span>).</p><p>Obra reclamada: {w}</p><p>{n}</p><p>Se você tem os direitos sobre esse conteúdo, responda a este e-mail ou escreva para {ops} com uma contranotificação: seu nome completo, o protocolo, por que o conteúdo é seu ou licenciado, e uma declaração de que as informações são verdadeiras. Analisamos em até 5 dias úteis e podemos restaurar o conteúdo.</p>",
                    p = escape(&protocol), w = escape(&work), n = escape(&note), ops = escape(&ops_email()),
                )),
                format!("<p>O conteúdo indicado na notificação <span class=\"highlight\">{}</span> foi removido.</p><p>{}</p>", escape(&protocol), escape(&note)),
            )
        }
        ("reject", "received") => (
            "rejected",
            None,
            format!("<p>Analisamos a notificação <span class=\"highlight\">{}</span> e não removemos o conteúdo.</p><p>Motivo: {}</p><p>Você pode enviar novas informações respondendo a este e-mail.</p>", escape(&protocol), escape(&note)),
        ),
        ("restore", "removed") => {
            if let Some(sid) = strategy_id {
                sqlx::query(
                    "UPDATE marketplace_strategies SET moderation_status = 'active', is_public = $2, updated_at = NOW() WHERE id = $1",
                )
                .bind(sid)
                .bind(prev_is_public.unwrap_or(true))
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
            }
            (
                "restored",
                Some(format!("<p>Sua estratégia voltou ao marketplace após a contranotificação ao protocolo <span class=\"highlight\">{}</span>.</p><p>{}</p>", escape(&protocol), escape(&note))),
                format!("<p>O conteúdo da notificação <span class=\"highlight\">{}</span> foi restaurado após uma contranotificação do autor.</p><p>{}</p><p>Se discordar, a disputa segue entre as partes, inclusive pela via judicial.</p>", escape(&protocol), escape(&note)),
            )
        }
        (action, current) => {
            return Err((
                StatusCode::CONFLICT,
                format!("cannot {action} a notice that is {current}"),
            ))
        }
    };
    sqlx::query(
        "UPDATE copyright_notices SET status = $2, decided_at = NOW(), decision_note = $3 WHERE id = $1",
    )
    .bind(id)
    .bind(new_status)
    .bind(&note)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;

    let subject = format!("Notificação de direitos autorais {protocol}");
    let wrap = |body: &str| {
        brand_email_document_public(
            &subject,
            &format!(r#"<div class="hero"><h1>Direitos autorais</h1>{body}</div>"#),
        )
    };
    if let Err(err) = email_service
        .send_account_notice(&claimant_email, &subject, &wrap(&claimant_notice))
        .await
    {
        tracing::warn!(protocol = %protocol, error = %err, "copyright claimant email failed");
    }
    if let (Some(body), Some(sid)) = (author_notice, strategy_id) {
        let author_email: Option<String> = sqlx::query(
            "SELECT u.email FROM marketplace_strategies s JOIN users u ON u.id = s.author_id WHERE s.id = $1",
        )
        .bind(sid)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .and_then(|r| r.get("email"));
        if let Some(author_email) = author_email {
            if let Err(err) = email_service
                .send_account_notice(&author_email, &subject, &wrap(&body))
                .await
            {
                tracing::warn!(protocol = %protocol, error = %err, "copyright author email failed");
            }
        }
    }
    tracing::info!(protocol = %protocol, status = new_status, "copyright notice decided");
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> NoticeRequest {
        NoticeRequest {
            claimant_name: "Ana Souza".into(),
            claimant_email: "ana@example.com".into(),
            claimant_role: "owner".into(),
            rights_holder: "Ana Souza".into(),
            work_description: "Meu curso de estratégias publicado em 2025".into(),
            content_urls: vec!["https://agontrade.io/pt-br/marketplace/1b4e28ba-2fa1-11d2-883f-0016d3cca427".into()],
            details: String::new(),
            good_faith: true,
            accurate: true,
            signature: "Ana Souza".into(),
            cf_turnstile_token: None,
        }
    }

    #[test]
    fn valid_notice_passes() {
        assert!(validate(&request()).is_ok());
    }

    #[test]
    fn statements_and_links_are_required() {
        let mut r = request();
        r.good_faith = false;
        assert!(validate(&r).is_err());
        let mut r = request();
        r.content_urls = vec!["ftp://x".into()];
        assert!(validate(&r).is_err());
        let mut r = request();
        r.claimant_role = "someone".into();
        assert!(validate(&r).is_err());
    }

    #[test]
    fn finds_strategy_id_in_url() {
        let r = request();
        assert_eq!(
            strategy_id_in(&r.content_urls),
            Uuid::parse_str("1b4e28ba-2fa1-11d2-883f-0016d3cca427").ok()
        );
        assert_eq!(strategy_id_in(&["https://agontrade.io/blog/x".into()]), None);
    }
}
