//! L1/L2 `facts` deduplicating UPSERT, strict DAG `fact_refs`, and stale propagation.

use super::cards::{delete_card_fts_on, sync_fact_fts_on};
use super::types::{
    FactProvenance, FactRefKind, FactRefRow, FactRow, FactSupersedesRow, FactTier,
    FactUpsertOutcome, NewFactInput,
};
use crate::error::{StoreError, StoreResult};
use crate::SqliteStore;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeSet, HashSet, VecDeque};

impl SqliteStore {
    /// Upserts a deterministic or user-input fact with strict DAG reference checks.
    ///
    /// - If a `valid = 1` fact with identical `(fact_type, subject_id, dedup_key)` and
    ///   identical content exists, increments `seen_count`, updates `last_seen_at`,
    ///   clears `stale = 0`, and returns `FactUpsertOutcome::Deduplicated`.
    /// - If content differs, soft-invalidates the prior row(s) (`valid = 0`), propagates
    ///   `stale = 1` to dependents, inserts the new row, and returns `Replaced`.
    /// - Otherwise inserts the new row and returns `Inserted`.
    pub fn upsert_fact(
        &self,
        input: &NewFactInput,
        refs: &[FactRefRow],
    ) -> StoreResult<FactUpsertOutcome> {
        self.with_transaction(|conn| {
            validate_fact_refs_on(conn, &input.fact_id, input.tier, refs)?;
            let anomaly_flags_json = serde_json::to_string(&input.anomaly_flags)?;

            let mut stmt = conn.prepare(
                "SELECT fact_id, tier, provenance, fact_type, subject_id, dedup_key, title,
                        body_json, anomaly_flags_json, seen_count, first_seen_at, last_seen_at,
                        valid, stale
                 FROM facts
                 WHERE fact_type = ?1 AND subject_id = ?2 AND dedup_key = ?3 AND valid = 1
                 ORDER BY last_seen_at DESC, fact_id DESC",
            )?;
            let mut rows =
                stmt.query(params![input.fact_type, input.subject_id, input.dedup_key])?;
            let mut existing = Vec::new();
            while let Some(row) = rows.next()? {
                existing.push(decode_fact_row(row)?);
            }
            drop(rows);
            drop(stmt);

            if let Some(first) = existing.first() {
                let first_flags_json = serde_json::to_string(&first.anomaly_flags)?;
                let same_content = first.tier == input.tier
                    && first.provenance == input.provenance
                    && normalize_fact_title(&first.title) == normalize_fact_title(&input.title)
                    && first.body_json == input.body_json
                    && first_flags_json == anomaly_flags_json;

                if same_content {
                    let new_seen = first.seen_count + 1;
                    conn.execute(
                        "UPDATE facts
                         SET seen_count = ?2, last_seen_at = ?3, stale = 0
                         WHERE fact_id = ?1",
                        params![first.fact_id, new_seen, input.observed_at],
                    )?;
                    if !refs.is_empty() {
                        validate_fact_refs_on(conn, &first.fact_id, first.tier, refs)?;
                        conn.execute(
                            "DELETE FROM fact_refs WHERE parent_fact_id = ?1",
                            params![first.fact_id],
                        )?;
                        insert_fact_refs_on(conn, &first.fact_id, refs)?;
                    }
                    sync_fact_fts_on(
                        conn,
                        &first.fact_id,
                        &input.subject_id,
                        &first.title,
                        &input.fts_keywords,
                    )?;
                    return Ok(FactUpsertOutcome::Deduplicated {
                        fact_id: first.fact_id.clone(),
                        seen_count: new_seen,
                    });
                }

                if existing.iter().any(|row| row.fact_id == input.fact_id) {
                    return Err(StoreError::invalid_input(format!(
                        "replacement fact for '{}' must use a new fact_id",
                        input.fact_id
                    )));
                }

                let mut invalidated_fact_ids = Vec::with_capacity(existing.len());
                let mut staled = BTreeSet::new();
                for old in &existing {
                    conn.execute(
                        "UPDATE facts SET valid = 0 WHERE fact_id = ?1",
                        params![old.fact_id],
                    )?;
                    delete_card_fts_on(conn, &old.fact_id, "live_fact")?;
                    invalidated_fact_ids.push(old.fact_id.clone());
                    for fid in propagate_stale_from_ref_on(conn, FactRefKind::Fact, &old.fact_id)? {
                        staled.insert(fid);
                    }
                }
                insert_fact_row_on(conn, input, &anomaly_flags_json)?;
                insert_fact_refs_on(conn, &input.fact_id, refs)?;
                for old_id in &invalidated_fact_ids {
                    conn.execute(
                        "INSERT OR IGNORE INTO fact_supersedes (new_fact_id, old_fact_id, created_at)
                         VALUES (?1, ?2, ?3)",
                        params![input.fact_id, old_id, input.observed_at],
                    )?;
                }
                sync_fact_fts_on(
                    conn,
                    &input.fact_id,
                    &input.subject_id,
                    &input.title,
                    &input.fts_keywords,
                )?;
                return Ok(FactUpsertOutcome::Replaced {
                    fact_id: input.fact_id.clone(),
                    invalidated_fact_ids,
                    staled_fact_ids: staled.into_iter().collect(),
                });
            }

            insert_fact_row_on(conn, input, &anomaly_flags_json)?;
            insert_fact_refs_on(conn, &input.fact_id, refs)?;
            sync_fact_fts_on(
                conn,
                &input.fact_id,
                &input.subject_id,
                &input.title,
                &input.fts_keywords,
            )?;
            Ok(FactUpsertOutcome::Inserted {
                fact_id: input.fact_id.clone(),
            })
        })
    }

