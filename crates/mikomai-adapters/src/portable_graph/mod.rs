//! Portable, local-first network graph adapter.
//!
//! This preserves the desktop graph's SurrealDB schema and query semantics
//! while taking an explicit database path instead of a Tauri `AppHandle`.
//! Existing databases can therefore be opened in place by a native host, and
//! observations collected by Swift or another adapter can be ingested here.

mod documents;
mod ingest;
mod mib;
mod query;
mod rag;
#[cfg(test)]
mod tests;
mod types;

pub use types::*;

use crate::router_schema::ROUTER_SCHEMA_SQL;
use chrono::Utc;
use mikomai_core::graph_identity::record_key;
use serde_json::{json, Value};
use std::path::Path;
use surrealdb::{
    engine::local::{Db, RocksDb},
    Surreal,
};

#[cfg(unix)]
use crate::store_broker::BrokerClient as GraphRemote;
#[cfg(not(unix))]
type GraphRemote = std::path::PathBuf;
#[cfg(unix)]
use crate::store_broker::BrokerServer as GraphBrokerGuard;
#[cfg(not(unix))]
type GraphBrokerGuard = ();

/// Keeps shutdown exclusion alive until the owning runtime and DB have ended.
#[derive(Clone)]
pub struct StoreShutdownLease {
    _file: std::sync::Arc<std::fs::File>,
}

#[derive(Clone)]
pub struct PortableGraph {
    pub(super) db: Surreal<Db>,
    pub(super) remote: Option<std::sync::Arc<GraphRemote>>,
    pub(super) broker: Option<std::sync::Arc<GraphBrokerGuard>>,
    pub(super) owner_lease: Option<StoreShutdownLease>,
    pub(super) operations_lock: std::sync::Arc<tokio::sync::Mutex<()>>,
    pub(super) documents_lock: std::sync::Arc<tokio::sync::Mutex<()>>,
}

impl PortableGraph {
    pub fn shutdown_lease(&self) -> Option<StoreShutdownLease> {
        #[cfg(unix)]
        if let Some(client) = &self.remote {
            return client.shutdown_lease();
        }
        self.owner_lease.clone()
    }
    #[cfg(unix)]
    pub(crate) fn is_remote(&self) -> bool {
        self.remote.is_some()
    }
    /// Open the same `mikomai/network_graph` database used by the retired
    /// desktop runtime. Pass the existing `app_data_dir/surrealdb` path to
    /// reuse its observations; a new directory creates a fresh graph.
    pub async fn initialize_at(path: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(path)
            .map_err(|e| format!("Failed to create SurrealDB directory: {e}"))?;
        #[cfg_attr(not(unix), allow(unused_mut, unused_variables))]
        let mut attempt = 0;
        let (db, owner_lease) = loop {
            #[cfg(unix)]
            let lease = {
                use fs2::FileExt;
                use std::os::unix::fs::OpenOptionsExt;
                let file = std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create(true)
                    .truncate(false)
                    .mode(0o600)
                    .open(path.join("mikomai-owner.lock"))
                    .map_err(|e| e.to_string())?;
                match file.try_lock_exclusive() {
                    Ok(()) => Some(StoreShutdownLease {
                        _file: std::sync::Arc::new(file),
                    }),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => None,
                    Err(error) => {
                        return Err(format!("cannot acquire canonical store owner: {error}"))
                    }
                }
            };
            #[cfg(not(unix))]
            let lease: Option<StoreShutdownLease> = None;
            #[cfg(unix)]
            if lease.is_none() {
                let socket = crate::store_broker::socket_path(path)?;
                if crate::store_broker::call::<Value>(&socket, "ping", json!({}))
                    .await
                    .is_ok()
                {
                    return Ok(Self {
                        db: Surreal::init(),
                        remote: Some(std::sync::Arc::new(GraphRemote::new(
                            path.canonicalize().map_err(|e| e.to_string())?,
                            socket,
                        ))),
                        broker: None,
                        owner_lease: None,
                        operations_lock: Default::default(),
                        documents_lock: Default::default(),
                    });
                }
                if attempt >= 120 {
                    return Err("canonical store owner is still shutting down".into());
                }
                attempt += 1;
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                continue;
            }
            match Surreal::new::<RocksDb>(path).await {
                Ok(db) => break (db, lease),
                Err(error) => {
                    #[cfg(unix)]
                    if error.to_string().to_ascii_lowercase().contains("lock") && attempt < 120 {
                        let socket = crate::store_broker::socket_path(path)?;
                        if crate::store_broker::call::<Value>(&socket, "ping", json!({}))
                            .await
                            .is_ok()
                        {
                            return Ok(Self {
                                db: Surreal::init(),
                                remote: Some(std::sync::Arc::new(GraphRemote::new(
                                    path.canonicalize().map_err(|e| e.to_string())?,
                                    socket,
                                ))),
                                broker: None,
                                owner_lease: None,
                                operations_lock: Default::default(),
                                documents_lock: Default::default(),
                            });
                        }
                        attempt += 1;
                        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                        continue;
                    }
                    return Err(format!("Failed to open canonical SurrealDB: {error}"));
                }
            }
        };
        db.use_ns("mikomai")
            .use_db("network_graph")
            .await
            .map_err(|e| format!("Failed to select SurrealDB namespace: {e}"))?;
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut state = Self {
            db,
            remote: None,
            broker: None,
            owner_lease,
            operations_lock: Default::default(),
            documents_lock: Default::default(),
        };
        state.define_schema().await?;
        // Only the process that owns the RocksDB lock performs crash recovery.
        if let Some(mut plans) = state.load_app_document("operations").await? {
            let mut changed = false;
            for plan in plans
                .as_object_mut()
                .ok_or("invalid operation store")?
                .values_mut()
            {
                if plan["status"] == "executing" {
                    plan["status"] = json!("unknown");
                    changed = true;
                }
            }
            if changed {
                state.commit_operation_state(&plans).await?;
            }
        }
        #[cfg(unix)]
        {
            state.broker = Some(crate::store_broker::serve(path, state.clone())?);
        }
        Ok(state)
    }

