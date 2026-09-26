use axum::{
    extract::{ConnectInfo, Json},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    Extension,
};
use chrono::{DateTime, Utc};
use scylla::client::session::Session;
use scylla::client::session_builder::SessionBuilder;
use scylla::errors::NewSessionError;
use scylla::statement::{Consistency, Statement};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::{env, sync::Arc};
use thiserror::Error;
use uuid::Uuid;

use crate::email_service::EmailService;

const LEAD_CONSISTENCY: Consistency = Consistency::Quorum;

#[derive(Debug, Error)]
pub enum LeadError {
    #[error("validation: {0}")]
    Validation(String),
    #[error("database: {0}")]
    Database(String),
}

#[derive(Clone)]
pub struct BusinessLeadsService {
    session: Option<Arc<Session>>,
    email: Arc<EmailService>,
    ops_email: String,
}

#[derive(Debug, Deserialize)]
pub struct BusinessRequestPayload {
    pub org_name: String,
    #[serde(default)]
    pub contact_name: String,
    pub contact_email: String,
    #[serde(default)]
    pub contact_role: String,
    #[serde(default)]
    pub deployment: String,
    #[serde(default)]
    pub use_case: String,
    #[serde(default)]
    pub timeline: String,
    #[serde(default)]
    pub scale: String,
    #[serde(default)]
    pub volume_estimate: String,
    #[serde(default)]
    pub website: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub cf_turnstile_token: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BusinessRequestResponse {
    pub success: bool,
    pub message: String,
    pub lead_id: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BusinessLeadRecord {
    pub id: Uuid,
    pub org_name: String,
    pub contact_name: String,
    pub contact_email: String,
    pub contact_role: String,
    pub deployment: String,
    pub use_case: String,
    pub timeline: String,
    pub scale: String,
    pub volume_estimate: String,
    pub website: String,
    pub notes: String,
    pub created_at: DateTime<Utc>,
}

impl BusinessLeadsService {
    pub async fn new_from_env(email: Arc<EmailService>) -> Result<Self, LeadError> {
        dotenvy::dotenv().ok();

        let contact_points =
            env::var("CASSANDRA_CONTACT_POINTS").unwrap_or_else(|_| "127.0.0.1:9042".to_string());
        let keyspace =
            env::var("CASSANDRA_KEYSPACE").unwrap_or_else(|_| "epochalquant_auth".to_string());
        let ops_email = env::var("BUSINESS_LEADS_EMAIL")
            .or_else(|_| env::var("OPS_EMAIL"))
            .unwrap_or_else(|_| "sales@epochalquant.cloud".to_string());

        let session = match build_session(&contact_points, &keyspace).await {
            Ok(s) => {
                tracing::info!("BusinessLeadsService initialized with Cassandra");
                Some(Arc::new(s))
            }
            Err(e) => {
                tracing::warn!(
                    "BusinessLeadsService: Cassandra unavailable ({}); leads will email-only",
                    e
                );
                None
            }
        };

        Ok(Self {
            session,
            email,
            ops_email,
        })
    }

    pub async fn submit_request(
        &self,
        payload: BusinessRequestPayload,
    ) -> Result<BusinessRequestResponse, LeadError> {
        let org_name = payload.org_name.trim().to_string();
        let contact_email = payload.contact_email.trim().to_lowercase();
        if org_name.is_empty() || org_name.len() > 200 {
            return Err(LeadError::Validation(
                "organization name is required (max 200 chars)".into(),
            ));
        }
        if !is_valid_email(&contact_email) {
            return Err(LeadError::Validation("valid contact email required".into()));
        }
        if payload.notes.len() > 4000 {
            return Err(LeadError::Validation(
                "notes too long (max 4000 chars)".into(),
            ));
        }

        let id = Uuid::new_v4();
        let now = Utc::now();

        let record = BusinessLeadRecord {
            id,
            org_name,
            contact_name: payload.contact_name.trim().to_string(),
            contact_email,
            contact_role: payload.contact_role.trim().to_string(),
            deployment: payload.deployment.trim().to_string(),
            use_case: payload.use_case.trim().to_string(),
            timeline: payload.timeline.trim().to_string(),
            scale: payload.scale.trim().to_string(),
            volume_estimate: payload.volume_estimate.trim().to_string(),
            website: payload.website.trim().to_string(),
            notes: payload.notes.trim().to_string(),
            created_at: now,
        };

        if let Some(session) = self.session.as_ref() {
            let mut insert = Statement::new(
                "INSERT INTO business_leads (id, org_name, contact_name, contact_email, contact_role, deployment, use_case, timeline, scale, volume_estimate, website, notes, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            );
            insert.set_consistency(LEAD_CONSISTENCY);
            session
                .query_unpaged(
                    insert,
                    (
                        record.id,
                        record.org_name.as_str(),
                        record.contact_name.as_str(),
                        record.contact_email.as_str(),
                        record.contact_role.as_str(),
                        record.deployment.as_str(),
                        record.use_case.as_str(),
                        record.timeline.as_str(),
                        record.scale.as_str(),
                        record.volume_estimate.as_str(),
                        record.website.as_str(),
                        record.notes.as_str(),
                        record.created_at,
                    ),
                )
                .await
                .map_err(|e| LeadError::Database(e.to_string()))?;

            let mut insert_index = Statement::new(
                "INSERT INTO business_leads_by_created (bucket, created_at, id) VALUES (?, ?, ?)",
            );
            insert_index.set_consistency(LEAD_CONSISTENCY);
            let _ = session
                .query_unpaged(insert_index, ("all", record.created_at, record.id))
                .await;
        } else {
            tracing::warn!(
                lead_id = %record.id,
                org = %record.org_name,
                "business lead persisted only via email (no Cassandra)"
            );
        }

        let ops_html = ops_alert_html(&record);
        if let Err(e) = self
            .email
            .send_internal_email(
                &self.ops_email,
                &format!(
                    "[B2B lead] {} — {}",
                    truncate(&record.org_name, 60),
                    truncate(&record.contact_email, 80)
                ),
                &ops_html,
            )
            .await
        {
            tracing::error!(
                lead_id = %record.id,
                error = %e,
                "failed to send ops alert for business lead"
            );
        }

        let ack_html = autoresponder_html(&record);
        if let Err(e) = self
            .email
            .send_internal_email(
                &record.contact_email,
                "We received your EpochalQuant enterprise request",
                &ack_html,
            )
            .await
        {
            tracing::warn!(
                lead_id = %record.id,
                error = %e,
                "failed to send autoresponder for business lead"
            );
        }

        Ok(BusinessRequestResponse {
            success: true,
            message: "Thanks! Our team will reach out within one business day.".into(),
            lead_id: record.id.to_string(),
        })
    }

    pub async fn list_recent(&self, limit: i32) -> Result<Vec<BusinessLeadRecord>, LeadError> {
        let session = self
            .session
            .as_ref()
            .ok_or_else(|| LeadError::Database("Cassandra unavailable".into()))?;

        let mut q = Statement::new(
            "SELECT id, created_at FROM business_leads_by_created WHERE bucket = ? LIMIT ?",
        );
        q.set_consistency(LEAD_CONSISTENCY);
        let result = session
            .query_unpaged(q, ("all", limit))
            .await
            .map_err(|e| LeadError::Database(e.to_string()))?;

        let rows = result
            .into_rows_result()
            .map_err(|e| LeadError::Database(e.to_string()))?;
        let mut ids: Vec<Uuid> = Vec::new();
        for row in rows
            .rows::<(Uuid, DateTime<Utc>)>()
            .map_err(|e| LeadError::Database(e.to_string()))?
        {
            let (id, _) = row.map_err(|e| LeadError::Database(e.to_string()))?;
            ids.push(id);
        }

        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            let mut detail = Statement::new(
                "SELECT id, org_name, contact_name, contact_email, contact_role, deployment, use_case, timeline, scale, volume_estimate, website, notes, created_at \
                 FROM business_leads WHERE id = ?",
            );
            detail.set_consistency(LEAD_CONSISTENCY);
            let detail_result = session
                .query_unpaged(detail, (id,))
                .await
                .map_err(|e| LeadError::Database(e.to_string()))?;
            let detail_rows = detail_result
                .into_rows_result()
                .map_err(|e| LeadError::Database(e.to_string()))?;
            type Row = (
                Uuid,
                String,
                String,
                String,
                String,
                String,
                String,
                String,
                String,
                String,
                String,
                String,
                DateTime<Utc>,
            );
            for row in detail_rows
                .rows::<Row>()
                .map_err(|e| LeadError::Database(e.to_string()))?
            {
                let (
                    id,
                    org_name,
                    contact_name,
                    contact_email,
                    contact_role,
                    deployment,
                    use_case,
                    timeline,
                    scale,
                    volume_estimate,
                    website,
                    notes,
                    created_at,
                ) = row.map_err(|e| LeadError::Database(e.to_string()))?;
                out.push(BusinessLeadRecord {
                    id,
                    org_name,
                    contact_name,
                    contact_email,
                    contact_role,
                    deployment,
                    use_case,
                    timeline,
                    scale,
                    volume_estimate,
                    website,
                    notes,
                    created_at,
                });
            }
        }
        Ok(out)
    }
}

pub async fn submit_business_request(
    Extension(service): Extension<Arc<BusinessLeadsService>>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(payload): Json<BusinessRequestPayload>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let client_ip = headers
        .get("x-forwarded-for")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| addr.ip().to_string());
    if let Err(message) =
        crate::turnstile::verify(payload.cf_turnstile_token.as_deref(), Some(&client_ip)).await
    {
        return Err((StatusCode::BAD_REQUEST, message));
    }
    match service.submit_request(payload).await {
        Ok(resp) => Ok(Json(resp)),
        Err(LeadError::Validation(msg)) => Err((StatusCode::BAD_REQUEST, msg)),
        Err(LeadError::Database(msg)) => {
            tracing::error!(error = %msg, "business lead db error");
            Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()))
        }
    }
}