    pub fn add_fact_ref(&self, fact_ref: &FactRefRow) -> StoreResult<()> {
        self.with_transaction(|conn| {
            let tier_raw: Option<i64> = conn
                .query_row(
                    "SELECT tier FROM facts WHERE fact_id = ?1",
                    params![fact_ref.parent_fact_id],
                    |r| r.get(0),
                )
                .optional()?;
            let tier = match tier_raw {
                Some(t) => FactTier::from_db(t)?,
                None => {
                    return Err(StoreError::not_found(format!(
                        "parent fact '{}' not found",
                        fact_ref.parent_fact_id
                    )));
                }
            };
            let single = std::slice::from_ref(fact_ref);
            validate_fact_refs_on(conn, &fact_ref.parent_fact_id, tier, single)?;
            insert_fact_refs_on(conn, &fact_ref.parent_fact_id, single)
        })
    }

    pub fn get_fact(&self, fact_id: &str) -> StoreResult<Option<FactRow>> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT fact_id, tier, provenance, fact_type, subject_id, dedup_key, title,
                            body_json, anomaly_flags_json, seen_count, first_seen_at, last_seen_at,
                            valid, stale
                     FROM facts WHERE fact_id = ?1",
                    params![fact_id],
                    |r| Ok(decode_fact_row(r)),
                )
                .optional()?;
            row.transpose()
        })
    }

    pub fn list_live_facts(
        &self,
        subject_id: Option<&str>,
        limit: usize,
    ) -> StoreResult<Vec<FactRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT fact_id, tier, provenance, fact_type, subject_id, dedup_key, title,
                        body_json, anomaly_flags_json, seen_count, first_seen_at, last_seen_at,
                        valid, stale
                 FROM facts
                 WHERE valid = 1 AND stale = 0
                   AND (?1 IS NULL OR subject_id = ?1)
                   AND NOT EXISTS (
                       SELECT 1 FROM fact_supersedes fs WHERE fs.old_fact_id = facts.fact_id
                   )
                 ORDER BY last_seen_at DESC, fact_id DESC",
            )?;
            let mut rows = stmt.query(params![subject_id])?;
            let mut seen_keys = HashSet::new();
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                let fact = decode_fact_row(row)?;
                let key = (
                    fact.fact_type.clone(),
                    fact.subject_id.clone(),
                    fact.dedup_key.clone(),
                );
                if seen_keys.insert(key) {
                    out.push(fact);
                    if out.len() >= limit {
                        break;
                    }
                }
            }
            Ok(out)
        })
    }

    pub fn list_all_fact_supersedes(&self) -> StoreResult<Vec<FactSupersedesRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT new_fact_id, old_fact_id, created_at
                 FROM fact_supersedes
                 ORDER BY created_at DESC, new_fact_id ASC, old_fact_id ASC",
            )?;
            let mut rows = stmt.query([])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(FactSupersedesRow {
                    new_fact_id: row.get(0)?,
                    old_fact_id: row.get(1)?,
                    created_at: row.get(2)?,
                });
            }
            Ok(out)
        })
    }

    pub fn list_fact_refs(&self, parent_fact_id: &str) -> StoreResult<Vec<FactRefRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT parent_fact_id, ref_kind, ref_id, ref_hash
                 FROM fact_refs
                 WHERE parent_fact_id = ?1
                 ORDER BY ref_kind ASC, ref_id ASC",
            )?;
            let mut rows = stmt.query(params![parent_fact_id])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(FactRefRow {
                    parent_fact_id: row.get(0)?,
                    ref_kind: FactRefKind::from_db(&row.get::<_, String>(1)?)?,
                    ref_id: row.get(2)?,
                    ref_hash: row.get(3)?,
                });
            }
            Ok(out)
        })
    }

    pub fn find_fact_ids_by_snapshot_id(&self, snapshot_id: &str) -> StoreResult<Vec<String>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT f.fact_id
                 FROM fact_refs fr
                 INNER JOIN facts f ON f.fact_id = fr.parent_fact_id
                 WHERE fr.ref_kind = 'canonical'
                   AND fr.ref_id = ?1
                   AND f.valid = 1
                   AND f.stale = 0
                   AND NOT EXISTS (
                       SELECT 1 FROM fact_supersedes fs WHERE fs.old_fact_id = f.fact_id
                   )
                 ORDER BY f.last_seen_at DESC, f.fact_id DESC",
            )?;
            let mut rows = stmt.query(params![snapshot_id])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(row.get::<_, String>(0)?);
            }
            Ok(out)
        })
    }

    pub fn list_facts(&self, include_invalid: bool, limit: usize) -> StoreResult<Vec<FactRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT fact_id, tier, provenance, fact_type, subject_id, dedup_key, title,
                        body_json, anomaly_flags_json, seen_count, first_seen_at, last_seen_at,
                        valid, stale
                 FROM facts
                 WHERE (?1 = 1 OR valid = 1)
                 ORDER BY last_seen_at DESC, fact_id DESC
                 LIMIT ?2",
            )?;
            let flag = if include_invalid { 1i64 } else { 0i64 };
            let mut rows = stmt.query(params![flag, limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_fact_row(row)?);
            }
            Ok(out)
        })
    }

    /// Returns all generations (newest first, including invalidated/stale rows)
    /// for a given `(fact_type, subject_id, dedup_key)` key.
    pub fn list_fact_history(
        &self,
        fact_type: &str,
        subject_id: &str,
        dedup_key: &str,
        limit: usize,
    ) -> StoreResult<Vec<FactRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT fact_id, tier, provenance, fact_type, subject_id, dedup_key, title,
                        body_json, anomaly_flags_json, seen_count, first_seen_at, last_seen_at,
                        valid, stale
                 FROM facts
                 WHERE fact_type = ?1 AND subject_id = ?2 AND dedup_key = ?3
                 ORDER BY last_seen_at DESC, fact_id DESC
                 LIMIT ?4",
            )?;
            let mut rows = stmt.query(params![fact_type, subject_id, dedup_key, limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_fact_row(row)?);
            }
            Ok(out)
        })
    }

    pub fn list_all_fact_refs(&self) -> StoreResult<Vec<FactRefRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT parent_fact_id, ref_kind, ref_id, ref_hash
                 FROM fact_refs
                 ORDER BY parent_fact_id ASC, ref_kind ASC, ref_id ASC",
            )?;
            let mut rows = stmt.query([])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(FactRefRow {
                    parent_fact_id: row.get(0)?,
                    ref_kind: FactRefKind::from_db(&row.get::<_, String>(1)?)?,
                    ref_id: row.get(2)?,
                    ref_hash: row.get(3)?,
                });
            }
            Ok(out)
        })
    }

    /// Soft-invalidates a fact (`valid = 0`), removes it from `cards_fts`, and
    /// propagates `stale = 1` transitively to dependent facts.
    pub fn invalidate_fact(&self, fact_id: &str) -> StoreResult<Vec<String>> {
        self.with_transaction(|conn| {
            let changed = conn.execute(
                "UPDATE facts SET valid = 0 WHERE fact_id = ?1 AND valid = 1",
                params![fact_id],
            )?;
            if changed == 0 {
                let exists: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM facts WHERE fact_id = ?1)",
                    params![fact_id],
                    |r| r.get(0),
                )?;
                if !exists {
                    return Err(StoreError::not_found(format!("fact '{fact_id}' not found")));
                }
                return Ok(Vec::new());
            }
            delete_card_fts_on(conn, fact_id, "live_fact")?;
            propagate_stale_from_ref_on(conn, FactRefKind::Fact, fact_id)
        })
    }

    /// Reverse-traverses `fact_refs` starting at `(ref_kind, ref_id)` and marks all
    /// reachable `valid = 1` dependent facts `stale = 1`.
    pub fn propagate_stale_from_ref(
        &self,
        ref_kind: FactRefKind,
        ref_id: &str,
    ) -> StoreResult<Vec<String>> {
        self.with_transaction(|conn| propagate_stale_from_ref_on(conn, ref_kind, ref_id))
    }
}

