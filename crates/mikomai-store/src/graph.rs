//! Network observation, entity, and edge graph persistence backed by the
//! unified Fact-Intent tables (`canonical_snapshots` for L0 observations and
//! internal `__graph:*` rows in `facts` for projected devices, entities, and edges).
//! Legacy SQLite tables (`devices`, `observations`, `graph_entities`, `graph_edges`)
//! were dropped by migration 0008.

use crate::error::{StoreError, StoreResult};
use crate::SqliteStore;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

const DEVICE_FACT_TYPE: &str = "__graph:device";
const ENTITY_FACT_PREFIX: &str = "__graph:entity:";
const EDGE_FACT_PREFIX: &str = "__graph:edge:";
const OBS_SNAPSHOT_PREFIX: &str = "obs-";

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

fn fnv1a_hex(s: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in s.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn obs_snapshot_id(id: &str) -> String {
    format!("{OBS_SNAPSHOT_PREFIX}{id}")
}

fn device_fact_id(id: &str) -> String {
    format!("{DEVICE_FACT_TYPE}:{id}")
}

fn entity_fact_type(entity_table: &str) -> String {
    format!("{ENTITY_FACT_PREFIX}{entity_table}")
}

fn entity_fact_id(entity_table: &str, id: &str) -> String {
    format!("{ENTITY_FACT_PREFIX}{entity_table}:{id}")
}

fn edge_fact_type(kind: &str) -> String {
    format!("{EDGE_FACT_PREFIX}{kind}")
}

fn edge_fact_id(edge_key: &str) -> String {
    format!("{EDGE_FACT_PREFIX}{edge_key}")
}

struct GraphFactRow<'a> {
    fact_id: &'a str,
    fact_type: &'a str,
    subject_id: &'a str,
    dedup_key: &'a str,
    title: &'a str,
    body_json: &'a str,
    ts: &'a str,
    valid: bool,
}

fn upsert_graph_fact_on(conn: &Connection, row: GraphFactRow<'_>) -> StoreResult<()> {
    conn.execute(
        "INSERT INTO facts (
            fact_id, tier, provenance, fact_type, subject_id, dedup_key, title,
            body_json, anomaly_flags_json, seen_count, first_seen_at, last_seen_at,
            valid, stale
         ) VALUES (?1, 1, 'deterministic', ?2, ?3, ?4, ?5, ?6, '[]', 1, ?7, ?7, ?8, 0)
         ON CONFLICT(fact_id) DO UPDATE SET
            fact_type = excluded.fact_type,
            subject_id = excluded.subject_id,
            dedup_key = excluded.dedup_key,
            title = excluded.title,
            body_json = excluded.body_json,
            last_seen_at = excluded.last_seen_at,
            valid = excluded.valid,
            stale = 0",
        params![
            row.fact_id,
            row.fact_type,
            row.subject_id,
            row.dedup_key,
            row.title,
            row.body_json,
            row.ts,
            i64::from(row.valid)
        ],
    )
    .map_err(|e| {
        StoreError::sqlite(format!("Failed to upsert graph fact {}: {e}", row.fact_id))
    })?;
    Ok(())
}