pub async fn list_business_leads_admin(
    Extension(service): Extension<Arc<BusinessLeadsService>>,
) -> Result<Json<Vec<BusinessLeadRecord>>, (StatusCode, String)> {
    match service.list_recent(200).await {
        Ok(items) => Ok(Json(items)),
        Err(e) => {
            tracing::error!(error = %e, "list business leads failed");
            Err((StatusCode::INTERNAL_SERVER_ERROR, "internal error".into()))
        }
    }
}

fn is_valid_email(email: &str) -> bool {
    if email.is_empty() || email.len() > 254 {
        return false;
    }
    let parts: Vec<&str> = email.splitn(2, '@').collect();
    if parts.len() != 2 {
        return false;
    }
    let local = parts[0];
    let domain = parts[1];
    !local.is_empty()
        && local.len() <= 64
        && !domain.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let mut out: String = s.chars().take(n).collect();
    out.push('…');
    out
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\n', "<br>")
}

fn row(label: &str, value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    format!(
        "<p><strong>{}:</strong> {}</p>",
        html_escape(label),
        html_escape(value)
    )
}

fn ops_alert_html(record: &BusinessLeadRecord) -> String {
    let body = format!(
        r#"<div class="hero">
  <h1>New B2B request</h1>
  <p>A new enterprise / white-label inquiry just came in.</p>
  {org}
  {contact}
  {email}
  {role}
  {website}
  {deploy}
  {use_case}
  {timeline}
  {scale}
  {volume}
  {notes}
  <p class="subtle">Lead id: {id} · {created}</p>
</div>"#,
        org = row("Organization", &record.org_name),
        contact = row("Contact", &record.contact_name),
        email = row("Email", &record.contact_email),
        role = row("Role", &record.contact_role),
        website = row("Website", &record.website),
        deploy = row("Deployment", &record.deployment),
        use_case = row("Use case", &record.use_case),
        timeline = row("Timeline", &record.timeline),
        scale = row("Scale", &record.scale),
        volume = row("Monthly volume", &record.volume_estimate),
        notes = row("Notes", &record.notes),
        id = record.id,
        created = record.created_at,
    );
    crate::email_service::brand_email_document_public("New B2B request", &body)
}