fn validate_fact_refs_on(
    conn: &Connection,
    parent_fact_id: &str,
    parent_tier: FactTier,
    refs: &[FactRefRow],
) -> StoreResult<()> {
    for r in refs {
        if r.ref_kind == FactRefKind::Fact && r.ref_id == parent_fact_id {
            return Err(StoreError::invalid_input(format!(
                "fact '{parent_fact_id}' cannot reference itself"
            )));
        }
        match (parent_tier, r.ref_kind) {
            (FactTier::L1, FactRefKind::Fact) => {
                return Err(StoreError::invalid_input(format!(
                    "L1 fact '{parent_fact_id}' can only reference canonical snapshots, not fact '{}'",
                    r.ref_id
                )));
            }
            (_, FactRefKind::Canonical) => {
                let exists: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM canonical_snapshots WHERE snapshot_id = ?1)",
                    params![r.ref_id],
                    |row| row.get(0),
                )?;
                if !exists {
                    return Err(StoreError::not_found(format!(
                        "referenced canonical snapshot '{}' not found",
                        r.ref_id
                    )));
                }
            }
            (FactTier::L2, FactRefKind::Fact) => {
                let target_tier_raw: Option<i64> = conn
                    .query_row(
                        "SELECT tier FROM facts WHERE fact_id = ?1",
                        params![r.ref_id],
                        |row| row.get(0),
                    )
                    .optional()?;
                let target_tier = match target_tier_raw {
                    Some(t) => FactTier::from_db(t)?,
                    None => {
                        return Err(StoreError::not_found(format!(
                            "referenced fact '{}' not found",
                            r.ref_id
                        )));
                    }
                };
                if target_tier != FactTier::L1 {
                    return Err(StoreError::invalid_input(format!(
                        "L2 fact '{parent_fact_id}' can only reference L1 facts or canonical snapshots, not L2 fact '{}'",
                        r.ref_id
                    )));
                }
            }
        }
    }
    Ok(())
}

