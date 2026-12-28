//! Network observation, entity, and edge graph persistence in SQLite.

use crate::error::{StoreError, StoreResult};
use crate::SqliteStore;
use rusqlite::{params, OptionalExtension};
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct ObservationRow {
    pub id: String,
    pub source_id: String,
    pub device_name: String,
    pub kind: String,
    pub collected_at: String,
    pub raw: String,
    pub normalized: Option<Value>,
    pub canonical: Option<Value>,
    pub evidence: Option<Value>,
    pub normalizer_version: String,
}

#[derive(Debug, Clone)]
pub struct EdgeRow {
    pub id: String,
    pub key: String,
    pub kind: String,
    pub from_id: String,
    pub to_id: String,
    pub observation_id: Option<String>,
    pub updated_at: String,
}

impl SqliteStore {
    pub fn upsert_device(
        &self,
        id: &str,
        name: &str,
        observation_id: Option<&str>,
        observed_at: Option<&str>,
        data: &Value,
    ) -> StoreResult<()> {
        let data_json = serde_json::to_string(data)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO devices (id, name, observation_id, observed_at, data_json)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET
                     name = excluded.name,
                     observation_id = excluded.observation_id,
                     observed_at = excluded.observed_at,
                     data_json = excluded.data_json",
                params![id, name, observation_id, observed_at, data_json],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to upsert device: {e}")))?;
            Ok(())
        })
    }

    pub fn upsert_observation(&self, row: &ObservationRow) -> StoreResult<()> {
        let norm = row
            .normalized
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let canon = row
            .canonical
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        let ev = row
            .evidence
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO observations (
                    id, source_id, device_name, kind, collected_at, raw,
                    normalized_json, canonical_json, evidence_json, normalizer_version, schema_version
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 1)
                 ON CONFLICT(id) DO UPDATE SET
                    source_id = excluded.source_id,
                    device_name = excluded.device_name,
                    kind = excluded.kind,
                    collected_at = excluded.collected_at,
                    raw = excluded.raw,
                    normalized_json = excluded.normalized_json,
                    canonical_json = excluded.canonical_json,
                    evidence_json = excluded.evidence_json,
                    normalizer_version = excluded.normalizer_version,
                    schema_version = 1",
                params![
                    row.id,
                    row.source_id,
                    row.device_name,
                    row.kind,
                    row.collected_at,
                    row.raw,
                    norm,
                    canon,
                    ev,
                    row.normalizer_version,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to upsert observation: {e}")))?;
            Ok(())
        })
    }

    pub fn observations_for_device(
        &self,
        device_name: &str,
        limit: usize,
    ) -> StoreResult<Vec<ObservationRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, source_id, device_name, kind, collected_at, raw,
                            normalized_json, canonical_json, evidence_json, normalizer_version
                     FROM observations
                     WHERE device_name = ?1
                     ORDER BY collected_at DESC, id ASC
                     LIMIT ?2",
            )?;
            let mut rows = stmt.query(params![device_name, limit as i64])?;
            decode_observations(&mut rows)
        })
    }

    pub fn observations_by_kind(
        &self,
        kind: &str,
        limit: usize,
    ) -> StoreResult<Vec<ObservationRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, source_id, device_name, kind, collected_at, raw,
                            normalized_json, canonical_json, evidence_json, normalizer_version
                     FROM observations
                     WHERE kind = ?1
                     ORDER BY collected_at DESC, id ASC
                     LIMIT ?2",
            )?;
            let mut rows = stmt.query(params![kind, limit as i64])?;
            decode_observations(&mut rows)
        })
    }

    pub fn latest_observations(
        &self,
        device_name: &str,
        kind: &str,
        source_filter: Option<&str>,
        snapshot_id: Option<&str>,
        limit: usize,
    ) -> StoreResult<Vec<ObservationRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, source_id, device_name, kind, collected_at, raw,
                            normalized_json, canonical_json, evidence_json, normalizer_version
                     FROM observations
                     WHERE device_name = ?1
                       AND kind = ?2
                       AND (?3 IS NULL OR source_id = ?3)
                       AND (?4 IS NULL OR id = ?4)
                     ORDER BY collected_at DESC, id ASC
                     LIMIT ?5",
            )?;
            let mut rows = stmt.query(params![
                device_name,
                kind,
                source_filter,
                snapshot_id,
                limit as i64
            ])?;
            decode_observations(&mut rows)
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_entity(
        &self,
        entity_table: &str,
        id: &str,
        entity_key: &str,
        device_name: Option<&str>,
        address: Option<&str>,
        name: Option<&str>,
        observation_id: Option<&str>,
        observed_at: Option<&str>,
        data: &Value,
    ) -> StoreResult<()> {
        let data_json = serde_json::to_string(data)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO graph_entities (
                    entity_table, id, entity_key, device_name, address, name,
                    data_json, observation_id, observed_at, schema_version
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1)
                 ON CONFLICT(entity_table, id) DO UPDATE SET
                    entity_key = excluded.entity_key,
                    device_name = excluded.device_name,
                    address = excluded.address,
                    name = excluded.name,
                    data_json = excluded.data_json,
                    observation_id = excluded.observation_id,
                    observed_at = excluded.observed_at,
                    schema_version = 1",
                params![
                    entity_table,
                    id,
                    entity_key,
                    device_name,
                    address,
                    name,
                    data_json,
                    observation_id,
                    observed_at,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to upsert {entity_table}: {e}")))?;
            Ok(())
        })
    }

    /// Atomically upsert a router resource entity and its citation edge only if
    /// no newer `observed_at` record already exists (prevents out-of-order overwrite).
    #[allow(clippy::too_many_arguments)]
    pub fn upsert_router_entity_if_newer(
        &self,
        entity_table: &str,
        id: &str,
        entity_key: &str,
        device_name: &str,
        observation_id: &str,
        observed_at: &str,
        data: &Value,
        edge: &EdgeRow,
    ) -> StoreResult<bool> {
        let data_json = serde_json::to_string(data)?;
        self.with_transaction(|conn| {
            let previous: Option<String> = conn
                .query_row(
                    "SELECT observed_at FROM graph_entities WHERE entity_table = ?1 AND id = ?2",
                    params![entity_table, id],
                    |r| r.get(0),
                )
                .optional()
                ?;
            if let Some(prev) = previous {
                if prev.as_str() > observed_at {
                    return Ok(false);
                }
            }
            conn.execute(
                "INSERT INTO graph_entities (
                    entity_table, id, entity_key, device_name, address, name,
                    data_json, observation_id, observed_at, schema_version
                 ) VALUES (?1, ?2, ?3, ?4, NULL, NULL, ?5, ?6, ?7, 1)
                 ON CONFLICT(entity_table, id) DO UPDATE SET
                    entity_key = excluded.entity_key,
                    device_name = excluded.device_name,
                    data_json = excluded.data_json,
                    observation_id = excluded.observation_id,
                    observed_at = excluded.observed_at,
                    schema_version = 1",
                params![
                    entity_table,
                    id,
                    entity_key,
                    device_name,
                    data_json,
                    observation_id,
                    observed_at,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to store {entity_table}: {e}")))?;
            conn.execute(
                "INSERT INTO graph_edges (edge_key, id, kind, from_id, to_id, observation_id, updated_at, schema_version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)
                 ON CONFLICT(edge_key) DO UPDATE SET
                    id = excluded.id,
                    kind = excluded.kind,
                    from_id = excluded.from_id,
                    to_id = excluded.to_id,
                    observation_id = excluded.observation_id,
                    updated_at = excluded.updated_at,
                    schema_version = 1",
                params![
                    edge.key,
                    edge.id,
                    edge.kind,
                    edge.from_id,
                    edge.to_id,
                    edge.observation_id,
                    edge.updated_at,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to store graph edge: {e}")))?;
            Ok(true)
        })
    }

    pub fn upsert_edge(&self, edge: &EdgeRow) -> StoreResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO graph_edges (edge_key, id, kind, from_id, to_id, observation_id, updated_at, schema_version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1)
                 ON CONFLICT(edge_key) DO UPDATE SET
                    id = excluded.id,
                    kind = excluded.kind,
                    from_id = excluded.from_id,
                    to_id = excluded.to_id,
                    observation_id = excluded.observation_id,
                    updated_at = excluded.updated_at,
                    schema_version = 1",
                params![
                    edge.key,
                    edge.id,
                    edge.kind,
                    edge.from_id,
                    edge.to_id,
                    edge.observation_id,
                    edge.updated_at,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to upsert edge: {e}")))?;
            Ok(())
        })
    }

    pub fn devices_by_name(&self, exact_name: &str) -> StoreResult<Vec<Value>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare("SELECT data_json FROM devices WHERE name = ?1")?;
            let rows = stmt.query_map(params![exact_name], |r| r.get::<_, String>(0))?;
            decode_json_rows(rows)
        })
    }

    pub fn devices_containing(&self, needle: &str) -> StoreResult<Vec<Value>> {
        let pattern = format!("%{}%", needle.to_lowercase());
        self.with_conn(|conn| {
            let mut stmt =
                conn.prepare("SELECT data_json FROM devices WHERE lower(name) LIKE ?1")?;
            let rows = stmt.query_map(params![pattern], |r| r.get::<_, String>(0))?;
            decode_json_rows(rows)
        })
    }

    pub fn entities_by_device(
        &self,
        entity_table: &str,
        device_name: &str,
    ) -> StoreResult<Vec<Value>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT data_json FROM graph_entities
                     WHERE entity_table = ?1 AND device_name = ?2
                     ORDER BY entity_key ASC",
            )?;
            let rows = stmt.query_map(params![entity_table, device_name], |r| {
                r.get::<_, String>(0)
            })?;
            decode_json_rows(rows)
        })
    }

    pub fn entities_by_field(
        &self,
        entity_table: &str,
        column: &str,
        value: &str,
    ) -> StoreResult<Vec<Value>> {
        let sql = match column {
            "address" => {
                "SELECT data_json FROM graph_entities WHERE entity_table = ?1 AND address = ?2"
            }
            "entity_key" => {
                "SELECT data_json FROM graph_entities WHERE entity_table = ?1 AND entity_key = ?2"
            }
            "name" => "SELECT data_json FROM graph_entities WHERE entity_table = ?1 AND name = ?2",
            _ => {
                return Err(StoreError::invalid_input(format!(
                    "Unsupported entity lookup column: {column}"
                )))
            }
        };
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map(params![entity_table, value], |r| r.get::<_, String>(0))?;
            decode_json_rows(rows)
        })
    }

    pub fn edges_from(&self, from_id: &str) -> StoreResult<Vec<EdgeRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, edge_key, kind, from_id, to_id, observation_id, updated_at
                     FROM graph_edges
                     WHERE from_id = ?1
                     ORDER BY edge_key ASC",
            )?;
            let mut rows = stmt.query(params![from_id])?;
            decode_edges(&mut rows)
        })
    }

    pub fn edges_matching(
        &self,
        kinds: &[String],
        frontier: &[String],
        limit: usize,
    ) -> StoreResult<Vec<EdgeRow>> {
        if kinds.is_empty() || frontier.is_empty() {
            return Ok(Vec::new());
        }
        let kind_placeholders = std::iter::repeat_n("?", kinds.len())
            .collect::<Vec<_>>()
            .join(",");
        let frontier_placeholders = std::iter::repeat_n("?", frontier.len())
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT id, edge_key, kind, from_id, to_id, observation_id, updated_at
             FROM graph_edges
             WHERE kind IN ({kind_placeholders})
               AND (from_id IN ({frontier_placeholders}) OR to_id IN ({frontier_placeholders}))
             ORDER BY edge_key ASC
             LIMIT ?"
        );
        self.with_conn(|conn| {
            let mut values: Vec<rusqlite::types::Value> =
                Vec::with_capacity(kinds.len() + frontier.len() * 2 + 1);
            for k in kinds {
                values.push(k.clone().into());
            }
            for f in frontier {
                values.push(f.clone().into());
            }
            for f in frontier {
                values.push(f.clone().into());
            }
            values.push((limit as i64).into());
            let mut stmt = conn.prepare(&sql)?;
            let mut rows = stmt.query(rusqlite::params_from_iter(values))?;
            decode_edges(&mut rows)
        })
    }

    pub fn nodes_for_ids(
        &self,
        entity_tables: &[&str],
        ids: &[String],
    ) -> StoreResult<Vec<(String, String, Value)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let id_placeholders = std::iter::repeat_n("?", ids.len())
            .collect::<Vec<_>>()
            .join(",");
        let mut out = Vec::new();
        self.with_conn(|conn| {
            // Device table
            let dev_sql = format!(
                "SELECT id, data_json FROM devices WHERE id IN ({id_placeholders}) ORDER BY name ASC"
            );
            let mut stmt = conn.prepare(&dev_sql)?;
            let mut rows = stmt
                .query(rusqlite::params_from_iter(ids.iter().cloned()))
                ?;
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let json: String = row.get(1)?;
                let val: Value = serde_json::from_str(&json)?;
                out.push((id, "device".to_owned(), val));
            }
            // Graph entities
            for table in entity_tables {
                if *table == "device" {
                    continue;
                }
                let ent_sql = format!(
                    "SELECT id, data_json FROM graph_entities
                     WHERE entity_table = ? AND id IN ({id_placeholders})
                     ORDER BY entity_key ASC"
                );
                let mut values: Vec<rusqlite::types::Value> = Vec::with_capacity(ids.len() + 1);
                values.push((*table).to_owned().into());
                for id in ids {
                    values.push(id.clone().into());
                }
                let mut stmt = conn.prepare(&ent_sql)?;
                let mut rows = stmt
                    .query(rusqlite::params_from_iter(values))
                    ?;
                while let Some(row) = rows.next()? {
                    let id: String = row.get(0)?;
                    let json: String = row.get(1)?;
                    let val: Value = serde_json::from_str(&json)?;
                    out.push((id, (*table).to_owned(), val));
                }
            }
            Ok(out)
        })
    }
}