fn autoresponder_html(record: &BusinessLeadRecord) -> String {
    let name = if record.contact_name.is_empty() {
        "there".to_string()
    } else {
        record.contact_name.clone()
    };
    let body = format!(
        r#"<div class="hero">
  <h1>We received your enterprise request</h1>
  <p>Hi {name},</p>
  <p>Thanks for reaching out about EpochalQuant. We have received your request for <strong>{org}</strong> and our team will respond within one business day.</p>
  <p>In the meantime, here is what to expect next:</p>
  <ul class="list">
    <li><strong>Discovery call (30 min):</strong> we map your strategy, exchanges, compliance posture and target users.</li>
    <li><strong>Architecture proposal:</strong> SaaS, dedicated, or on-prem — with risk policies and SLAs scoped to your business.</li>
    <li><strong>Pilot deployment:</strong> typically 2–4 weeks from kickoff to a branded, audit-ready environment.</li>
  </ul>
  <p>If you need anything urgently, reply to this email and a human will pick it up.</p>
  <p class="subtle">Reference: {id}</p>
</div>"#,
        name = html_escape(&name),
        org = html_escape(&record.org_name),
        id = record.id,
    );
    crate::email_service::brand_email_document_public(
        "We received your EpochalQuant enterprise request",
        &body,
    )
}

async fn build_session(contact_points: &str, keyspace: &str) -> Result<Session, NewSessionError> {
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
    session.use_keyspace(keyspace, true).await.ok();

    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS business_leads (\
             id uuid PRIMARY KEY, \
             org_name text, contact_name text, contact_email text, contact_role text, \
             deployment text, use_case text, timeline text, scale text, \
             volume_estimate text, website text, notes text, created_at timestamp)",
            &[],
        )
        .await;
    let _ = session
        .query_unpaged(
            "CREATE TABLE IF NOT EXISTS business_leads_by_created (\
             bucket text, created_at timestamp, id uuid, \
             PRIMARY KEY (bucket, created_at, id)) \
             WITH CLUSTERING ORDER BY (created_at DESC, id ASC)",
            &[],
        )
        .await;

    Ok(session)
}