pub(super) fn propagate_stale_from_ref_on(
    conn: &Connection,
    ref_kind: FactRefKind,
    ref_id: &str,
) -> StoreResult<Vec<String>> {
    let mut queue = VecDeque::new();
    queue.push_back((ref_kind, ref_id.to_owned()));
    let mut visited = HashSet::new();
    let mut newly_staled = BTreeSet::new();

    while let Some((kind, id)) = queue.pop_front() {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT parent_fact_id FROM fact_refs WHERE ref_kind = ?1 AND ref_id = ?2",
        )?;
        let parents: Vec<String> = stmt
            .query_map(params![kind.as_str(), id], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);

        for parent_id in parents {
            if visited.insert(parent_id.clone()) {
                let changed = conn.execute(
                    "UPDATE facts SET stale = 1 WHERE fact_id = ?1 AND valid = 1 AND stale = 0",
                    params![parent_id],
                )?;
                if changed > 0 {
                    delete_card_fts_on(conn, &parent_id, "live_fact")?;
                    newly_staled.insert(parent_id.clone());
                }
                queue.push_back((FactRefKind::Fact, parent_id));
            }
        }
    }

    Ok(newly_staled.into_iter().collect())
}

fn insert_fact_row_on(
    conn: &Connection,
    input: &NewFactInput,
    anomaly_flags_json: &str,
) -> StoreResult<()> {
    conn.execute(
        "INSERT INTO facts (
            fact_id, tier, provenance, fact_type, subject_id, dedup_key, title,
            body_json, anomaly_flags_json, seen_count, first_seen_at, last_seen_at,
            valid, stale
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1, ?10, ?10, 1, 0)",
        params![
            input.fact_id,
            input.tier.as_i64(),
            input.provenance.as_str(),
            input.fact_type,
            input.subject_id,
            input.dedup_key,
            input.title,
            input.body_json,
            anomaly_flags_json,
            input.observed_at,
        ],
    )
    .map_err(|e| StoreError::sqlite(format!("Failed to insert fact: {e}")))?;
    Ok(())
}

