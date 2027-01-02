//! Portable, local-first network graph & canonical store adapter backed by SQLite WAL.
//!
//! Multi-process GUI + CLI concurrency is handled natively by SQLite WAL mode
//! and `busy_timeout` on macOS, Windows, and Linux.

use crate::error::AdapterResult;
mod documents;
mod ingest;
mod mib;
mod query;
mod rag;
mod resolver;
mod snapshot;
#[cfg(test)]
mod tests;
mod traversal;
mod types;

pub use types::*;

use chrono::Utc;
use mikomai_core::graph_identity::record_key;
use mikomai_store::{graph::EdgeRow, SqliteStore};
use serde_json::json;
#[cfg(test)]
use serde_json::Value;
use std::path::Path;

#[derive(Clone)]
pub struct PortableGraph {
    pub(super) store: SqliteStore,
    pub(super) operations_lock: std::sync::Arc<tokio::sync::Mutex<()>>,
    pub(super) documents_lock: std::sync::Arc<tokio::sync::Mutex<()>>,
}

impl PortableGraph {
    pub fn store(&self) -> &SqliteStore {
        &self.store
    }

    pub fn fact_intent_port(
        &self,
    ) -> std::sync::Arc<dyn mikomai_core::domain::fact_intent::FactIntentPort> {
        std::sync::Arc::new(crate::fact_pipeline::SqliteFactIntentPort::new(
            self.store.clone(),
        ))
    }

    pub fn observation_analytics_port(
        &self,
    ) -> std::sync::Arc<dyn mikomai_core::domain::observation_analytics::ObservationAnalyticsPort>
    {
        std::sync::Arc::new(crate::fact_pipeline::SqliteObservationAnalytics)
    }

    /// Open (or create) the canonical SQLite WAL store at `path`.
    /// Performs crash recovery for any operations left in `executing` state.
    pub async fn initialize_at(path: &Path) -> AdapterResult<Self> {
        let store = SqliteStore::open(path)?;
        Self::from_store(store).await
    }

    /// Create an isolated in-memory graph store (ideal for fast unit tests).
    pub async fn in_memory() -> AdapterResult<Self> {
        let store = SqliteStore::in_memory()?;
        Self::from_store(store).await
    }

    async fn from_store(store: SqliteStore) -> AdapterResult<Self> {
        let state = Self {
            store,
            operations_lock: Default::default(),
            documents_lock: Default::default(),
        };
        // Best-effort automatic retention cleanup for old unreferenced L0/L1/L2 rows.
        let _ = state.store.prune_fact_intent(
            mikomai_store::fact_intent::DEFAULT_PRUNE_RETENTION_SEC,
            mikomai_store::fact_intent::DEFAULT_KEEP_SNAPSHOTS_PER_KEY,
        );
        // Crash recovery: move orphaned `executing` operations to `unknown`.
        // If `operations` is malformed, leave it untouched so callers receive
        // an explicit storage error instead of blocking unrelated task reads.
        if let Ok(Some(mut plans)) = state.load_app_document("operations").await {
            if let Some(map) = plans.as_object_mut() {
                let mut changed = false;
                for plan in map.values_mut() {
                    if plan["status"] == "executing" {
                        plan["status"] = json!("unknown");
                        changed = true;
                    }
                }
                if changed {
                    state.commit_operation_state(&plans).await?;
                }
            }
        }
        Ok(state)
    }

    #[cfg(test)]
    pub(super) async fn upsert(
        &self,
        table: &str,
        key: &str,
        mut record: Value,
    ) -> AdapterResult<()> {
        if crate::router_schema::resource_schema(table).is_ok() {
            crate::router_schema::validate_record(table, &record)?;
        }
        record["schema_version"] = serde_json::json!(1);
        match table {
            "device" => {
                let name = record["name"].as_str().unwrap_or(key);
                let obs = record["observation_id"].as_str();
                let observed_at = record["observed_at"].as_str();
                self.store
                    .upsert_device(key, name, obs, observed_at, &record)
                    .map_err(Into::into)
            }
            "graph_edge" => {
                let edge_key = record["key"].as_str().unwrap_or(key);
                self.store
                    .upsert_edge(&EdgeRow {
                        id: key.to_owned(),
                        key: edge_key.to_owned(),
                        kind: record["kind"].as_str().unwrap_or("").to_owned(),
                        from_id: record["from"].as_str().unwrap_or("").to_owned(),
                        to_id: record["to"].as_str().unwrap_or("").to_owned(),
                        observation_id: record["observation_id"].as_str().map(str::to_owned),
                        updated_at: record["updated_at"]
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| Utc::now().to_rfc3339()),
                        data: record.get("data").cloned(),
                        valid: record.get("valid").and_then(Value::as_bool).unwrap_or(true),
                    })
                    .map_err(Into::into)
            }
            _ => {
                let entity_key = record["key"].as_str().unwrap_or(key);
                let device_name = record["device_name"].as_str();
                let address = record["address"].as_str();
                let name = record["name"].as_str();
                let observation_id = record["observation_id"].as_str();
                let observed_at = record["observed_at"].as_str();
                self.store
                    .upsert_entity(
                        table,
                        key,
                        entity_key,
                        device_name,
                        address,
                        name,
                        observation_id,
                        observed_at,
                        &record,
                    )
                    .map_err(Into::into)
            }
        }
    }

    pub(super) async fn edge(
        &self,
        kind: &str,
        from: &str,
        to: &str,
        observation_id: &str,
    ) -> AdapterResult<String> {
        let key = format!("{kind}:{from}:{to}");
        self.store.upsert_edge(&EdgeRow::new(
            record_key(&key),
            key.clone(),
            kind.to_owned(),
            from.to_owned(),
            to.to_owned(),
            Some(observation_id.to_owned()),
            Utc::now().to_rfc3339(),
        ))?;
        Ok(key)
    }

    pub(super) fn edge_with_data(
        &self,
        kind: &str,
        from: &str,
        to: &str,
        observation_id: Option<&str>,
        data: serde_json::Value,
    ) -> AdapterResult<String> {
        let key = format!("{kind}:{from}:{to}");
        self.store.upsert_edge(
            &EdgeRow::new(
                record_key(&key),
                key.clone(),
                kind.to_owned(),
                from.to_owned(),
                to.to_owned(),
                observation_id.map(str::to_owned),
                Utc::now().to_rfc3339(),
            )
            .with_data(data),
        )?;
        Ok(key)
    }
}