    async fn define_schema(&self) -> Result<(), String> {
        self.db.query(r#"
DEFINE TABLE IF NOT EXISTS device SCHEMALESS; DEFINE TABLE IF NOT EXISTS interface SCHEMALESS; DEFINE TABLE IF NOT EXISTS ip_address SCHEMALESS;
DEFINE TABLE IF NOT EXISTS subnet SCHEMALESS; DEFINE TABLE IF NOT EXISTS vlan SCHEMALESS; DEFINE TABLE IF NOT EXISTS route SCHEMALESS;
DEFINE TABLE IF NOT EXISTS bgp SCHEMALESS; DEFINE TABLE IF NOT EXISTS vrf SCHEMALESS; DEFINE TABLE IF NOT EXISTS acl SCHEMALESS;
DEFINE TABLE IF NOT EXISTS ntp_server SCHEMALESS; DEFINE TABLE IF NOT EXISTS ntp_status SCHEMALESS; DEFINE TABLE IF NOT EXISTS graph_edge SCHEMALESS;
DEFINE TABLE IF NOT EXISTS observation SCHEMALESS; DEFINE TABLE IF NOT EXISTS config_snapshot SCHEMALESS; DEFINE TABLE IF NOT EXISTS config_change SCHEMALESS;
DEFINE TABLE IF NOT EXISTS conflict SCHEMALESS; DEFINE TABLE IF NOT EXISTS rag_chunk SCHEMALESS;
DEFINE TABLE IF NOT EXISTS tasks SCHEMALESS; DEFINE TABLE IF NOT EXISTS operations SCHEMALESS; DEFINE TABLE IF NOT EXISTS approvals SCHEMALESS; DEFINE TABLE IF NOT EXISTS scheduled_tasks SCHEMALESS; DEFINE TABLE IF NOT EXISTS audit SCHEMALESS; DEFINE TABLE IF NOT EXISTS claims SCHEMALESS;
DEFINE TABLE IF NOT EXISTS settings SCHEMALESS; DEFINE TABLE IF NOT EXISTS sessions SCHEMALESS; DEFINE TABLE IF NOT EXISTS connections SCHEMALESS;
DEFINE TABLE IF NOT EXISTS mib_module SCHEMALESS; DEFINE TABLE IF NOT EXISTS mib_object SCHEMALESS;
DEFINE INDEX IF NOT EXISTS mib_object_oid ON TABLE mib_object FIELDS oid;
DEFINE INDEX IF NOT EXISTS mib_object_symbol ON TABLE mib_object FIELDS symbol;
DEFINE INDEX IF NOT EXISTS mib_object_module ON TABLE mib_object FIELDS module;
DEFINE ANALYZER IF NOT EXISTS rag_text TOKENIZERS class, punct FILTERS lowercase;
DEFINE INDEX IF NOT EXISTS device_key ON TABLE device FIELDS key UNIQUE;
DEFINE INDEX IF NOT EXISTS observation_device_time ON TABLE observation FIELDS device_name, collected_at;
DEFINE INDEX IF NOT EXISTS edge_key ON TABLE graph_edge FIELDS key UNIQUE;
DEFINE INDEX IF NOT EXISTS rag_chunk_path ON TABLE rag_chunk FIELDS path;
DEFINE INDEX IF NOT EXISTS rag_chunk_brand ON TABLE rag_chunk FIELDS brand;
DEFINE INDEX IF NOT EXISTS rag_chunk_text ON TABLE rag_chunk FIELDS text FULLTEXT ANALYZER rag_text BM25;
DEFINE INDEX IF NOT EXISTS rag_chunk_embedding ON TABLE rag_chunk FIELDS embedding HNSW DIMENSION 768 DIST COSINE;
"#).await.map_err(|e| format!("Failed to define graph schema: {e}"))?
            .check().map_err(|e| format!("Failed to define graph schema: {e}"))?;
        // Migrate existing databases created with legacy 1024-dim E5 embeddings.
        if let Ok(mut resp) = self.db.query("INFO FOR TABLE rag_chunk;").await {
            if let Ok(info) = resp.take::<Option<Value>>(0) {
                let text = info
                    .as_ref()
                    .map(|v| v.to_string())
                    .unwrap_or_default();
                if text.contains("rag_chunk_embedding") && !text.contains("DIMENSION 768") {
                    self.db
                        .query("REMOVE INDEX IF EXISTS rag_chunk_embedding ON TABLE rag_chunk; DELETE rag_chunk WHERE array::len(embedding) != 768; DEFINE INDEX rag_chunk_embedding ON TABLE rag_chunk FIELDS embedding HNSW DIMENSION 768 DIST COSINE;")
                        .await
                        .map_err(|e| format!("Failed to migrate rag_chunk_embedding index to 768 dims: {e}"))?
                        .check()
                        .map_err(|e| format!("Failed to migrate rag_chunk_embedding index to 768 dims: {e}"))?;
                }
            }
        }
        self.db
            .query(ROUTER_SCHEMA_SQL)
            .await
            .map_err(|e| format!("Failed to define router schema: {e}"))?
            .check()
            .map_err(|e| format!("Failed to define router schema: {e}"))?;
        Ok(())
    }

    pub(super) async fn upsert(
        &self,
        table: &str,
        key: &str,
        mut record: Value,
    ) -> Result<(), String> {
        record["schema_version"] = serde_json::json!(1);
        let sql = format!("UPSERT type::record('{table}', $id) CONTENT $record;");
        self.db
            .query(sql)
            .bind(("id", key.to_owned()))
            .bind(("record", record))
            .await
            .map_err(|e| format!("Failed to write {table}: {e}"))?
            .check()
            .map_err(|e| format!("Failed to write {table}: {e}"))?;
        Ok(())
    }

    pub(super) async fn edge(
        &self,
        kind: &str,
        from: &str,
        to: &str,
        observation_id: &str,
    ) -> Result<(), String> {
        let key = format!("{kind}:{from}:{to}");
        self.upsert(
            "graph_edge",
            &record_key(&key),
            json!({
                "key":key,"kind":kind,"from":from,"to":to,"observation_id":observation_id,
                "updated_at":Utc::now().to_rfc3339()
            }),
        )
        .await
    }

    pub(super) async fn select(&self, sql: &str, value: &str) -> Result<Vec<Value>, String> {
        let mut result = self
            .db
            .query(sql)
            .bind(("value", value.to_owned()))
            .await
            .map_err(|e| format!("Graph query failed: {e}"))?;
        result
            .take(0)
            .map_err(|e| format!("Graph query decoding failed: {e}"))
    }
}