fn upsert_edge_on(conn: &Connection, edge: &EdgeRow) -> StoreResult<()> {
    let body = json!({
        "from_id": edge.from_id,
        "to_id": edge.to_id,
        "observation_id": edge.observation_id,
        "updated_at": edge.updated_at,
        "data": edge.data,
    });
    let body_json = serde_json::to_string(&body)?;
    upsert_graph_fact_on(
        conn,
        GraphFactRow {
            fact_id: &edge_fact_id(&edge.key),
            fact_type: &edge_fact_type(&edge.kind),
            subject_id: &edge.key,
            dedup_key: &edge.id,
            title: &edge.from_id,
            body_json: &body_json,
            ts: &edge.updated_at,
            valid: edge.valid,
        },
    )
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
        let ts = observed_at.unwrap_or("");
        let body = json!({
            "observation_id": observation_id,
            "observed_at": observed_at,
            "data": data,
        });
        let body_json = serde_json::to_string(&body)?;
        self.with_conn(|conn| {
            upsert_graph_fact_on(
                conn,
                GraphFactRow {
                    fact_id: &device_fact_id(id),
                    fact_type: DEVICE_FACT_TYPE,
                    subject_id: id,
                    dedup_key: name,
                    title: ts,
                    body_json: &body_json,
                    ts,
                    valid: true,
                },
            )
        })
    }

    pub fn upsert_observation(&self, row: &ObservationRow) -> StoreResult<()> {
        let envelope = json!({
            "id": row.id,
            "raw": row.raw,
            "normalized": row.normalized,
            "canonical": row.canonical,
            "evidence": row.evidence,
            "normalizer_version": row.normalizer_version,
        });
        let payload_json = serde_json::to_string(&envelope)?;
        let content_hash = fnv1a_hex(&payload_json);
        let status = if row.raw.trim().is_empty() && row.canonical.is_none() {
            "observed_empty"
        } else {
            "observed_data"
        };
        let snap_id = obs_snapshot_id(&row.id);
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO canonical_snapshots (
                    snapshot_id, device_id, source_kind, status, content_hash,
                    payload_json, raw_command, observed_at, seen_count, last_seen_at,
                    ttl_sec, valid
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?8, 900, 1)
                 ON CONFLICT(snapshot_id) DO UPDATE SET
                    device_id = excluded.device_id,
                    source_kind = excluded.source_kind,
                    status = excluded.status,
                    content_hash = excluded.content_hash,
                    payload_json = excluded.payload_json,
                    raw_command = excluded.raw_command,
                    observed_at = excluded.observed_at,
                    last_seen_at = excluded.last_seen_at,
                    valid = 1",
                params![
                    snap_id,
                    row.device_name,
                    row.kind,
                    status,
                    content_hash,
                    payload_json,
                    row.source_id,
                    row.collected_at,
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
                "SELECT snapshot_id, raw_command, device_id, source_kind, observed_at, payload_json
                 FROM canonical_snapshots
                 WHERE snapshot_id LIKE 'obs-%' AND device_id = ?1
                 ORDER BY observed_at DESC, snapshot_id ASC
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
                "SELECT snapshot_id, raw_command, device_id, source_kind, observed_at, payload_json
                 FROM canonical_snapshots
                 WHERE snapshot_id LIKE 'obs-%' AND source_kind = ?1
                 ORDER BY observed_at DESC, snapshot_id ASC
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
        let prefixed_id = snapshot_id.map(obs_snapshot_id);
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT snapshot_id, raw_command, device_id, source_kind, observed_at, payload_json
                 FROM canonical_snapshots
                 WHERE snapshot_id LIKE 'obs-%'
                   AND device_id = ?1
                   AND source_kind = ?2
                   AND (?3 IS NULL OR raw_command = ?3)
                   AND (?4 IS NULL OR snapshot_id = ?4)
                 ORDER BY observed_at DESC, snapshot_id ASC
                 LIMIT ?5",
            )?;
            let mut rows = stmt.query(params![
                device_name,
                kind,
                source_filter,
                prefixed_id,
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
        let body = json!({
            "device_name": device_name,
            "address": address,
            "name": name,
            "observation_id": observation_id,
            "observed_at": observed_at,
            "data": data,
        });
        let body_json = serde_json::to_string(&body)?;
        let ts = observed_at.unwrap_or("");
        self.with_conn(|conn| {
            upsert_graph_fact_on(
                conn,
                GraphFactRow {
                    fact_id: &entity_fact_id(entity_table, id),
                    fact_type: &entity_fact_type(entity_table),
                    subject_id: id,
                    dedup_key: entity_key,
                    title: device_name.unwrap_or(""),
                    body_json: &body_json,
                    ts,
                    valid: true,
                },
            )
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
        let fid = entity_fact_id(entity_table, id);
        let body = json!({
            "device_name": device_name,
            "address": Value::Null,
            "name": Value::Null,
            "observation_id": observation_id,
            "observed_at": observed_at,
            "data": data,
        });
        let body_json = serde_json::to_string(&body)?;
        self.with_transaction(|conn| {
            let previous: Option<String> = conn
                .query_row(
                    "SELECT body_json FROM facts WHERE fact_id = ?1",
                    params![fid],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(prev_raw) = previous {
                if let Ok(prev_val) = serde_json::from_str::<Value>(&prev_raw) {
                    if let Some(prev_ts) = prev_val.get("observed_at").and_then(Value::as_str) {
                        if prev_ts > observed_at {
                            return Ok(false);
                        }
                    }
                }
            }
            upsert_graph_fact_on(
                conn,
                GraphFactRow {
                    fact_id: &fid,
                    fact_type: &entity_fact_type(entity_table),
                    subject_id: id,
                    dedup_key: entity_key,
                    title: device_name,
                    body_json: &body_json,
                    ts: observed_at,
                    valid: true,
                },
            )?;
            upsert_edge_on(conn, edge)?;
            Ok(true)
        })
    }

    pub fn upsert_edge(&self, edge: &EdgeRow) -> StoreResult<()> {
        self.with_conn(|conn| upsert_edge_on(conn, edge))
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
        let ftype = edge_fact_type(kind);
        self.with_conn(|conn| {
            if keep_keys.is_empty() {
                return conn
                    .execute(
                        "UPDATE facts
                         SET valid = 0, last_seen_at = ?1
                         WHERE fact_type = ?2 AND title = ?3 AND valid = 1",
                        params![updated_at, ftype, from_id],
                    )
                    .map_err(|e| StoreError::sqlite(format!("Failed to invalidate edges: {e}")));
            }
            let placeholders = std::iter::repeat_n("?", keep_keys.len())
                .collect::<Vec<_>>()
                .join(",");
            let sql = format!(
                "UPDATE facts
                 SET valid = 0, last_seen_at = ?
                 WHERE fact_type = ? AND title = ? AND valid = 1 AND subject_id NOT IN ({placeholders})"
            );
            let mut values: Vec<rusqlite::types::Value> = Vec::with_capacity(keep_keys.len() + 3);
            values.push(updated_at.to_owned().into());
            values.push(ftype.into());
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
        let ftype = edge_fact_type(kind);
        self.with_transaction(|conn| {
            let mut stmt = conn.prepare(
                "SELECT fact_id, subject_id, title, body_json
                 FROM facts
                 WHERE fact_type = ?1 AND valid = 1",
            )?;
            let mut rows = stmt.query(params![ftype])?;
            let mut to_invalidate = Vec::new();
            while let Some(row) = rows.next()? {
                let fid: String = row.get(0)?;
                let key: String = row.get(1)?;
                let from_id: String = row.get(2)?;
                let body_raw: String = row.get(3)?;
                let to_id = serde_json::from_str::<Value>(&body_raw)
                    .ok()
                    .and_then(|v| v.get("to_id").and_then(Value::as_str).map(str::to_owned))
                    .unwrap_or_default();
                if (from_id == node_id || to_id == node_id) && !keep_keys.contains(&key) {
                    to_invalidate.push(fid);
                }
            }
            drop(rows);
            drop(stmt);
            let mut changed = 0usize;
            for fid in to_invalidate {
                changed += conn.execute(
                    "UPDATE facts SET valid = 0, last_seen_at = ?1 WHERE fact_id = ?2",
                    params![updated_at, fid],
                )?;
            }
            Ok(changed)
        })
    }

    /// List all devices in the graph store: `(id, name, observation_id, observed_at)`.
    pub fn all_devices(&self) -> StoreResult<Vec<DeviceRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT subject_id, dedup_key, body_json
                 FROM facts
                 WHERE fact_type = ?1 AND valid = 1
                 ORDER BY dedup_key ASC",
            )?;
            let mut rows = stmt.query(params![DEVICE_FACT_TYPE])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let name: String = row.get(1)?;
                let body_raw: String = row.get(2)?;
                let body: Value = serde_json::from_str(&body_raw)?;
                let obs_id = body
                    .get("observation_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let obs_at = body
                    .get("observed_at")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                out.push((id, name, obs_id, obs_at));
            }
            Ok(out)
        })
    }

    /// List all entities in a table: `(id, entity_key, device_name, data)`.
    pub fn all_entities_by_table(&self, entity_table: &str) -> StoreResult<Vec<EntityRow>> {
        let ftype = entity_fact_type(entity_table);
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT subject_id, dedup_key, title, body_json
                 FROM facts
                 WHERE fact_type = ?1 AND valid = 1
                 ORDER BY dedup_key ASC",
            )?;
            let mut rows = stmt.query(params![ftype])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let key: String = row.get(1)?;
                let dev_title: String = row.get(2)?;
                let body_raw: String = row.get(3)?;
                let body: Value = serde_json::from_str(&body_raw)?;
                let device = body
                    .get("device_name")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .or_else(|| (!dev_title.is_empty()).then_some(dev_title));
                let data = body.get("data").cloned().unwrap_or(Value::Null);
                out.push((id, key, device, data));
            }
            Ok(out)
        })
    }

    pub fn devices_by_name(&self, exact_name: &str) -> StoreResult<Vec<Value>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT body_json FROM facts WHERE fact_type = ?1 AND valid = 1 AND dedup_key = ?2",
            )?;
            let mut rows = stmt.query(params![DEVICE_FACT_TYPE, exact_name])?;
            decode_body_data_rows(&mut rows)
        })
    }

    pub fn devices_containing(&self, needle: &str) -> StoreResult<Vec<Value>> {
        let pattern = format!("%{}%", needle.to_lowercase());
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT body_json FROM facts WHERE fact_type = ?1 AND valid = 1 AND lower(dedup_key) LIKE ?2",
            )?;
            let mut rows = stmt.query(params![DEVICE_FACT_TYPE, pattern])?;
            decode_body_data_rows(&mut rows)
        })
    }

    pub fn entities_by_device(
        &self,
        entity_table: &str,
        device_name: &str,
    ) -> StoreResult<Vec<Value>> {
        let ftype = entity_fact_type(entity_table);
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT body_json FROM facts
                 WHERE fact_type = ?1 AND valid = 1 AND title = ?2
                 ORDER BY dedup_key ASC",
            )?;
            let mut rows = stmt.query(params![ftype, device_name])?;
            decode_body_data_rows(&mut rows)
        })
    }

    pub fn entities_by_field(
        &self,
        entity_table: &str,
        column: &str,
        value: &str,
    ) -> StoreResult<Vec<Value>> {
        let ftype = entity_fact_type(entity_table);
        if !matches!(column, "address" | "entity_key" | "name") {
            return Err(StoreError::invalid_input(format!(
                "Unsupported entity lookup column: {column}"
            )));
        }
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT dedup_key, body_json FROM facts WHERE fact_type = ?1 AND valid = 1",
            )?;
            let mut rows = stmt.query(params![ftype])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                let entity_key: String = row.get(0)?;
                let body_raw: String = row.get(1)?;
                let body: Value = serde_json::from_str(&body_raw)?;
                let matched = match column {
                    "entity_key" => entity_key == value,
                    "address" => body.get("address").and_then(Value::as_str) == Some(value),
                    "name" => body.get("name").and_then(Value::as_str) == Some(value),
                    _ => false,
                };
                if matched {
                    out.push(body.get("data").cloned().unwrap_or(Value::Null));
                }
            }
            Ok(out)
        })
    }

    pub fn edges_from(&self, from_id: &str) -> StoreResult<Vec<EdgeRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT fact_type, subject_id, dedup_key, title, body_json, valid
                 FROM facts
                 WHERE fact_type LIKE '__graph:edge:%' AND title = ?1 AND valid = 1
                 ORDER BY subject_id ASC",
            )?;
            let mut rows = stmt.query(params![from_id])?;
            decode_edges(&mut rows)
        })
    }

    pub fn edges_from_including_invalid(&self, from_id: &str) -> StoreResult<Vec<EdgeRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT fact_type, subject_id, dedup_key, title, body_json, valid
                 FROM facts
                 WHERE fact_type LIKE '__graph:edge:%' AND title = ?1
                 ORDER BY subject_id ASC",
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
        let all = self.all_edges_of_kinds(kinds, include_invalid)?;
        let out = all
            .into_iter()
            .filter(|e| frontier.contains(&e.from_id) || frontier.contains(&e.to_id))
            .take(limit)
            .collect();
        Ok(out)
    }

    pub fn all_edges_of_kinds(
        &self,
        kinds: &[String],
        include_invalid: bool,
    ) -> StoreResult<Vec<EdgeRow>> {
        if kinds.is_empty() {
            return Ok(Vec::new());
        }
        let ftypes: Vec<String> = kinds.iter().map(|k| edge_fact_type(k)).collect();
        let placeholders = std::iter::repeat_n("?", ftypes.len())
            .collect::<Vec<_>>()
            .join(",");
        let valid_clause = if include_invalid { "" } else { "AND valid = 1" };
        let sql = format!(
            "SELECT fact_type, subject_id, dedup_key, title, body_json, valid
             FROM facts
             WHERE fact_type IN ({placeholders}) {valid_clause}
             ORDER BY subject_id ASC"
        );
        self.with_conn(|conn| {
            let values: Vec<rusqlite::types::Value> =
                ftypes.into_iter().map(Into::into).collect();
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
            let dev_sql = format!(
                "SELECT subject_id, body_json FROM facts
                 WHERE fact_type = '{DEVICE_FACT_TYPE}' AND valid = 1 AND subject_id IN ({id_placeholders})
                 ORDER BY dedup_key ASC"
            );
            let mut stmt = conn.prepare(&dev_sql)?;
            let mut rows = stmt.query(rusqlite::params_from_iter(ids.iter().cloned()))?;
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let body_raw: String = row.get(1)?;
                let body: Value = serde_json::from_str(&body_raw)?;
                out.push((id, "device".to_owned(), body.get("data").cloned().unwrap_or(Value::Null)));
            }
            for table in entity_tables {
                if *table == "device" {
                    continue;
                }
                let ftype = entity_fact_type(table);
                let ent_sql = format!(
                    "SELECT subject_id, body_json FROM facts
                     WHERE fact_type = ? AND valid = 1 AND subject_id IN ({id_placeholders})
                     ORDER BY dedup_key ASC"
                );
                let mut values: Vec<rusqlite::types::Value> = Vec::with_capacity(ids.len() + 1);
                values.push(ftype.into());
                for id in ids {
                    values.push(id.clone().into());
                }
                let mut stmt = conn.prepare(&ent_sql)?;
                let mut rows = stmt.query(rusqlite::params_from_iter(values))?;
                while let Some(row) = rows.next()? {
                    let id: String = row.get(0)?;
                    let body_raw: String = row.get(1)?;
                    let body: Value = serde_json::from_str(&body_raw)?;
                    out.push((id, (*table).to_owned(), body.get("data").cloned().unwrap_or(Value::Null)));
                }
            }
            Ok(out)
        })
    }
}

