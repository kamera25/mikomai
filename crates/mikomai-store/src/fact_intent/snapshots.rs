//! Append-only L0 `canonical_snapshots` persistence and coverage checks.

use super::facts::propagate_stale_from_ref_on;
use super::types::{CanonicalSnapshotRow, FactRefKind, ObservationCoverage, SnapshotStatus};
use crate::error::{StoreError, StoreResult};
use crate::SqliteStore;
use rusqlite::{params, OptionalExtension};
use std::collections::BTreeSet;

impl SqliteStore {
    /// Appends a new canonical snapshot without overwriting prior versions.
    ///
    /// - If the latest `valid = 1` snapshot for the same `(device_id, source_kind)`
    ///   matches `raw_command`, `status`, `content_hash`, and `payload_json`,
    ///   no new row is created: `seen_count` is incremented, `last_seen_at` (and TTL
    ///   window) is extended, and no stale propagation occurs.
    /// - Otherwise, existing `valid = 1` snapshots for `(device_id, source_kind)` are
    ///   soft-invalidated (`valid = 0`), stale propagation runs for each, and the
    ///   new snapshot row is inserted.
    ///
    /// Returns the sorted deduplicated list of `fact_id`s newly marked `stale = 1`.
    pub fn append_canonical_snapshot(
        &self,
        row: &CanonicalSnapshotRow,
    ) -> StoreResult<Vec<String>> {
        let (_effective_id, _deduplicated, staled) =
            self.append_or_dedup_canonical_snapshot(row)?;
        Ok(staled)
    }

