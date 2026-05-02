use chrono::{DateTime, Utc};
use scylla::client::session::Session;
use scylla::statement::{Consistency, Statement};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct CassandraDiagnosticsReport {
    pub enabled: bool,
    pub reason: Option<String>,
    pub generated_at: DateTime<Utc>,
    pub keyspace: String,
    pub consistency: String,
    pub cluster_name: Option<String>,
    pub data_center: Option<String>,
    pub rack: Option<String>,
    pub release_version: Option<String>,
    pub node_count: usize,
    pub table_count: usize,
    pub tables: Vec<String>,
}

pub async fn fetch_diagnostics(
    session: &Session,
    keyspace: &str,
    consistency: Consistency,
) -> Result<CassandraDiagnosticsReport, String> {
    let mut local_query = Statement::new(
        "SELECT cluster_name, data_center, rack, release_version FROM system.local WHERE key = 'local'",
    );
    local_query.set_consistency(consistency);
    let local = session
        .query_unpaged(local_query, ())
        .await
        .map_err(|e| e.to_string())?;

    let mut cluster_name = None;
    let mut data_center = None;
    let mut rack = None;
    let mut release_version = None;

    let local_rows = local.into_rows_result().map_err(|e| e.to_string())?;
    let mut local_iter = local_rows
        .rows::<(
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        )>()
        .map_err(|e| e.to_string())?;
    if let Some(row) = local_iter.next().transpose().map_err(|e| e.to_string())? {
        (cluster_name, data_center, rack, release_version) = row;
    }

    let mut peers_query = Statement::new("SELECT peer FROM system.peers");
    peers_query.set_consistency(consistency);
    let peers = session
        .query_unpaged(peers_query, ())
        .await
        .map_err(|e| e.to_string())?;
    let peers_rows = peers.into_rows_result().map_err(|e| e.to_string())?;
    let node_count = 1 + peers_rows.rows_num();

    let mut tables_query =
        Statement::new("SELECT table_name FROM system_schema.tables WHERE keyspace_name = ?");
    tables_query.set_consistency(consistency);
    let tables = session
        .query_unpaged(tables_query, (keyspace,))
        .await
        .map_err(|e| e.to_string())?;
    let tables_rows = tables.into_rows_result().map_err(|e| e.to_string())?;
    let mut tables_iter = tables_rows.rows::<(String,)>().map_err(|e| e.to_string())?;
    let mut table_names = Vec::new();
    while let Some((table_name,)) = tables_iter.next().transpose().map_err(|e| e.to_string())? {
        table_names.push(table_name);
    }
    table_names.sort();

    Ok(CassandraDiagnosticsReport {
        enabled: true,
        reason: None,
        generated_at: Utc::now(),
        keyspace: keyspace.to_string(),
        consistency: format!("{consistency:?}"),
        cluster_name,
        data_center,
        rack,
        release_version,
        node_count,
        table_count: table_names.len(),
        tables: table_names,
    })
}