fn insert_fact_refs_on(
    conn: &Connection,
    parent_fact_id: &str,
    refs: &[FactRefRow],
) -> StoreResult<()> {
    for r in refs {
        conn.execute(
            "INSERT OR REPLACE INTO fact_refs (parent_fact_id, ref_kind, ref_id, ref_hash)
             VALUES (?1, ?2, ?3, ?4)",
            params![parent_fact_id, r.ref_kind.as_str(), r.ref_id, r.ref_hash],
        )?;
    }
    Ok(())
}

/// Strips a leading `[<id>] ` prefix and trailing ` (<age>)` suffix so facts
/// whose generated `fact_id` or age label changed can still be deduplicated.
pub(super) fn normalize_fact_title(title: &str) -> &str {
    let trimmed = title.trim();
    let without_prefix = if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some(close_idx) = rest.find(']') {
            let inner = &rest[..close_idx];
            if !inner.is_empty() && !inner.chars().any(char::is_whitespace) {
                rest[close_idx + 1..].trim_start()
            } else {
                trimmed
            }
        } else {
            trimmed
        }
    } else {
        trimmed
    };
    if let Some(open_idx) = without_prefix.rfind(" (") {
        let suffix = &without_prefix[open_idx + 2..];
        if let Some(inner) = suffix.strip_suffix(')') {
            let is_age = inner == "0s ago"
                || inner == "now"
                || inner.ends_with("s ago")
                || inner.ends_with("m ago")
                || inner.ends_with("h ago")
                || inner.ends_with("d ago");
            if is_age {
                return without_prefix[..open_idx].trim_end();
            }
        }
    }
    without_prefix
}

fn decode_fact_row(row: &rusqlite::Row<'_>) -> StoreResult<FactRow> {
    let tier_raw: i64 = row.get(1)?;
    let provenance_raw: String = row.get(2)?;
    let flags_json: String = row.get(8)?;
    let valid_int: i64 = row.get(12)?;
    let stale_int: i64 = row.get(13)?;
    let anomaly_flags: Vec<String> = serde_json::from_str(&flags_json)?;
    Ok(FactRow {
        fact_id: row.get(0)?,
        tier: FactTier::from_db(tier_raw)?,
        provenance: FactProvenance::from_db(&provenance_raw)?,
        fact_type: row.get(3)?,
        subject_id: row.get(4)?,
        dedup_key: row.get(5)?,
        title: row.get(6)?,
        body_json: row.get(7)?,
        anomaly_flags,
        seen_count: row.get(9)?,
        first_seen_at: row.get(10)?,
        last_seen_at: row.get(11)?,
        valid: valid_int != 0,
        stale: stale_int != 0,
    })
}
