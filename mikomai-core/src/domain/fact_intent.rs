//! Portable domain DTOs and `FactIntentPort` trait for the DB-driven
//! (ARTEX-based) `fact` / `intent` graph store.

use super::index_card::IndexCard;
use super::planner_action::IntentLaneSpec;
use crate::error::CoreResult;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatusKind {
    Running,
    WaitingChoice,
    WaitingApproval,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    pub run_id: String,
    pub session_id: String,
    pub user_prompt: String,
    pub status: RunStatusKind,
    pub step_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotStatusKind {
    ObservedData,
    ObservedEmpty,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CanonicalSnapshotRecord {
    pub snapshot_id: String,
    pub device_id: Option<String>,
    pub source_kind: String,
    pub status: SnapshotStatusKind,
    pub content_hash: String,
    pub payload_json: String,
    pub raw_command: Option<String>,
    pub observed_at: String,
    pub ttl_sec: i64,
    pub valid: bool,
}

/// Distinguishes explicitly observed empty snapshots from unobserved sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ObservationState {
    ObservedData { snapshot: CanonicalSnapshotRecord },
    ObservedEmpty { snapshot: CanonicalSnapshotRecord },
    Error { snapshot: CanonicalSnapshotRecord },
    Unobserved,
}

impl ObservationState {
    pub fn is_observed(&self) -> bool {
        matches!(self, Self::ObservedData { .. } | Self::ObservedEmpty { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FactTierKind {
    L1 = 1,
    L2 = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactProvenanceKind {
    Deterministic,
    UserInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactRecord {
    pub fact_id: String,
    pub tier: FactTierKind,
    pub provenance: FactProvenanceKind,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewFactRecord {
    pub fact_id: String,
    pub tier: FactTierKind,
    pub provenance: FactProvenanceKind,
    pub fact_type: String,
    pub subject_id: String,
    pub dedup_key: String,
    pub title: String,
    pub body_json: String,
    pub anomaly_flags: Vec<String>,
    pub observed_at: String,
    pub fts_keywords: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum FactUpsertResult {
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
pub enum FactRefKindSpec {
    Canonical,
    Fact,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactRefRecord {
    pub parent_fact_id: String,
    pub ref_kind: FactRefKindSpec,
    pub ref_id: String,
    pub ref_hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentStatusKind {
    Queued,
    Running,
    Succeeded,
    Failed,
    BlockedApproval,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntentRecord {
    pub intent_id: String,
    pub run_id: String,
    pub lane: IntentLaneSpec,
    pub tool_kind: String,
    pub device_id: Option<String>,
    pub params_json: String,
    pub status: IntentStatusKind,
    pub result_fact_ids: Vec<String>,
    pub error_summary: Option<String>,
    pub created_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpisodicCardRecord {
    pub card_id: String,
    pub run_id: String,
    pub subject_entities: Vec<String>,
    pub title: String,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardSearchHit {
    pub card_id: String,
    pub card_kind: String,
    pub subject_id: String,
    pub title: String,
    pub rank: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactDetailRecord {
    pub fact: FactRecord,
    pub snapshots: Vec<CanonicalSnapshotRecord>,
    pub expired: bool,
    pub age_sec: i64,
    pub ttl_sec: i64,
    pub recommended_tool: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactIntentGraphSnapshot {
    pub runs: Vec<RunRecord>,
    pub intents: Vec<IntentRecord>,
    pub snapshots: Vec<CanonicalSnapshotRecord>,
    pub facts: Vec<FactRecord>,
    pub fact_refs: Vec<FactRefRecord>,
    pub episodic_cards: Vec<EpisodicCardRecord>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PruneFactIntentReport {
    pub deleted_facts: u64,
    pub deleted_snapshots: u64,
}

/// Persistence boundary allowing `mikomai-app` to drive the SQLite `fact`/`intent`
/// store without depending directly on `mikomai-store` or `mikomai-adapters`.
pub trait FactIntentPort: Send + Sync {
    fn create_run(&self, row: &RunRecord) -> CoreResult<()>;
    fn get_run(&self, run_id: &str) -> CoreResult<Option<RunRecord>>;
    fn update_run_status(
        &self,
        run_id: &str,
        status: RunStatusKind,
        step_count: i64,
        updated_at: &str,
    ) -> CoreResult<()>;

    fn append_canonical_snapshot(&self, row: &CanonicalSnapshotRecord) -> CoreResult<Vec<String>>;
    fn check_observation_coverage(
        &self,
        device_id: Option<&str>,
        source_kind: &str,
    ) -> CoreResult<ObservationState>;

    fn upsert_fact(
        &self,
        input: &NewFactRecord,
        refs: &[FactRefRecord],
    ) -> CoreResult<FactUpsertResult>;
    fn list_live_facts(
        &self,
        subject_id: Option<&str>,
        limit: usize,
    ) -> CoreResult<Vec<FactRecord>>;
    fn get_fact(&self, fact_id: &str) -> CoreResult<Option<FactRecord>>;
    fn get_fact_detail(
        &self,
        fact_id: &str,
        now_rfc3339: &str,
    ) -> CoreResult<Option<FactDetailRecord>>;

    fn enqueue_intents(&self, rows: &[IntentRecord]) -> CoreResult<()>;
    fn list_intents_for_run(
        &self,
        run_id: &str,
        status: Option<IntentStatusKind>,
    ) -> CoreResult<Vec<IntentRecord>>;
    fn update_intent_status(
        &self,
        intent_id: &str,
        status: IntentStatusKind,
        result_fact_ids: &[String],
        error_summary: Option<&str>,
        finished_at: Option<&str>,
    ) -> CoreResult<()>;

    fn insert_episodic_card(&self, card: &EpisodicCardRecord, keywords: &str) -> CoreResult<()>;
    fn list_recent_episodic_cards(&self, limit: usize) -> CoreResult<Vec<EpisodicCardRecord>>;
    fn search_cards_fts(&self, query: &str, limit: usize) -> CoreResult<Vec<CardSearchHit>>;

    /// Deterministically ingests a tool observation into `canonical_snapshots` (L0),
    /// derives L1 `facts` with `fact_refs`, and returns projected `IndexCard`s.
    fn record_tool_observation(
        &self,
        tool_kind: &str,
        device_id: Option<&str>,
        raw_command: Option<&str>,
        payload_json: &str,
        observed_at: &str,
    ) -> CoreResult<Vec<IndexCard>>;

    /// Loads a bounded snapshot of runs, intents, canonical snapshots (L0),
    /// facts (L1/L2), fact_refs, and episodic cards (L3) for graph inspection.
    fn load_fact_intent_graph(
        &self,
        include_invalid: bool,
        limit: usize,
    ) -> CoreResult<FactIntentGraphSnapshot>;

    /// Safely prunes unreferenced invalid/stale facts and old/expired snapshots.
    fn prune_fact_intent(
        &self,
        retention_sec: i64,
        keep_snapshots_per_key: usize,
    ) -> CoreResult<PruneFactIntentReport>;
}