    /// Same as [`Self::append_canonical_snapshot`], returning
    /// `(effective_snapshot_id, was_deduplicated, staled_fact_ids)`.
    pub fn append_or_dedup_canonical_snapshot(
        &self,
        row: &CanonicalSnapshotRow,
    ) -> StoreResult<(String, bool, Vec<String>)> {
        self.with_transaction(|conn| {
            let mut stmt = conn.prepare(
                "SELECT snapshot_id, raw_command, status, content_hash, payload_json, seen_count, ttl_sec
                 FROM canonical_snapshots
                 WHERE device_id IS ?1 AND source_kind = ?2 AND valid = 1
                 ORDER BY last_seen_at DESC, snapshot_id DESC",
            )?;
            type ExistingSnapshotRow = (String, Option<String>, String, String, String, i64, i64);
            let existing: Vec<ExistingSnapshotRow> = stmt
                .query_map(params![row.device_id, row.source_kind], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            if let Some((old_id, old_cmd, old_status, old_hash, old_payload, old_seen, old_ttl)) =
                existing.first()
            {
                let same_content = old_cmd.as_deref() == row.raw_command.as_deref()
                    && old_status == row.status.as_str()
                    && old_hash == &row.content_hash
                    && old_payload == &row.payload_json;
                if same_content {
                    let new_ttl = (*old_ttl).max(row.ttl_sec);
                    conn.execute(
                        "UPDATE canonical_snapshots
                         SET seen_count = ?2, last_seen_at = ?3, ttl_sec = ?4
                         WHERE snapshot_id = ?1",
                        params![old_id, old_seen + 1, row.observed_at, new_ttl],
                    )?;
                    return Ok((old_id.clone(), true, Vec::new()));
                }
            }

            let mut staled = BTreeSet::new();
            if !existing.is_empty() {
                conn.execute(
                    "UPDATE canonical_snapshots SET valid = 0
                     WHERE device_id IS ?1 AND source_kind = ?2 AND valid = 1",
                    params![row.device_id, row.source_kind],
                )?;
                for (old_id, ..) in &existing {
                    for fid in propagate_stale_from_ref_on(conn, FactRefKind::Canonical, old_id)? {
                        staled.insert(fid);
                    }
                }
            }

            conn.execute(
                "INSERT INTO canonical_snapshots (
                    snapshot_id, device_id, source_kind, status, content_hash,
                    payload_json, raw_command, observed_at, seen_count, last_seen_at,
                    ttl_sec, valid
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?8, ?9, 1)",
                params![
                    row.snapshot_id,
                    row.device_id,
                    row.source_kind,
                    row.status.as_str(),
                    row.content_hash,
                    row.payload_json,
                    row.raw_command,
                    row.observed_at,
                    row.ttl_sec,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to insert canonical snapshot: {e}")))?;

            Ok((row.snapshot_id.clone(), false, staled.into_iter().collect()))
        })
    }

    pub fn get_canonical_snapshot(
        &self,
        snapshot_id: &str,
    ) -> StoreResult<Option<CanonicalSnapshotRow>> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT snapshot_id, device_id, source_kind, status, content_hash,
                            payload_json, raw_command, observed_at, ttl_sec, valid
                     FROM canonical_snapshots WHERE snapshot_id = ?1",
                    params![snapshot_id],
                    |r| Ok(decode_snapshot_row(r)),
                )
                .optional()?;
            row.transpose()
        })
    }

    pub fn latest_canonical_snapshot(
        &self,
        device_id: Option<&str>,
        source_kind: &str,
    ) -> StoreResult<Option<CanonicalSnapshotRow>> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT snapshot_id, device_id, source_kind, status, content_hash,
                            payload_json, raw_command, observed_at, ttl_sec, valid
                     FROM canonical_snapshots
                     WHERE device_id IS ?1 AND source_kind = ?2 AND valid = 1
                       AND snapshot_id NOT LIKE 'obs-%'
                     ORDER BY last_seen_at DESC, snapshot_id DESC
                     LIMIT 1",
                    params![device_id, source_kind],
                    |r| Ok(decode_snapshot_row(r)),
                )
                .optional()?;
            row.transpose()
        })
    }

    /// Distinguishes `observed_empty` from `unobserved` for a `(device_id, source_kind)`.
    pub fn check_observation_coverage(
        &self,
        device_id: Option<&str>,
        source_kind: &str,
    ) -> StoreResult<ObservationCoverage> {
        match self.latest_canonical_snapshot(device_id, source_kind)? {
            None => Ok(ObservationCoverage::Unobserved),
            Some(row) => match row.status {
                SnapshotStatus::ObservedData => Ok(ObservationCoverage::ObservedData(row)),
                SnapshotStatus::ObservedEmpty => Ok(ObservationCoverage::ObservedEmpty(row)),
                SnapshotStatus::Error => Ok(ObservationCoverage::Error(row)),
            },
        }
    }

    pub fn list_canonical_snapshots(
        &self,
        include_invalid: bool,
        limit: usize,
    ) -> StoreResult<Vec<CanonicalSnapshotRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT snapshot_id, device_id, source_kind, status, content_hash,
                        payload_json, raw_command, observed_at, ttl_sec, valid
                 FROM canonical_snapshots
                 WHERE (?1 = 1 OR valid = 1)
                   AND snapshot_id NOT LIKE 'obs-%'
                 ORDER BY last_seen_at DESC, snapshot_id DESC
                 LIMIT ?2",
            )?;
            let flag = if include_invalid { 1i64 } else { 0i64 };
            let mut rows = stmt.query(params![flag, limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_snapshot_row(row)?);
            }
            Ok(out)
        })
    }

    /// Returns chronological snapshot history (newest first, including invalidated rows)
    /// for `(device_id, source_kind)` and optionally filtered by `raw_command`.
    pub fn list_canonical_snapshot_history(
        &self,
        device_id: Option<&str>,
        source_kind: &str,
        raw_command: Option<&str>,
        limit: usize,
    ) -> StoreResult<Vec<CanonicalSnapshotRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT snapshot_id, device_id, source_kind, status, content_hash,
                        payload_json, raw_command, observed_at, ttl_sec, valid
                 FROM canonical_snapshots
                 WHERE device_id IS ?1 AND source_kind = ?2
                   AND snapshot_id NOT LIKE 'obs-%'
                   AND (?3 IS NULL OR raw_command = ?3)
                 ORDER BY observed_at DESC, snapshot_id DESC
                 LIMIT ?4",
            )?;
            let mut rows =
                stmt.query(params![device_id, source_kind, raw_command, limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_snapshot_row(row)?);
            }
            Ok(out)
        })
    }

    /// Soft-invalidates a canonical snapshot (`valid = 0`) and propagates `stale = 1`
    /// transitively to dependent facts.
    pub fn invalidate_canonical_snapshot(&self, snapshot_id: &str) -> StoreResult<Vec<String>> {
        self.with_transaction(|conn| {
            let changed = conn.execute(
                "UPDATE canonical_snapshots SET valid = 0 WHERE snapshot_id = ?1 AND valid = 1",
                params![snapshot_id],
            )?;
            if changed == 0 {
                let exists: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM canonical_snapshots WHERE snapshot_id = ?1)",
                    params![snapshot_id],
                    |r| r.get(0),
                )?;
                if !exists {
                    return Err(StoreError::not_found(format!(
                        "canonical snapshot '{snapshot_id}' not found"
                    )));
                }
                return Ok(Vec::new());
            }
            propagate_stale_from_ref_on(conn, FactRefKind::Canonical, snapshot_id)
        })
    }
}

fn decode_snapshot_row(row: &rusqlite::Row<'_>) -> StoreResult<CanonicalSnapshotRow> {
    let status_raw: String = row.get(3)?;
    let valid_int: i64 = row.get(9)?;
    Ok(CanonicalSnapshotRow {
        snapshot_id: row.get(0)?,
        device_id: row.get(1)?,
        source_kind: row.get(2)?,
        status: SnapshotStatus::from_db(&status_raw)?,
        content_hash: row.get(4)?,
        payload_json: row.get(5)?,
        raw_command: row.get(6)?,
        observed_at: row.get(7)?,
        ttl_sec: row.get(8)?,
        valid: valid_int != 0,
    })
}