fn decode_json_rows(
    rows: rusqlite::MappedRows<'_, impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<String>>,
) -> StoreResult<Vec<Value>> {
    let mut out = Vec::new();
    for item in rows {
        let raw = item?;
        let val: Value = serde_json::from_str(&raw)?;
        out.push(val);
    }
    Ok(out)
}

fn decode_observations(rows: &mut rusqlite::Rows<'_>) -> StoreResult<Vec<ObservationRow>> {
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let norm: Option<String> = row.get(6)?;
        let canon: Option<String> = row.get(7)?;
        let ev: Option<String> = row.get(8)?;
        out.push(ObservationRow {
            id: row.get(0)?,
            source_id: row.get(1)?,
            device_name: row.get(2)?,
            kind: row.get(3)?,
            collected_at: row.get(4)?,
            raw: row.get(5)?,
            normalized: norm.as_deref().map(serde_json::from_str).transpose()?,
            canonical: canon.as_deref().map(serde_json::from_str).transpose()?,
            evidence: ev.as_deref().map(serde_json::from_str).transpose()?,
            normalizer_version: row.get(9)?,
        });
    }
    Ok(out)
}

fn decode_edges(rows: &mut rusqlite::Rows<'_>) -> StoreResult<Vec<EdgeRow>> {
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        out.push(EdgeRow {
            id: row.get(0)?,
            key: row.get(1)?,
            kind: row.get(2)?,
            from_id: row.get(3)?,
            to_id: row.get(4)?,
            observation_id: row.get(5)?,
            updated_at: row.get(6)?,
        });
    }
    Ok(out)
}
