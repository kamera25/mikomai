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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactSupersedesRecord {
    pub new_fact_id: String,
    pub old_fact_id: String,
    pub created_at: String,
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
    #[serde(default)]
    pub supersedes_edges: Vec<FactSupersedesRecord>,
    pub episodic_cards: Vec<EpisodicCardRecord>,
}

impl FactIntentGraphSnapshot {
    /// Projects the graph snapshot down to a single `run_id` scope by computing
    /// the transitive closure over `intents -> result_fact_ids -> fact_refs` (L2 -> L1 -> L0)
    /// and retaining matching `episodic_cards` and `supersedes_edges`.
    /// Shared projection logic for Mac (Swift) and Windows (C#) clients.
    pub fn filter_by_run(&self, run_id: &str) -> Self {
        use std::collections::HashSet;
        if run_id.trim().is_empty() {
            return self.clone();
        }
        let runs: Vec<RunRecord> = self
            .runs
            .iter()
            .filter(|r| r.run_id == run_id)
            .cloned()
            .collect();
        let intents: Vec<IntentRecord> = self
            .intents
            .iter()
            .filter(|i| i.run_id == run_id)
            .cloned()
            .collect();
        let mut fact_ids: HashSet<String> = intents
            .iter()
            .flat_map(|i| i.result_fact_ids.iter().cloned())
            .collect();
        // Expand L2 -> L1 fact references transitively.
        let mut expanded = true;
        while expanded {
            expanded = false;
            for r in &self.fact_refs {
                if r.ref_kind == FactRefKindSpec::Fact
                    && fact_ids.contains(&r.parent_fact_id)
                    && fact_ids.insert(r.ref_id.clone())
                {
                    expanded = true;
                }
            }
        }
        let snapshot_ids: HashSet<String> = self
            .fact_refs
            .iter()
            .filter(|r| r.ref_kind == FactRefKindSpec::Canonical && fact_ids.contains(&r.parent_fact_id))
            .map(|r| r.ref_id.clone())
            .collect();
        let facts: Vec<FactRecord> = self
            .facts
            .iter()
            .filter(|f| fact_ids.contains(&f.fact_id))
            .cloned()
            .collect();
        let snapshots: Vec<CanonicalSnapshotRecord> = self
            .snapshots
            .iter()
            .filter(|s| snapshot_ids.contains(&s.snapshot_id))
            .cloned()
            .collect();
        let fact_refs: Vec<FactRefRecord> = self
            .fact_refs
            .iter()
            .filter(|r| fact_ids.contains(&r.parent_fact_id))
            .cloned()
            .collect();
        let supersedes_edges: Vec<FactSupersedesRecord> = self
            .supersedes_edges
            .iter()
            .filter(|e| fact_ids.contains(&e.new_fact_id) || fact_ids.contains(&e.old_fact_id))
            .cloned()
            .collect();
        let episodic_cards: Vec<EpisodicCardRecord> = self
            .episodic_cards
            .iter()
            .filter(|c| c.run_id == run_id)
            .cloned()
            .collect();
        Self {
            runs,
            intents,
            snapshots,
            facts,
            fact_refs,
            supersedes_edges,
            episodic_cards,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PruneFactIntentReport {
    pub deleted_facts: u64,
    pub deleted_snapshots: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldDiffKind {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDiffEntry {
    pub path: String,
    pub kind: FieldDiffKind,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactHistoryDiff {
    pub fact_type: String,
    pub subject_id: String,
    pub dedup_key: String,
    pub previous_fact_id: String,
    pub current_fact_id: String,
    pub previous_observed_at: String,
    pub current_observed_at: String,
    pub title_changed: bool,
    pub previous_title: String,
    pub current_title: String,
    pub added_flags: Vec<String>,
    pub removed_flags: Vec<String>,
    pub field_diffs: Vec<FieldDiffEntry>,
    pub line_diff: Option<String>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactHistoryEntry {
    pub fact: FactRecord,
    pub diff_from_previous: Option<FactHistoryDiff>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotHistoryDiff {
    pub device_id: Option<String>,
    pub source_kind: String,
    pub raw_command: Option<String>,
    pub previous_snapshot_id: String,
    pub current_snapshot_id: String,
    pub previous_observed_at: String,
    pub current_observed_at: String,
    pub content_changed: bool,
    pub field_diffs: Vec<FieldDiffEntry>,
    pub line_diff: Option<String>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotHistoryEntry {
    pub snapshot: CanonicalSnapshotRecord,
    pub diff_from_previous: Option<SnapshotHistoryDiff>,
}

const MAX_FIELD_DIFF_ENTRIES: usize = 50;
const MAX_LINE_DIFF_LINES: usize = 40;
const TEXT_DIFF_FIELD_KEYS: &[&str] = &["raw_output", "output", "config", "text", "stdout"];

/// Returns only live, non-stale head facts (one newest generation per
/// `(fact_type, subject_id, dedup_key)` excluding any fact superseded by a newer one).
pub fn filter_live_head_facts<'a>(
    facts: &'a [FactRecord],
    supersedes_edges: &[FactSupersedesRecord],
) -> Vec<&'a FactRecord> {
    use std::collections::HashSet;
    let superseded: HashSet<&str> = supersedes_edges
        .iter()
        .map(|e| e.old_fact_id.as_str())
        .collect();
    let mut candidates: Vec<&'a FactRecord> = facts
        .iter()
        .filter(|f| f.valid && !f.stale && !superseded.contains(f.fact_id.as_str()))
        .collect();
    candidates.sort_by(|a, b| {
        b.last_seen_at
            .cmp(&a.last_seen_at)
            .then_with(|| b.fact_id.cmp(&a.fact_id))
    });
    let mut seen_keys = HashSet::new();
    let mut out = Vec::new();
    for fact in candidates {
        let key = (
            fact.fact_type.as_str(),
            fact.subject_id.as_str(),
            fact.dedup_key.as_str(),
        );
        if seen_keys.insert(key) {
            out.push(fact);
        }
    }
    out
}

/// Computes structured field-level differences between two JSON strings.
/// Falls back to an empty list if either string is not valid JSON.
pub fn compute_json_field_diffs(before_json: &str, after_json: &str) -> Vec<FieldDiffEntry> {
    let (Ok(before), Ok(after)) = (
        serde_json::from_str::<serde_json::Value>(before_json),
        serde_json::from_str::<serde_json::Value>(after_json),
    ) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    diff_json_values("", &before, &after, &mut out);
    out
}

fn diff_json_values(
    path: &str,
    before: &serde_json::Value,
    after: &serde_json::Value,
    out: &mut Vec<FieldDiffEntry>,
) {
    if out.len() >= MAX_FIELD_DIFF_ENTRIES || before == after {
        return;
    }
    match (before, after) {
        (serde_json::Value::Object(b_map), serde_json::Value::Object(a_map)) => {
            let mut keys: Vec<&String> = b_map.keys().chain(a_map.keys()).collect();
            keys.sort();
            keys.dedup();
            for key in keys {
                if out.len() >= MAX_FIELD_DIFF_ENTRIES {
                    break;
                }
                let child_path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                match (b_map.get(key), a_map.get(key)) {
                    (None, Some(av)) => out.push(FieldDiffEntry {
                        path: child_path,
                        kind: FieldDiffKind::Added,
                        before: None,
                        after: Some(compact_json_value(av)),
                    }),
                    (Some(bv), None) => out.push(FieldDiffEntry {
                        path: child_path,
                        kind: FieldDiffKind::Removed,
                        before: Some(compact_json_value(bv)),
                        after: None,
                    }),
                    (Some(bv), Some(av)) => diff_json_values(&child_path, bv, av, out),
                    (None, None) => {}
                }
            }
        }
        (serde_json::Value::Array(b_arr), serde_json::Value::Array(a_arr)) => {
            let max_len = b_arr.len().max(a_arr.len());
            for idx in 0..max_len {
                if out.len() >= MAX_FIELD_DIFF_ENTRIES {
                    break;
                }
                let child_path = format!("{path}[{idx}]");
                match (b_arr.get(idx), a_arr.get(idx)) {
                    (None, Some(av)) => out.push(FieldDiffEntry {
                        path: child_path,
                        kind: FieldDiffKind::Added,
                        before: None,
                        after: Some(compact_json_value(av)),
                    }),
                    (Some(bv), None) => out.push(FieldDiffEntry {
                        path: child_path,
                        kind: FieldDiffKind::Removed,
                        before: Some(compact_json_value(bv)),
                        after: None,
                    }),
                    (Some(bv), Some(av)) => diff_json_values(&child_path, bv, av, out),
                    (None, None) => {}
                }
            }
        }
        _ => {
            out.push(FieldDiffEntry {
                path: if path.is_empty() {
                    "$".to_owned()
                } else {
                    path.to_owned()
                },
                kind: FieldDiffKind::Changed,
                before: Some(compact_json_value(before)),
                after: Some(compact_json_value(after)),
            });
        }
    }
}

fn compact_json_value(value: &serde_json::Value) -> String {
    let raw = match value {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    const MAX_LEN: usize = 120;
    if raw.chars().count() <= MAX_LEN {
        raw
    } else {
        let truncated: String = raw.chars().take(MAX_LEN).collect();
        format!("{truncated}…")
    }
}

/// Computes a bounded line-based diff between two multi-line text strings.
pub fn compute_line_diff(before: &str, after: &str) -> Option<String> {
    if before == after {
        return None;
    }
    let before_lines: Vec<&str> = before.lines().collect();
    let after_lines: Vec<&str> = after.lines().collect();
    let mut diff_lines = Vec::new();

    let mut i = 0;
    let mut j = 0;
    while i < before_lines.len() || j < after_lines.len() {
        if diff_lines.len() >= MAX_LINE_DIFF_LINES {
            diff_lines.push("... (diff truncated)".to_owned());
            break;
        }
        match (before_lines.get(i), after_lines.get(j)) {
            (Some(b), Some(a)) if b == a => {
                i += 1;
                j += 1;
            }
            (Some(b), Some(a)) => {
                diff_lines.push(format!("- {b}"));
                if diff_lines.len() < MAX_LINE_DIFF_LINES {
                    diff_lines.push(format!("+ {a}"));
                }
                i += 1;
                j += 1;
            }
            (Some(b), None) => {
                diff_lines.push(format!("- {b}"));
                i += 1;
            }
            (None, Some(a)) => {
                diff_lines.push(format!("+ {a}"));
                j += 1;
            }
            (None, None) => break,
        }
    }

    if diff_lines.is_empty() {
        None
    } else {
        Some(diff_lines.join("\n"))
    }
}

fn extract_text_diff_from_json(before_json: &str, after_json: &str) -> Option<String> {
    let (Ok(before), Ok(after)) = (
        serde_json::from_str::<serde_json::Value>(before_json),
        serde_json::from_str::<serde_json::Value>(after_json),
    ) else {
        return compute_line_diff(before_json, after_json);
    };
    let (Some(b_obj), Some(a_obj)) = (before.as_object(), after.as_object()) else {
        return None;
    };
    for key in TEXT_DIFF_FIELD_KEYS {
        let b_text = b_obj.get(*key).and_then(|v| v.as_str()).unwrap_or("");
        let a_text = a_obj.get(*key).and_then(|v| v.as_str()).unwrap_or("");
        if b_text != a_text && (b_text.contains('\n') || a_text.contains('\n')) {
            return compute_line_diff(b_text, a_text);
        }
    }
    None
}

fn format_field_diff_summary(field_diffs: &[FieldDiffEntry]) -> String {
    let mut parts = Vec::new();
    for entry in field_diffs.iter().take(4) {
        let part = match entry.kind {
            FieldDiffKind::Added => {
                format!("+{}: {}", entry.path, entry.after.as_deref().unwrap_or(""))
            }
            FieldDiffKind::Removed => {
                format!("-{}: {}", entry.path, entry.before.as_deref().unwrap_or(""))
            }
            FieldDiffKind::Changed => format!(
                "{}: {} -> {}",
                entry.path,
                entry.before.as_deref().unwrap_or(""),
                entry.after.as_deref().unwrap_or("")
            ),
        };
        parts.push(part);
    }
    if field_diffs.len() > 4 {
        parts.push(format!("ほか{}件", field_diffs.len() - 4));
    }
    parts.join(", ")
}

/// Computes the diff from an older `previous` fact to a newer `current` fact.
pub fn compute_fact_diff(previous: &FactRecord, current: &FactRecord) -> FactHistoryDiff {
    let title_changed = previous.title != current.title;
    let added_flags: Vec<String> = current
        .anomaly_flags
        .iter()
        .filter(|f| !previous.anomaly_flags.contains(f))
        .cloned()
        .collect();
    let removed_flags: Vec<String> = previous
        .anomaly_flags
        .iter()
        .filter(|f| !current.anomaly_flags.contains(f))
        .cloned()
        .collect();
    let field_diffs = compute_json_field_diffs(&previous.body_json, &current.body_json);
    let line_diff = extract_text_diff_from_json(&previous.body_json, &current.body_json);

    let mut summary_parts = Vec::new();
    if title_changed {
        summary_parts.push(format!("タイトル: {} -> {}", previous.title, current.title));
    }
    if !added_flags.is_empty() {
        summary_parts.push(format!("異常フラグ追加: {}", added_flags.join(", ")));
    }
    if !removed_flags.is_empty() {
        summary_parts.push(format!("異常フラグ解消: {}", removed_flags.join(", ")));
    }
    if !field_diffs.is_empty() {
        summary_parts.push(format_field_diff_summary(&field_diffs));
    } else if line_diff.is_some() {
        summary_parts.push("テキスト出力に差分あり".to_owned());
    }
    let summary = if summary_parts.is_empty() {
        "内容変化なし".to_owned()
    } else {
        summary_parts.join(" / ")
    };

    FactHistoryDiff {
        fact_type: current.fact_type.clone(),
        subject_id: current.subject_id.clone(),
        dedup_key: current.dedup_key.clone(),
        previous_fact_id: previous.fact_id.clone(),
        current_fact_id: current.fact_id.clone(),
        previous_observed_at: previous.last_seen_at.clone(),
        current_observed_at: current.last_seen_at.clone(),
        title_changed,
        previous_title: previous.title.clone(),
        current_title: current.title.clone(),
        added_flags,
        removed_flags,
        field_diffs,
        line_diff,
        summary,
    }
}

/// Computes the diff from an older `previous` canonical snapshot to a newer `current` one.
pub fn compute_snapshot_diff(
    previous: &CanonicalSnapshotRecord,
    current: &CanonicalSnapshotRecord,
) -> SnapshotHistoryDiff {
    let content_changed = previous.content_hash != current.content_hash
        || previous.payload_json != current.payload_json;
    let field_diffs = if content_changed {
        compute_json_field_diffs(&previous.payload_json, &current.payload_json)
    } else {
        Vec::new()
    };
    let line_diff = if content_changed {
        extract_text_diff_from_json(&previous.payload_json, &current.payload_json)
    } else {
        None
    };

    let summary = if !content_changed {
        "内容変化なし".to_owned()
    } else if !field_diffs.is_empty() {
        format_field_diff_summary(&field_diffs)
    } else if line_diff.is_some() {
        "コマンド出力に差分あり".to_owned()
    } else {
        "スナップショット内容に差分あり".to_owned()
    };

    SnapshotHistoryDiff {
        device_id: current.device_id.clone(),
        source_kind: current.source_kind.clone(),
        raw_command: current.raw_command.clone(),
        previous_snapshot_id: previous.snapshot_id.clone(),
        current_snapshot_id: current.snapshot_id.clone(),
        previous_observed_at: previous.observed_at.clone(),
        current_observed_at: current.observed_at.clone(),
        content_changed,
        field_diffs,
        line_diff,
        summary,
    }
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

    /// Returns live, non-stale, head L1 fact IDs that reference the given canonical snapshot ID.
    fn find_fact_ids_by_snapshot_id(&self, _snapshot_id: &str) -> CoreResult<Vec<String>> {
        Ok(Vec::new())
    }

    /// Returns chronological history (newest first) for a fact key
    /// `(fact_type, subject_id, dedup_key)` with structured diffs against the previous generation.
    fn get_fact_history(
        &self,
        _fact_type: &str,
        _subject_id: &str,
        _dedup_key: &str,
        _limit: usize,
    ) -> CoreResult<Vec<FactHistoryEntry>> {
        Ok(Vec::new())
    }

    /// Returns chronological history (newest first) for a canonical snapshot key
    /// `(device_id, source_kind, raw_command)` with structured diffs against the previous generation.
    fn get_snapshot_history(
        &self,
        _device_id: Option<&str>,
        _source_kind: &str,
        _raw_command: Option<&str>,
        _limit: usize,
    ) -> CoreResult<Vec<SnapshotHistoryEntry>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_by_run_expands_fact_refs_and_canonical_snapshots_transitively() {
        let graph = FactIntentGraphSnapshot {
            runs: vec![
                RunRecord {
                    run_id: "r1".into(),
                    session_id: "s".into(),
                    user_prompt: "q1".into(),
                    status: RunStatusKind::Completed,
                    step_count: 1,
                    created_at: "t".into(),
                    updated_at: "t".into(),
                },
                RunRecord {
                    run_id: "r2".into(),
                    session_id: "s".into(),
                    user_prompt: "q2".into(),
                    status: RunStatusKind::Completed,
                    step_count: 1,
                    created_at: "t".into(),
                    updated_at: "t".into(),
                },
            ],
            intents: vec![IntentRecord {
                intent_id: "i1".into(),
                run_id: "r1".into(),
                lane: IntentLaneSpec::SessionIo,
                tool_kind: "arp".into(),
                device_id: Some("R1".into()),
                params_json: "{}".into(),
                status: IntentStatusKind::Succeeded,
                result_fact_ids: vec!["f-l2".into()],
                error_summary: None,
                created_at: "t".into(),
                finished_at: Some("t".into()),
            }],
            snapshots: vec![
                CanonicalSnapshotRecord {
                    snapshot_id: "snap-1".into(),
                    device_id: Some("R1".into()),
                    source_kind: "arp".into(),
                    status: SnapshotStatusKind::ObservedData,
                    content_hash: "h".into(),
                    payload_json: "{}".into(),
                    raw_command: None,
                    observed_at: "t".into(),
                    ttl_sec: 900,
                    valid: true,
                },
                CanonicalSnapshotRecord {
                    snapshot_id: "snap-other".into(),
                    device_id: Some("R2".into()),
                    source_kind: "arp".into(),
                    status: SnapshotStatusKind::ObservedData,
                    content_hash: "h".into(),
                    payload_json: "{}".into(),
                    raw_command: None,
                    observed_at: "t".into(),
                    ttl_sec: 900,
                    valid: true,
                },
            ],
            facts: vec![
                FactRecord {
                    fact_id: "f-l2".into(),
                    tier: FactTierKind::L2,
                    provenance: FactProvenanceKind::Deterministic,
                    fact_type: "arp_ndp_dual_stack".into(),
                    subject_id: "R1".into(),
                    dedup_key: "k".into(),
                    title: "L2".into(),
                    body_json: "{}".into(),
                    anomaly_flags: vec![],
                    seen_count: 1,
                    first_seen_at: "t".into(),
                    last_seen_at: "t".into(),
                    valid: true,
                    stale: false,
                },
                FactRecord {
                    fact_id: "f-l1".into(),
                    tier: FactTierKind::L1,
                    provenance: FactProvenanceKind::Deterministic,
                    fact_type: "arp".into(),
                    subject_id: "R1".into(),
                    dedup_key: "k".into(),
                    title: "L1".into(),
                    body_json: "{}".into(),
                    anomaly_flags: vec![],
                    seen_count: 1,
                    first_seen_at: "t".into(),
                    last_seen_at: "t".into(),
                    valid: true,
                    stale: false,
                },
                FactRecord {
                    fact_id: "f-other".into(),
                    tier: FactTierKind::L1,
                    provenance: FactProvenanceKind::Deterministic,
                    fact_type: "arp".into(),
                    subject_id: "R2".into(),
                    dedup_key: "k".into(),
                    title: "other".into(),
                    body_json: "{}".into(),
                    anomaly_flags: vec![],
                    seen_count: 1,
                    first_seen_at: "t".into(),
                    last_seen_at: "t".into(),
                    valid: true,
                    stale: false,
                },
            ],
            fact_refs: vec![
                FactRefRecord {
                    parent_fact_id: "f-l2".into(),
                    ref_kind: FactRefKindSpec::Fact,
                    ref_id: "f-l1".into(),
                    ref_hash: "h".into(),
                },
                FactRefRecord {
                    parent_fact_id: "f-l1".into(),
                    ref_kind: FactRefKindSpec::Canonical,
                    ref_id: "snap-1".into(),
                    ref_hash: "h".into(),
                },
            ],
            supersedes_edges: vec![FactSupersedesRecord {
                new_fact_id: "f-l1".into(),
                old_fact_id: "f-old".into(),
                created_at: "t".into(),
            }],
            episodic_cards: vec![
                EpisodicCardRecord {
                    card_id: "c1".into(),
                    run_id: "r1".into(),
                    subject_entities: vec!["R1".into()],
                    title: "c1".into(),
                    summary: "s1".into(),
                    created_at: "t".into(),
                },
                EpisodicCardRecord {
                    card_id: "c2".into(),
                    run_id: "r2".into(),
                    subject_entities: vec!["R2".into()],
                    title: "c2".into(),
                    summary: "s2".into(),
                    created_at: "t".into(),
                },
            ],
        };

        let filtered = graph.filter_by_run("r1");
        assert_eq!(filtered.runs.len(), 1);
        assert_eq!(filtered.runs[0].run_id, "r1");
        assert_eq!(filtered.intents.len(), 1);
        assert_eq!(filtered.facts.len(), 2);
        assert_eq!(filtered.snapshots.len(), 1);
        assert_eq!(filtered.snapshots[0].snapshot_id, "snap-1");
        assert_eq!(filtered.fact_refs.len(), 2);
        assert_eq!(filtered.supersedes_edges.len(), 1);
        assert_eq!(filtered.episodic_cards.len(), 1);
        assert_eq!(filtered.episodic_cards[0].card_id, "c1");
    }
}
