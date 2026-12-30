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
    pub data: Option<Value>,
    pub valid: bool,
}

impl EdgeRow {
    pub fn new(
        id: String,
        key: String,
        kind: String,
        from_id: String,
        to_id: String,
        observation_id: Option<String>,
        updated_at: String,
    ) -> Self {
        Self {
            id,
            key,
            kind,
            from_id,
            to_id,
            observation_id,
            updated_at,
            data: None,
            valid: true,
        }
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }
}

/// `(id, name, observation_id, observed_at)`.
pub type DeviceRow = (String, String, Option<String>, Option<String>);
/// `(id, entity_key, device_name, data)`.
pub type EntityRow = (String, String, Option<String>, Value);
/// `(id, entity_key, data, observation_id, observed_at)`.
pub type DeviceEntityRow = (String, String, Value, Option<String>, Option<String>);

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
            let edge_data_json = edge
                .data
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?;
            let edge_valid = i64::from(edge.valid);
            conn.execute(
                "INSERT INTO graph_edges (edge_key, id, kind, from_id, to_id, observation_id, updated_at, schema_version, data_json, valid)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?9)
                 ON CONFLICT(edge_key) DO UPDATE SET
                    id = excluded.id,
                    kind = excluded.kind,
                    from_id = excluded.from_id,
                    to_id = excluded.to_id,
                    observation_id = excluded.observation_id,
                    updated_at = excluded.updated_at,
                    schema_version = 1,
                    data_json = excluded.data_json,
                    valid = excluded.valid",
                params![
                    edge.key,
                    edge.id,
                    edge.kind,
                    edge.from_id,
                    edge.to_id,
                    edge.observation_id,
                    edge.updated_at,
                    edge_data_json,
                    edge_valid,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to store graph edge: {e}")))?;
            Ok(true)
        })
    }

    pub fn upsert_edge(&self, edge: &EdgeRow) -> StoreResult<()> {
        let data_json = edge.data.as_ref().map(serde_json::to_string).transpose()?;
        let valid = i64::from(edge.valid);
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO graph_edges (edge_key, id, kind, from_id, to_id, observation_id, updated_at, schema_version, data_json, valid)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?9)
                 ON CONFLICT(edge_key) DO UPDATE SET
                    id = excluded.id,
                    kind = excluded.kind,
                    from_id = excluded.from_id,
                    to_id = excluded.to_id,
                    observation_id = excluded.observation_id,
                    updated_at = excluded.updated_at,
                    schema_version = 1,
                    data_json = excluded.data_json,
                    valid = excluded.valid",
                params![
                    edge.key,
                    edge.id,
                    edge.kind,
                    edge.from_id,
                    edge.to_id,
                    edge.observation_id,
                    edge.updated_at,
                    data_json,
                    valid,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to upsert edge: {e}")))?;
            Ok(())
        })
    }

    /// Soft-invalidate valid edges of `kind` originating from `from_id` whose
    /// `edge_key` is not in `keep_keys`.
    pub fn invalidate_edges_not_in(
        &self,
        kind: &str,
        from_id: &str,
        keep_keys: &[String],
        updated_at: &str,
    ) -> StoreResult<usize> {
        self.with_conn(|conn| {
            if keep_keys.is_empty() {
                return conn
                    .execute(
                        "UPDATE graph_edges
                         SET valid = 0, updated_at = ?1
                         WHERE kind = ?2 AND from_id = ?3 AND valid = 1",
                        params![updated_at, kind, from_id],
                    )
                    .map_err(|e| StoreError::sqlite(format!("Failed to invalidate edges: {e}")));
            }
            let placeholders = std::iter::repeat_n("?", keep_keys.len())
                .collect::<Vec<_>>()
                .join(",");
            let sql = format!(
                "UPDATE graph_edges
                 SET valid = 0, updated_at = ?
                 WHERE kind = ? AND from_id = ? AND valid = 1 AND edge_key NOT IN ({placeholders})"
            );
            let mut values: Vec<rusqlite::types::Value> = Vec::with_capacity(keep_keys.len() + 3);
            values.push(updated_at.to_owned().into());
            values.push(kind.to_owned().into());
            values.push(from_id.to_owned().into());
            for key in keep_keys {
                values.push(key.clone().into());
            }
            conn.execute(&sql, rusqlite::params_from_iter(values))
                .map_err(|e| StoreError::sqlite(format!("Failed to invalidate edges: {e}")))
        })
    }

    /// Soft-invalidate all valid edges of `kind` involving `node_id` as source or target
    /// whose `edge_key` is not in `keep_keys`.
    pub fn invalidate_incident_edges_not_in(
        &self,
        kind: &str,
        node_id: &str,
        keep_keys: &[String],
        updated_at: &str,
    ) -> StoreResult<usize> {
        self.with_conn(|conn| {
            if keep_keys.is_empty() {
                return conn
                    .execute(
                        "UPDATE graph_edges
                         SET valid = 0, updated_at = ?1
                         WHERE kind = ?2 AND (from_id = ?3 OR to_id = ?3) AND valid = 1",
                        params![updated_at, kind, node_id],
                    )
                    .map_err(|e| StoreError::sqlite(format!("Failed to invalidate edges: {e}")));
            }
            let placeholders = std::iter::repeat_n("?", keep_keys.len())
                .collect::<Vec<_>>()
                .join(",");
            let sql = format!(
                "UPDATE graph_edges
                 SET valid = 0, updated_at = ?
                 WHERE kind = ? AND (from_id = ? OR to_id = ?) AND valid = 1
                   AND edge_key NOT IN ({placeholders})"
            );
            let mut values: Vec<rusqlite::types::Value> = Vec::with_capacity(keep_keys.len() + 4);
            values.push(updated_at.to_owned().into());
            values.push(kind.to_owned().into());
            values.push(node_id.to_owned().into());
            values.push(node_id.to_owned().into());
            for key in keep_keys {
                values.push(key.clone().into());
            }
            conn.execute(&sql, rusqlite::params_from_iter(values))
                .map_err(|e| StoreError::sqlite(format!("Failed to invalidate edges: {e}")))
        })
    }

    /// List all devices in the graph store: `(id, name, observation_id, observed_at)`.
    pub fn all_devices(&self) -> StoreResult<Vec<DeviceRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, observation_id, observed_at FROM devices ORDER BY name ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    /// List all entities in a table: `(id, entity_key, device_name, data)`.
    pub fn all_entities_by_table(&self, entity_table: &str) -> StoreResult<Vec<EntityRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, entity_key, device_name, data_json
                 FROM graph_entities
                 WHERE entity_table = ?1
                 ORDER BY entity_key ASC",
            )?;
            let rows = stmt.query_map(params![entity_table], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?;
            let mut out = Vec::new();
            for row in rows {
                let (id, key, device, raw) = row?;
                let val: Value = serde_json::from_str(&raw)?;
                out.push((id, key, device, val));
            }
            Ok(out)
        })
    }

    /// Remove stale entities for a table+device that do not match the given observation_id.
    pub fn entities_for_device_raw(
        &self,
        entity_table: &str,
        device_name: &str,
    ) -> StoreResult<Vec<DeviceEntityRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, entity_key, data_json, observation_id, observed_at
                 FROM graph_entities
                 WHERE entity_table = ?1 AND device_name = ?2
                 ORDER BY entity_key ASC",
            )?;
            let rows = stmt.query_map(params![entity_table, device_name], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                ))
            })?;
            let mut out = Vec::new();
            for row in rows {
                let (id, key, raw, obs, ts) = row?;
                let val: Value = serde_json::from_str(&raw)?;
                out.push((id, key, val, obs, ts));
            }
            Ok(out)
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
                "SELECT id, edge_key, kind, from_id, to_id, observation_id, updated_at, data_json, valid
                     FROM graph_edges
                     WHERE from_id = ?1 AND valid = 1
                     ORDER BY edge_key ASC",
            )?;
            let mut rows = stmt.query(params![from_id])?;
            decode_edges(&mut rows)
        })
    }

    pub fn edges_from_including_invalid(&self, from_id: &str) -> StoreResult<Vec<EdgeRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, edge_key, kind, from_id, to_id, observation_id, updated_at, data_json, valid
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
        self.edges_matching_filtered(kinds, frontier, false, limit)
    }

    pub fn edges_matching_filtered(
        &self,
        kinds: &[String],
        frontier: &[String],
        include_invalid: bool,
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
        let valid_clause = if include_invalid { "" } else { "AND valid = 1" };
        let sql = format!(
            "SELECT id, edge_key, kind, from_id, to_id, observation_id, updated_at, data_json, valid
             FROM graph_edges
             WHERE kind IN ({kind_placeholders})
               {valid_clause}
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

    pub fn all_edges_of_kinds(
        &self,
        kinds: &[String],
        include_invalid: bool,
    ) -> StoreResult<Vec<EdgeRow>> {
        if kinds.is_empty() {
            return Ok(Vec::new());
        }
        let kind_placeholders = std::iter::repeat_n("?", kinds.len())
            .collect::<Vec<_>>()
            .join(",");
        let valid_clause = if include_invalid { "" } else { "AND valid = 1" };
        let sql = format!(
            "SELECT id, edge_key, kind, from_id, to_id, observation_id, updated_at, data_json, valid
             FROM graph_edges
             WHERE kind IN ({kind_placeholders}) {valid_clause}
             ORDER BY edge_key ASC"
        );
        self.with_conn(|conn| {
            let values: Vec<rusqlite::types::Value> =
                kinds.iter().map(|k| k.clone().into()).collect();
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
        let data_raw: Option<String> = row.get(7)?;
        let valid_int: i64 = row.get(8)?;
        out.push(EdgeRow {
            id: row.get(0)?,
            key: row.get(1)?,
            kind: row.get(2)?,
            from_id: row.get(3)?,
            to_id: row.get(4)?,
            observation_id: row.get(5)?,
            updated_at: row.get(6)?,
            data: data_raw.as_deref().map(serde_json::from_str).transpose()?,
            valid: valid_int != 0,
        });
    }
    Ok(out)
}