fn decode_body_data_rows(rows: &mut rusqlite::Rows<'_>) -> StoreResult<Vec<Value>> {
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let body_raw: String = row.get(0)?;
        let body: Value = serde_json::from_str(&body_raw)?;
        out.push(body.get("data").cloned().unwrap_or(Value::Null));
    }
    Ok(out)
}

fn decode_observations(rows: &mut rusqlite::Rows<'_>) -> StoreResult<Vec<ObservationRow>> {
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let snap_id: String = row.get(0)?;
        let raw_command: Option<String> = row.get(1)?;
        let device_name: Option<String> = row.get(2)?;
        let kind: String = row.get(3)?;
        let collected_at: String = row.get(4)?;
        let payload_json: String = row.get(5)?;
        let env: Value = serde_json::from_str(&payload_json)?;
        let id = env
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| {
                snap_id
                    .strip_prefix(OBS_SNAPSHOT_PREFIX)
                    .unwrap_or(&snap_id)
                    .to_owned()
            });
        out.push(ObservationRow {
            id,
            source_id: raw_command.unwrap_or_default(),
            device_name: device_name.unwrap_or_default(),
            kind,
            collected_at,
            raw: env
                .get("raw")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            normalized: env.get("normalized").filter(|v| !v.is_null()).cloned(),
            canonical: env.get("canonical").filter(|v| !v.is_null()).cloned(),
            evidence: env.get("evidence").filter(|v| !v.is_null()).cloned(),
            normalizer_version: env
                .get("normalizer_version")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
        });
    }
    Ok(out)
}

fn decode_edges(rows: &mut rusqlite::Rows<'_>) -> StoreResult<Vec<EdgeRow>> {
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let ftype: String = row.get(0)?;
        let key: String = row.get(1)?;
        let id: String = row.get(2)?;
        let from_id: String = row.get(3)?;
        let body_raw: String = row.get(4)?;
        let valid_int: i64 = row.get(5)?;
        let body: Value = serde_json::from_str(&body_raw)?;
        let kind = ftype
            .strip_prefix(EDGE_FACT_PREFIX)
            .unwrap_or(&ftype)
            .to_owned();
        out.push(EdgeRow {
            id,
            key,
            kind,
            from_id,
            to_id: body
                .get("to_id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            observation_id: body
                .get("observation_id")
                .and_then(Value::as_str)
                .map(str::to_owned),
            updated_at: body
                .get("updated_at")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            data: body.get("data").filter(|v| !v.is_null()).cloned(),
            valid: valid_int != 0,
        });
    }
    Ok(out)
}
