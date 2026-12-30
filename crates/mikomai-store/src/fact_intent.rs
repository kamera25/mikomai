//! DB-driven (ARTEX-based) persistence for runs, canonical snapshots,
//! tiered deterministic facts, strict DAG `fact_refs`, lane-routed intents,
//! episodic cards, and FTS5 card search.

use crate::error::{StoreError, StoreResult};
use crate::rag::build_fts5_query;
use crate::SqliteStore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    WaitingChoice,
    WaitingApproval,
    Completed,
    Failed,
    Cancelled,
}

impl RunStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::WaitingChoice => "waiting_choice",
            Self::WaitingApproval => "waiting_approval",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_db(raw: &str) -> StoreResult<Self> {
        match raw {
            "running" => Ok(Self::Running),
            "waiting_choice" => Ok(Self::WaitingChoice),
            "waiting_approval" => Ok(Self::WaitingApproval),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            other => Err(StoreError::corrupt(format!("unknown run status '{other}'"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRow {
    pub run_id: String,
    pub session_id: String,
    pub user_prompt: String,
    pub status: RunStatus,
    pub step_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotStatus {
    ObservedData,
    ObservedEmpty,
    Error,
}

impl SnapshotStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ObservedData => "observed_data",
            Self::ObservedEmpty => "observed_empty",
            Self::Error => "error",
        }
    }

    pub fn from_db(raw: &str) -> StoreResult<Self> {
        match raw {
            "observed_data" => Ok(Self::ObservedData),
            "observed_empty" => Ok(Self::ObservedEmpty),
            "error" => Ok(Self::Error),
            other => Err(StoreError::corrupt(format!(
                "unknown snapshot status '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalSnapshotRow {
    pub snapshot_id: String,
    pub device_id: Option<String>,
    pub source_kind: String,
    pub status: SnapshotStatus,
    pub content_hash: String,
    pub payload_json: String,
    pub raw_command: Option<String>,
    pub observed_at: String,
    pub ttl_sec: i64,
    pub valid: bool,
}

/// Distinguishes explicitly observed empty results from completely unobserved sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObservationCoverage {
    ObservedData(CanonicalSnapshotRow),
    ObservedEmpty(CanonicalSnapshotRow),
    Error(CanonicalSnapshotRow),
    Unobserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FactTier {
    L1 = 1,
    L2 = 2,
}

impl FactTier {
    pub fn as_i64(&self) -> i64 {
        match self {
            Self::L1 => 1,
            Self::L2 => 2,
        }
    }

    pub fn from_db(raw: i64) -> StoreResult<Self> {
        match raw {
            1 => Ok(Self::L1),
            2 => Ok(Self::L2),
            other => Err(StoreError::corrupt(format!("unknown fact tier '{other}'"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactProvenance {
    Deterministic,
    UserInput,
}

impl FactProvenance {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Deterministic => "deterministic",
            Self::UserInput => "user_input",
        }
    }

    pub fn from_db(raw: &str) -> StoreResult<Self> {
        match raw {
            "deterministic" => Ok(Self::Deterministic),
            "user_input" => Ok(Self::UserInput),
            other => Err(StoreError::corrupt(format!(
                "unknown fact provenance '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactRow {
    pub fact_id: String,
    pub tier: FactTier,
    pub provenance: FactProvenance,
    pub fact_type: String,
    pub subject_id: String,
    pub dedup_key: String,
    pub title: String,
    pub body_json: String,
    pub anomaly_flags: Vec<String>,
    pub seen_count: i64,
    pub first_seen_at: String,
    pub last_seen_at: String,
    pub valid: bool,
    pub stale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFactInput {
    pub fact_id: String,
    pub tier: FactTier,
    pub provenance: FactProvenance,
    pub fact_type: String,
    pub subject_id: String,
    pub dedup_key: String,
    pub title: String,
    pub body_json: String,
    pub anomaly_flags: Vec<String>,
    pub observed_at: String,
    pub fts_keywords: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactUpsertOutcome {
    Inserted {
        fact_id: String,
    },
    Deduplicated {
        fact_id: String,
        seen_count: i64,
    },
    Replaced {
        fact_id: String,
        invalidated_fact_ids: Vec<String>,
        staled_fact_ids: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactRefKind {
    Canonical,
    Fact,
}

impl FactRefKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Canonical => "canonical",
            Self::Fact => "fact",
        }
    }

    pub fn from_db(raw: &str) -> StoreResult<Self> {
        match raw {
            "canonical" => Ok(Self::Canonical),
            "fact" => Ok(Self::Fact),
            other => Err(StoreError::corrupt(format!(
                "unknown fact_ref kind '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactRefRow {
    pub parent_fact_id: String,
    pub ref_kind: FactRefKind,
    pub ref_id: String,
    pub ref_hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentLane {
    LocalDb,
    StatelessIo,
    SessionIo,
    WriteGate,
}

impl IntentLane {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::LocalDb => "local_db",
            Self::StatelessIo => "stateless_io",
            Self::SessionIo => "session_io",
            Self::WriteGate => "write_gate",
        }
    }

    pub fn from_db(raw: &str) -> StoreResult<Self> {
        match raw {
            "local_db" => Ok(Self::LocalDb),
            "stateless_io" => Ok(Self::StatelessIo),
            "session_io" => Ok(Self::SessionIo),
            "write_gate" => Ok(Self::WriteGate),
            other => Err(StoreError::corrupt(format!(
                "unknown intent lane '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentStatus {
    Queued,
    Running,
    Succeeded,
    Failed,
    BlockedApproval,
    Cancelled,
}

impl IntentStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::BlockedApproval => "blocked_approval",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_db(raw: &str) -> StoreResult<Self> {
        match raw {
            "queued" => Ok(Self::Queued),
            "running" => Ok(Self::Running),
            "succeeded" => Ok(Self::Succeeded),
            "failed" => Ok(Self::Failed),
            "blocked_approval" => Ok(Self::BlockedApproval),
            "cancelled" => Ok(Self::Cancelled),
            other => Err(StoreError::corrupt(format!(
                "unknown intent status '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentRow {
    pub intent_id: String,
    pub run_id: String,
    pub lane: IntentLane,
    pub tool_kind: String,
    pub device_id: Option<String>,
    pub params_json: String,
    pub status: IntentStatus,
    pub result_fact_ids: Vec<String>,
    pub error_summary: Option<String>,
    pub created_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpisodicCardRow {
    pub card_id: String,
    pub run_id: String,
    pub subject_entities: Vec<String>,
    pub title: String,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardFtsHit {
    pub card_id: String,
    pub card_kind: String,
    pub subject_id: String,
    pub title: String,
    pub rank: f64,
}

impl SqliteStore {
    // -----------------------------------------------------------------------
    // Runs
    // -----------------------------------------------------------------------

    pub fn create_run(&self, row: &RunRow) -> StoreResult<()> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO runs (
                    run_id, session_id, user_prompt, status, step_count, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    row.run_id,
                    row.session_id,
                    row.user_prompt,
                    row.status.as_str(),
                    row.step_count,
                    row.created_at,
                    row.updated_at,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to create run: {e}")))?;
            Ok(())
        })
    }

    pub fn get_run(&self, run_id: &str) -> StoreResult<Option<RunRow>> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT run_id, session_id, user_prompt, status, step_count, created_at, updated_at
                     FROM runs WHERE run_id = ?1",
                    params![run_id],
                    |r| Ok(decode_run_row(r)),
                )
                .optional()?;
            row.transpose()
        })
    }

    pub fn update_run_status(
        &self,
        run_id: &str,
        status: RunStatus,
        step_count: i64,
        updated_at: &str,
    ) -> StoreResult<()> {
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE runs SET status = ?2, step_count = ?3, updated_at = ?4 WHERE run_id = ?1",
                params![run_id, status.as_str(), step_count, updated_at],
            )?;
            if changed == 0 {
                return Err(StoreError::not_found(format!("run '{run_id}' not found")));
            }
            Ok(())
        })
    }

    pub fn list_runs_for_session(
        &self,
        session_id: &str,
        limit: usize,
    ) -> StoreResult<Vec<RunRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT run_id, session_id, user_prompt, status, step_count, created_at, updated_at
                 FROM runs
                 WHERE session_id = ?1
                 ORDER BY created_at DESC, run_id DESC
                 LIMIT ?2",
            )?;
            let mut rows = stmt.query(params![session_id, limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_run_row(row)?);
            }
            Ok(out)
        })
    }

    // -----------------------------------------------------------------------
    // Canonical Snapshots (L0 append-only)
    // -----------------------------------------------------------------------

    /// Appends a new canonical snapshot without overwriting prior versions.
    /// Existing `valid = 1` snapshots for the same `(device_id, source_kind)`
    /// are soft-invalidated (`valid = 0`) and stale propagation runs for each.
    /// Returns the sorted deduplicated list of `fact_id`s newly marked `stale = 1`.
    pub fn append_canonical_snapshot(
        &self,
        row: &CanonicalSnapshotRow,
    ) -> StoreResult<Vec<String>> {
        self.with_transaction(|conn| {
            let mut stmt = conn.prepare(
                "SELECT snapshot_id FROM canonical_snapshots
                 WHERE device_id IS ?1 AND source_kind = ?2 AND valid = 1",
            )?;
            let old_ids: Vec<String> = stmt
                .query_map(params![row.device_id, row.source_kind], |r| r.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            let mut staled = BTreeSet::new();
            if !old_ids.is_empty() {
                conn.execute(
                    "UPDATE canonical_snapshots SET valid = 0
                     WHERE device_id IS ?1 AND source_kind = ?2 AND valid = 1",
                    params![row.device_id, row.source_kind],
                )?;
                for old_id in &old_ids {
                    for fid in propagate_stale_from_ref_on(conn, FactRefKind::Canonical, old_id)? {
                        staled.insert(fid);
                    }
                }
            }

            conn.execute(
                "INSERT INTO canonical_snapshots (
                    snapshot_id, device_id, source_kind, status, content_hash,
                    payload_json, raw_command, observed_at, ttl_sec, valid
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 1)",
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

            Ok(staled.into_iter().collect())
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
                     ORDER BY observed_at DESC, snapshot_id DESC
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

    // -----------------------------------------------------------------------
    // Facts & Strict DAG fact_refs
    // -----------------------------------------------------------------------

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
                    && first.title == input.title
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
                        &input.title,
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
                 ORDER BY last_seen_at DESC, fact_id DESC
                 LIMIT ?2",
            )?;
            let mut rows = stmt.query(params![subject_id, limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_fact_row(row)?);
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

    // -----------------------------------------------------------------------
    // Intents (DB-driven task queue)
    // -----------------------------------------------------------------------

    pub fn enqueue_intent(&self, row: &IntentRow) -> StoreResult<()> {
        self.with_conn(|conn| insert_intent_on(conn, row))
    }

    pub fn enqueue_intents(&self, rows: &[IntentRow]) -> StoreResult<()> {
        self.with_transaction(|conn| {
            for row in rows {
                insert_intent_on(conn, row)?;
            }
            Ok(())
        })
    }

    pub fn get_intent(&self, intent_id: &str) -> StoreResult<Option<IntentRow>> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT intent_id, run_id, lane, tool_kind, device_id, params_json,
                            status, result_fact_ids_json, error_summary, created_at, finished_at
                     FROM intents WHERE intent_id = ?1",
                    params![intent_id],
                    |r| Ok(decode_intent_row(r)),
                )
                .optional()?;
            row.transpose()
        })
    }

    pub fn list_intents_for_run(
        &self,
        run_id: &str,
        status: Option<IntentStatus>,
    ) -> StoreResult<Vec<IntentRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT intent_id, run_id, lane, tool_kind, device_id, params_json,
                        status, result_fact_ids_json, error_summary, created_at, finished_at
                 FROM intents
                 WHERE run_id = ?1
                   AND (?2 IS NULL OR status = ?2)
                 ORDER BY created_at ASC, intent_id ASC",
            )?;
            let status_str = status.map(|s| s.as_str());
            let mut rows = stmt.query(params![run_id, status_str])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_intent_row(row)?);
            }
            Ok(out)
        })
    }

    pub fn update_intent_status(
        &self,
        intent_id: &str,
        status: IntentStatus,
        result_fact_ids: &[String],
        error_summary: Option<&str>,
        finished_at: Option<&str>,
    ) -> StoreResult<()> {
        let result_fact_ids_json = serde_json::to_string(result_fact_ids)?;
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE intents
                 SET status = ?2, result_fact_ids_json = ?3, error_summary = ?4, finished_at = ?5
                 WHERE intent_id = ?1",
                params![
                    intent_id,
                    status.as_str(),
                    result_fact_ids_json,
                    error_summary,
                    finished_at
                ],
            )?;
            if changed == 0 {
                return Err(StoreError::not_found(format!(
                    "intent '{intent_id}' not found"
                )));
            }
            Ok(())
        })
    }

    // -----------------------------------------------------------------------
    // Episodic Cards & FTS5 Card Search
    // -----------------------------------------------------------------------

    pub fn insert_episodic_card(&self, card: &EpisodicCardRow, keywords: &str) -> StoreResult<()> {
        let subject_entities_json = serde_json::to_string(&card.subject_entities)?;
        let subject_joined = card.subject_entities.join(" ");
        let fts_keywords = if keywords.trim().is_empty() {
            card.summary.as_str()
        } else {
            keywords
        };
        self.with_transaction(|conn| {
            conn.execute(
                "INSERT INTO episodic_cards (
                    card_id, run_id, subject_entities_json, title, summary, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    card.card_id,
                    card.run_id,
                    subject_entities_json,
                    card.title,
                    card.summary,
                    card.created_at,
                ],
            )
            .map_err(|e| StoreError::sqlite(format!("Failed to insert episodic card: {e}")))?;

            delete_card_fts_on(conn, &card.card_id, "past_context")?;
            conn.execute(
                "INSERT INTO cards_fts (card_id, card_kind, subject_id, title, keywords)
                 VALUES (?1, 'past_context', ?2, ?3, ?4)",
                params![card.card_id, subject_joined, card.title, fts_keywords],
            )?;
            Ok(())
        })
    }

    pub fn get_episodic_card(&self, card_id: &str) -> StoreResult<Option<EpisodicCardRow>> {
        self.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT card_id, run_id, subject_entities_json, title, summary, created_at
                     FROM episodic_cards WHERE card_id = ?1",
                    params![card_id],
                    |r| Ok(decode_episodic_card_row(r)),
                )
                .optional()?;
            row.transpose()
        })
    }

    pub fn list_recent_episodic_cards(&self, limit: usize) -> StoreResult<Vec<EpisodicCardRow>> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT card_id, run_id, subject_entities_json, title, summary, created_at
                 FROM episodic_cards
                 ORDER BY created_at DESC, card_id DESC
                 LIMIT ?1",
            )?;
            let mut rows = stmt.query(params![limit as i64])?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                out.push(decode_episodic_card_row(row)?);
            }
            Ok(out)
        })
    }

    /// Searches live facts (`valid = 1 AND stale = 0`) and episodic cards using FTS5 BM25.
    pub fn search_cards_fts(&self, query: &str, limit: usize) -> StoreResult<Vec<CardFtsHit>> {
        let Some(fts_query) = build_fts5_query(query) else {
            return Ok(Vec::new());
        };
        if limit == 0 {
            return Ok(Vec::new());
        }
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT cards_fts.card_id, cards_fts.card_kind, cards_fts.subject_id,
                        cards_fts.title, bm25(cards_fts) AS rank
                 FROM cards_fts
                 LEFT JOIN facts
                     ON cards_fts.card_kind = 'live_fact' AND facts.fact_id = cards_fts.card_id
                 LEFT JOIN episodic_cards
                     ON cards_fts.card_kind = 'past_context' AND episodic_cards.card_id = cards_fts.card_id
                 WHERE cards_fts MATCH ?1
                   AND (
                       (cards_fts.card_kind = 'live_fact' AND facts.fact_id IS NOT NULL AND facts.valid = 1 AND facts.stale = 0)
                       OR (cards_fts.card_kind = 'past_context' AND episodic_cards.card_id IS NOT NULL)
                   )
                 ORDER BY rank ASC, cards_fts.card_id ASC
                 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![fts_query, limit as i64], |r| {
                Ok(CardFtsHit {
                    card_id: r.get(0)?,
                    card_kind: r.get(1)?,
                    subject_id: r.get(2)?,
                    title: r.get(3)?,
                    rank: r.get(4)?,
                })
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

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

fn propagate_stale_from_ref_on(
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

fn sync_fact_fts_on(
    conn: &Connection,
    fact_id: &str,
    subject_id: &str,
    title: &str,
    keywords: &str,
) -> StoreResult<()> {
    delete_card_fts_on(conn, fact_id, "live_fact")?;
    conn.execute(
        "INSERT INTO cards_fts (card_id, card_kind, subject_id, title, keywords)
         VALUES (?1, 'live_fact', ?2, ?3, ?4)",
        params![fact_id, subject_id, title, keywords],
    )?;
    Ok(())
}

fn delete_card_fts_on(conn: &Connection, card_id: &str, card_kind: &str) -> StoreResult<()> {
    conn.execute(
        "DELETE FROM cards_fts WHERE card_id = ?1 AND card_kind = ?2",
        params![card_id, card_kind],
    )?;
    Ok(())
}

fn insert_intent_on(conn: &Connection, row: &IntentRow) -> StoreResult<()> {
    let result_fact_ids_json = serde_json::to_string(&row.result_fact_ids)?;
    conn.execute(
        "INSERT INTO intents (
            intent_id, run_id, lane, tool_kind, device_id, params_json,
            status, result_fact_ids_json, error_summary, created_at, finished_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            row.intent_id,
            row.run_id,
            row.lane.as_str(),
            row.tool_kind,
            row.device_id,
            row.params_json,
            row.status.as_str(),
            result_fact_ids_json,
            row.error_summary,
            row.created_at,
            row.finished_at,
        ],
    )
    .map_err(|e| StoreError::sqlite(format!("Failed to insert intent: {e}")))?;
    Ok(())
}

fn decode_run_row(row: &rusqlite::Row<'_>) -> StoreResult<RunRow> {
    let status_raw: String = row.get(3)?;
    Ok(RunRow {
        run_id: row.get(0)?,
        session_id: row.get(1)?,
        user_prompt: row.get(2)?,
        status: RunStatus::from_db(&status_raw)?,
        step_count: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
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

fn decode_intent_row(row: &rusqlite::Row<'_>) -> StoreResult<IntentRow> {
    let lane_raw: String = row.get(2)?;
    let status_raw: String = row.get(6)?;
    let result_ids_json: String = row.get(7)?;
    let result_fact_ids: Vec<String> = serde_json::from_str(&result_ids_json)?;
    Ok(IntentRow {
        intent_id: row.get(0)?,
        run_id: row.get(1)?,
        lane: IntentLane::from_db(&lane_raw)?,
        tool_kind: row.get(3)?,
        device_id: row.get(4)?,
        params_json: row.get(5)?,
        status: IntentStatus::from_db(&status_raw)?,
        result_fact_ids,
        error_summary: row.get(8)?,
        created_at: row.get(9)?,
        finished_at: row.get(10)?,
    })
}

fn decode_episodic_card_row(row: &rusqlite::Row<'_>) -> StoreResult<EpisodicCardRow> {
    let entities_json: String = row.get(2)?;
    let subject_entities: Vec<String> = serde_json::from_str(&entities_json)?;
    Ok(EpisodicCardRow {
        card_id: row.get(0)?,
        run_id: row.get(1)?,
        subject_entities,
        title: row.get(3)?,
        summary: row.get(4)?,
        created_at: row.get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_run(run_id: &str) -> RunRow {
        RunRow {
            run_id: run_id.into(),
            session_id: "sess-1".into(),
            user_prompt: "198.51.100.20 の経路と収容ポートを確認して".into(),
            status: RunStatus::Running,
            step_count: 0,
            created_at: "2026-12-30T10:00:00Z".into(),
            updated_at: "2026-12-30T10:00:00Z".into(),
        }
    }

    fn sample_snapshot(
        snapshot_id: &str,
        device_id: Option<&str>,
        source_kind: &str,
        status: SnapshotStatus,
        hash: &str,
        payload: &str,
        observed_at: &str,
    ) -> CanonicalSnapshotRow {
        CanonicalSnapshotRow {
            snapshot_id: snapshot_id.into(),
            device_id: device_id.map(str::to_owned),
            source_kind: source_kind.into(),
            status,
            content_hash: hash.into(),
            payload_json: payload.into(),
            raw_command: Some("show ip route".into()),
            observed_at: observed_at.into(),
            ttl_sec: 300,
            valid: true,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sample_fact(
        fact_id: &str,
        tier: FactTier,
        fact_type: &str,
        subject_id: &str,
        dedup_key: &str,
        title: &str,
        body_json: &str,
        observed_at: &str,
    ) -> NewFactInput {
        NewFactInput {
            fact_id: fact_id.into(),
            tier,
            provenance: FactProvenance::Deterministic,
            fact_type: fact_type.into(),
            subject_id: subject_id.into(),
            dedup_key: dedup_key.into(),
            title: title.into(),
            body_json: body_json.into(),
            anomaly_flags: Vec::new(),
            observed_at: observed_at.into(),
            fts_keywords: String::new(),
        }
    }

    #[test]
    fn migration_v6_creates_all_fact_intent_tables() {
        let store = SqliteStore::in_memory().unwrap();
        let tables = store.table_names().unwrap();
        for expected in [
            "runs",
            "canonical_snapshots",
            "facts",
            "fact_refs",
            "intents",
            "episodic_cards",
            "cards_fts",
        ] {
            assert!(
                tables.iter().any(|t| t == expected),
                "missing table {expected}"
            );
        }
    }

    #[test]
    fn runs_lifecycle_roundtrips_and_updates_status() {
        let store = SqliteStore::in_memory().unwrap();
        store.create_run(&sample_run("run-1")).unwrap();
        let loaded = store.get_run("run-1").unwrap().unwrap();
        assert_eq!(loaded.status, RunStatus::Running);
        assert_eq!(loaded.step_count, 0);

        store
            .update_run_status("run-1", RunStatus::Completed, 3, "2026-12-30T10:01:00Z")
            .unwrap();
        let updated = store.get_run("run-1").unwrap().unwrap();
        assert_eq!(updated.status, RunStatus::Completed);
        assert_eq!(updated.step_count, 3);

        let list = store.list_runs_for_session("sess-1", 10).unwrap();
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn observed_empty_is_distinct_from_unobserved_and_append_soft_invalidates() {
        let store = SqliteStore::in_memory().unwrap();

        // Unobserved before any snapshot is recorded
        assert_eq!(
            store
                .check_observation_coverage(Some("R1"), "routing_v6")
                .unwrap(),
            ObservationCoverage::Unobserved
        );

        // Explicit observed_empty snapshot
        store
            .append_canonical_snapshot(&sample_snapshot(
                "snap-v6-empty",
                Some("R1"),
                "routing_v6",
                SnapshotStatus::ObservedEmpty,
                "h1",
                "[]",
                "2026-12-30T10:00:00Z",
            ))
            .unwrap();
        assert!(matches!(
            store
                .check_observation_coverage(Some("R1"), "routing_v6")
                .unwrap(),
            ObservationCoverage::ObservedEmpty(_)
        ));

        // Append observed_data snapshot: old row stays in DB with valid = false
        store
            .append_canonical_snapshot(&sample_snapshot(
                "snap-v6-data",
                Some("R1"),
                "routing_v6",
                SnapshotStatus::ObservedData,
                "h2",
                r#"[{"prefix":"2001:db8::/32"}]"#,
                "2026-12-30T10:01:00Z",
            ))
            .unwrap();
        assert!(matches!(
            store
                .check_observation_coverage(Some("R1"), "routing_v6")
                .unwrap(),
            ObservationCoverage::ObservedData(ref s) if s.snapshot_id == "snap-v6-data"
        ));
        let old = store
            .get_canonical_snapshot("snap-v6-empty")
            .unwrap()
            .unwrap();
        assert!(!old.valid);
    }

    #[test]
    fn fact_upsert_deduplicates_matching_content_and_replaces_changed_content() {
        let store = SqliteStore::in_memory().unwrap();
        store
            .append_canonical_snapshot(&sample_snapshot(
                "snap-1",
                Some("R1"),
                "routing_v4",
                SnapshotStatus::ObservedData,
                "h1",
                r#"[{"prefix":"192.0.2.0/24"}]"#,
                "2026-12-30T10:00:00Z",
            ))
            .unwrap();

        let ref_to_snap = vec![FactRefRow {
            parent_fact_id: "F-1".into(),
            ref_kind: FactRefKind::Canonical,
            ref_id: "snap-1".into(),
            ref_hash: "h1".into(),
        }];

        let first = store
            .upsert_fact(
                &sample_fact(
                    "F-1",
                    FactTier::L1,
                    "routing_summary",
                    "R1",
                    "v4",
                    "[F-1] R1 | routing(v4) | 1件 | 0m ago",
                    r#"{"count":1}"#,
                    "2026-12-30T10:00:00Z",
                ),
                &ref_to_snap,
            )
            .unwrap();
        assert_eq!(
            first,
            FactUpsertOutcome::Inserted {
                fact_id: "F-1".into()
            }
        );

        // Identical content deduplicates and increments seen_count
        let dup = store
            .upsert_fact(
                &sample_fact(
                    "F-1-dup",
                    FactTier::L1,
                    "routing_summary",
                    "R1",
                    "v4",
                    "[F-1] R1 | routing(v4) | 1件 | 0m ago",
                    r#"{"count":1}"#,
                    "2026-12-30T10:02:00Z",
                ),
                &ref_to_snap,
            )
            .unwrap();
        assert_eq!(
            dup,
            FactUpsertOutcome::Deduplicated {
                fact_id: "F-1".into(),
                seen_count: 2
            }
        );
        let row = store.get_fact("F-1").unwrap().unwrap();
        assert_eq!(row.seen_count, 2);
        assert_eq!(row.first_seen_at, "2026-12-30T10:00:00Z");
        assert_eq!(row.last_seen_at, "2026-12-30T10:02:00Z");

        // Changed content invalidates F-1 and inserts F-2
        let replaced = store
            .upsert_fact(
                &sample_fact(
                    "F-2",
                    FactTier::L1,
                    "routing_summary",
                    "R1",
                    "v4",
                    "[F-2] R1 | routing(v4) | 2件 | 0m ago",
                    r#"{"count":2}"#,
                    "2026-12-30T10:03:00Z",
                ),
                &[FactRefRow {
                    parent_fact_id: "F-2".into(),
                    ref_kind: FactRefKind::Canonical,
                    ref_id: "snap-1".into(),
                    ref_hash: "h1".into(),
                }],
            )
            .unwrap();
        assert_eq!(
            replaced,
            FactUpsertOutcome::Replaced {
                fact_id: "F-2".into(),
                invalidated_fact_ids: vec!["F-1".into()],
                staled_fact_ids: vec![],
            }
        );
        assert!(!store.get_fact("F-1").unwrap().unwrap().valid);
        assert!(store.get_fact("F-2").unwrap().unwrap().valid);
    }

    #[test]
    fn fact_refs_enforce_strict_tier_dag_and_reject_missing_targets() {
        let store = SqliteStore::in_memory().unwrap();
        store
            .append_canonical_snapshot(&sample_snapshot(
                "snap-1",
                Some("R1"),
                "arp",
                SnapshotStatus::ObservedData,
                "h1",
                r#"[{"ip":"198.51.100.20","mac":"00:00:5e:00:53:01"}]"#,
                "2026-12-30T10:00:00Z",
            ))
            .unwrap();

        // Missing canonical snapshot rejected
        let err = store
            .upsert_fact(
                &sample_fact(
                    "F-bad-snap",
                    FactTier::L1,
                    "arp_entry",
                    "198.51.100.20",
                    "k",
                    "t",
                    "{}",
                    "2026-12-30T10:00:00Z",
                ),
                &[FactRefRow {
                    parent_fact_id: "F-bad-snap".into(),
                    ref_kind: FactRefKind::Canonical,
                    ref_id: "does-not-exist".into(),
                    ref_hash: "h".into(),
                }],
            )
            .unwrap_err();
        assert_eq!(err.kind, crate::error::StoreErrorKind::NotFound);

        // Valid L1 -> canonical
        store
            .upsert_fact(
                &sample_fact(
                    "L1-a",
                    FactTier::L1,
                    "arp_entry",
                    "198.51.100.20",
                    "a",
                    "L1 a",
                    "{}",
                    "2026-12-30T10:00:00Z",
                ),
                &[FactRefRow {
                    parent_fact_id: "L1-a".into(),
                    ref_kind: FactRefKind::Canonical,
                    ref_id: "snap-1".into(),
                    ref_hash: "h1".into(),
                }],
            )
            .unwrap();

        // L1 -> L1 rejected
        let err = store
            .upsert_fact(
                &sample_fact(
                    "L1-b",
                    FactTier::L1,
                    "arp_entry",
                    "198.51.100.20",
                    "b",
                    "L1 b",
                    "{}",
                    "2026-12-30T10:00:00Z",
                ),
                &[FactRefRow {
                    parent_fact_id: "L1-b".into(),
                    ref_kind: FactRefKind::Fact,
                    ref_id: "L1-a".into(),
                    ref_hash: "h".into(),
                }],
            )
            .unwrap_err();
        assert_eq!(err.kind, crate::error::StoreErrorKind::InvalidInput);

        // Valid L2 -> L1 and L2 -> canonical
        store
            .upsert_fact(
                &sample_fact(
                    "L2-a",
                    FactTier::L2,
                    "diagnosis",
                    "198.51.100.20",
                    "d1",
                    "L2 a",
                    "{}",
                    "2026-12-30T10:00:00Z",
                ),
                &[
                    FactRefRow {
                        parent_fact_id: "L2-a".into(),
                        ref_kind: FactRefKind::Fact,
                        ref_id: "L1-a".into(),
                        ref_hash: "h".into(),
                    },
                    FactRefRow {
                        parent_fact_id: "L2-a".into(),
                        ref_kind: FactRefKind::Canonical,
                        ref_id: "snap-1".into(),
                        ref_hash: "h1".into(),
                    },
                ],
            )
            .unwrap();

        // L2 -> L2 rejected (no L2 chains or cycles)
        let err = store
            .upsert_fact(
                &sample_fact(
                    "L2-b",
                    FactTier::L2,
                    "diagnosis",
                    "198.51.100.20",
                    "d2",
                    "L2 b",
                    "{}",
                    "2026-12-30T10:00:00Z",
                ),
                &[FactRefRow {
                    parent_fact_id: "L2-b".into(),
                    ref_kind: FactRefKind::Fact,
                    ref_id: "L2-a".into(),
                    ref_hash: "h".into(),
                }],
            )
            .unwrap_err();
        assert_eq!(err.kind, crate::error::StoreErrorKind::InvalidInput);

        // Self-reference rejected via add_fact_ref
        let err = store
            .add_fact_ref(&FactRefRow {
                parent_fact_id: "L2-a".into(),
                ref_kind: FactRefKind::Fact,
                ref_id: "L2-a".into(),
                ref_hash: "h".into(),
            })
            .unwrap_err();
        assert_eq!(err.kind, crate::error::StoreErrorKind::InvalidInput);
    }

    #[test]
    fn canonical_replacement_and_l1_invalidation_propagate_stale_transitively() {
        let store = SqliteStore::in_memory().unwrap();
        store
            .append_canonical_snapshot(&sample_snapshot(
                "snap-v1",
                Some("R1"),
                "routing_v4",
                SnapshotStatus::ObservedData,
                "h1",
                r#"[{"prefix":"203.0.113.0/24"}]"#,
                "2026-12-30T10:00:00Z",
            ))
            .unwrap();
        store
            .upsert_fact(
                &sample_fact(
                    "L1-rt",
                    FactTier::L1,
                    "routing",
                    "R1",
                    "v4",
                    "R1 routing v4",
                    "{}",
                    "2026-12-30T10:00:00Z",
                ),
                &[FactRefRow {
                    parent_fact_id: "L1-rt".into(),
                    ref_kind: FactRefKind::Canonical,
                    ref_id: "snap-v1".into(),
                    ref_hash: "h1".into(),
                }],
            )
            .unwrap();
        store
            .upsert_fact(
                &sample_fact(
                    "L2-diag",
                    FactTier::L2,
                    "diag",
                    "R1",
                    "default_check",
                    "R1 default route missing",
                    "{}",
                    "2026-12-30T10:00:00Z",
                ),
                &[FactRefRow {
                    parent_fact_id: "L2-diag".into(),
                    ref_kind: FactRefKind::Fact,
                    ref_id: "L1-rt".into(),
                    ref_hash: "h1".into(),
                }],
            )
            .unwrap();

        // Appending a new canonical snapshot invalidates snap-v1 and stales L1-rt AND L2-diag
        let staled = store
            .append_canonical_snapshot(&sample_snapshot(
                "snap-v2",
                Some("R1"),
                "routing_v4",
                SnapshotStatus::ObservedData,
                "h2",
                r#"[{"prefix":"0.0.0.0/0"}]"#,
                "2026-12-30T10:05:00Z",
            ))
            .unwrap();
        assert_eq!(staled, vec!["L1-rt".to_string(), "L2-diag".to_string()]);
        assert!(store.get_fact("L1-rt").unwrap().unwrap().stale);
        assert!(store.get_fact("L2-diag").unwrap().unwrap().stale);
        assert!(store.list_live_facts(Some("R1"), 10).unwrap().is_empty());

        // Direct L1 invalidation also propagates stale to L2
        store
            .upsert_fact(
                &sample_fact(
                    "L1-fresh",
                    FactTier::L1,
                    "routing",
                    "R2",
                    "v4",
                    "R2 routing v4",
                    "{}",
                    "2026-12-30T10:06:00Z",
                ),
                &[FactRefRow {
                    parent_fact_id: "L1-fresh".into(),
                    ref_kind: FactRefKind::Canonical,
                    ref_id: "snap-v2".into(),
                    ref_hash: "h2".into(),
                }],
            )
            .unwrap();
        store
            .upsert_fact(
                &sample_fact(
                    "L2-fresh",
                    FactTier::L2,
                    "diag",
                    "R2",
                    "check",
                    "R2 check",
                    "{}",
                    "2026-12-30T10:06:00Z",
                ),
                &[FactRefRow {
                    parent_fact_id: "L2-fresh".into(),
                    ref_kind: FactRefKind::Fact,
                    ref_id: "L1-fresh".into(),
                    ref_hash: "h2".into(),
                }],
            )
            .unwrap();
        let staled2 = store.invalidate_fact("L1-fresh").unwrap();
        assert_eq!(staled2, vec!["L2-fresh".to_string()]);
        assert!(!store.get_fact("L1-fresh").unwrap().unwrap().valid);
        assert!(store.get_fact("L2-fresh").unwrap().unwrap().stale);
    }

    #[test]
    fn intents_and_episodic_cards_with_fts5_search_exclude_stale_facts() {
        let store = SqliteStore::in_memory().unwrap();
        store.create_run(&sample_run("run-1")).unwrap();
        store
            .enqueue_intents(&[
                IntentRow {
                    intent_id: "int-1".into(),
                    run_id: "run-1".into(),
                    lane: IntentLane::SessionIo,
                    tool_kind: "fetch_routing".into(),
                    device_id: Some("R1".into()),
                    params_json: r#"{"family":"both"}"#.into(),
                    status: IntentStatus::Queued,
                    result_fact_ids: Vec::new(),
                    error_summary: None,
                    created_at: "2026-12-30T10:00:00Z".into(),
                    finished_at: None,
                },
                IntentRow {
                    intent_id: "int-2".into(),
                    run_id: "run-1".into(),
                    lane: IntentLane::LocalDb,
                    tool_kind: "locate_endpoint".into(),
                    device_id: None,
                    params_json: r#"{"ip":"198.51.100.20"}"#.into(),
                    status: IntentStatus::Queued,
                    result_fact_ids: Vec::new(),
                    error_summary: None,
                    created_at: "2026-12-30T10:00:01Z".into(),
                    finished_at: None,
                },
            ])
            .unwrap();

        let queued = store
            .list_intents_for_run("run-1", Some(IntentStatus::Queued))
            .unwrap();
        assert_eq!(queued.len(), 2);

        store
            .update_intent_status(
                "int-1",
                IntentStatus::Failed,
                &[],
                Some("SSH timeout on R1"),
                Some("2026-12-30T10:00:10Z"),
            )
            .unwrap();
        let failed = store
            .list_intents_for_run("run-1", Some(IntentStatus::Failed))
            .unwrap();
        assert_eq!(failed.len(), 1);
        assert_eq!(
            failed[0].error_summary.as_deref(),
            Some("SSH timeout on R1")
        );

        // Live fact + snapshot + episodic card indexed in cards_fts
        store
            .append_canonical_snapshot(&sample_snapshot(
                "snap-arp",
                Some("SW-A"),
                "arp",
                SnapshotStatus::ObservedData,
                "ha",
                "[]",
                "2026-12-30T10:00:00Z",
            ))
            .unwrap();
        store
            .upsert_fact(
                &NewFactInput {
                    fact_id: "F-104".into(),
                    tier: FactTier::L1,
                    provenance: FactProvenance::Deterministic,
                    fact_type: "endpoint".into(),
                    subject_id: "198.51.100.20".into(),
                    dedup_key: "port".into(),
                    title: "[F-104] 198.51.100.20 | SW-A Gi0/12 | 0m ago".into(),
                    body_json: r#"{"port":"Gi0/12"}"#.into(),
                    anomaly_flags: vec!["ipv6_default_missing".into()],
                    observed_at: "2026-12-30T10:00:00Z".into(),
                    fts_keywords: "収容ポート Gi0/12".into(),
                },
                &[FactRefRow {
                    parent_fact_id: "F-104".into(),
                    ref_kind: FactRefKind::Canonical,
                    ref_id: "snap-arp".into(),
                    ref_hash: "ha".into(),
                }],
            )
            .unwrap();
        store
            .insert_episodic_card(
                &EpisodicCardRow {
                    card_id: "H-012".into(),
                    run_id: "run-1".into(),
                    subject_entities: vec!["198.51.100.20".into(), "SW-A".into()],
                    title:
                        "[H-012] PAST_CHAT | 198.51.100.20 | 収容ポート特定(SW-A Gi0/12) | 10m ago"
                            .into(),
                    summary: "198.51.100.20 は SW-A Gi0/12 に収容".into(),
                    created_at: "2026-12-30T09:50:00Z".into(),
                },
                "収容ポート特定 198.51.100.20 SW-A Gi0/12",
            )
            .unwrap();

        let hits = store
            .search_cards_fts("198.51.100.20 収容ポート", 10)
            .unwrap();
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().any(|h| h.card_id == "F-104"));
        assert!(hits.iter().any(|h| h.card_id == "H-012"));

        // Invalidating the canonical snapshot hides the staled live_fact from FTS search
        store.invalidate_canonical_snapshot("snap-arp").unwrap();
        let after = store
            .search_cards_fts("198.51.100.20 収容ポート", 10)
            .unwrap();
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].card_id, "H-012");
        assert_eq!(after[0].card_kind, "past_context");
    }
}
