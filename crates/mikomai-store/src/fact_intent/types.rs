//! Public domain/row DTOs and enums for the fact/intent SQLite store.

use crate::error::{StoreError, StoreResult};
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactSupersedesRow {
    pub new_fact_id: String,
    pub old_fact_id: String,
    pub created_at: String,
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

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PruneFactIntentResult {
    pub deleted_facts: u64,
    pub deleted_snapshots: u64,
}
