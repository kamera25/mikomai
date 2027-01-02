//! Safe retention pruning for invalid, stale, and expired L0/L1/L2 records.

use super::cards::delete_card_fts_on;
use super::types::PruneFactIntentResult;
use crate::error::{StoreError, StoreResult};
use crate::SqliteStore;
use chrono::{DateTime, Duration, FixedOffset, Utc};
use rusqlite::params;
use std::collections::{HashMap, HashSet};

pub const DEFAULT_PRUNE_RETENTION_SEC: i64 = 7 * 86_400;
pub const DEFAULT_KEEP_SNAPSHOTS_PER_KEY: usize = 20;
pub const DEFAULT_KEEP_FACTS_PER_KEY: usize = 20;

impl SqliteStore {
    /// Prunes unreferenced invalid/stale facts and old/expired canonical snapshots
    /// using the current UTC timestamp.
    pub fn prune_fact_intent(
        &self,
        retention_sec: i64,
        keep_snapshots_per_key: usize,
    ) -> StoreResult<PruneFactIntentResult> {
        self.prune_fact_intent_at(
            &Utc::now().to_rfc3339(),
            retention_sec,
            keep_snapshots_per_key,
        )
    }

    /// Deterministic pruning entrypoint accepting an explicit RFC3339 `now` timestamp.
    ///
    /// Safety guarantees:
    /// - Never deletes live facts (`valid = 1 AND stale = 0`).
    /// - Never deletes a fact still referenced by a surviving fact via `fact_refs`.
    /// - Deletes eligible L2 facts before L1 facts so newly unreferenced L1 facts can be
    ///   reclaimed in the same pass.
    /// - Removes corresponding `cards_fts` (`live_fact`) entries for deleted facts.
    /// - Always retains the latest `keep_snapshots_per_key` L0 snapshots for each
    ///   `(device_id, source_kind)` pair and any snapshot referenced by a surviving fact.
    /// - Leaves `runs`, `intents`, and L3 `episodic_cards` untouched.
    pub fn prune_fact_intent_at(
        &self,
        now_rfc3339: &str,
        retention_sec: i64,
        keep_snapshots_per_key: usize,
    ) -> StoreResult<PruneFactIntentResult> {
        let now = parse_rfc3339(now_rfc3339).ok_or_else(|| {
            StoreError::invalid_input(format!("invalid RFC3339 timestamp '{now_rfc3339}'"))
        })?;
        let cutoff = now - Duration::seconds(retention_sec.max(0));

        self.with_transaction(|conn| {
            // 1. Load facts and fact_refs for bottom-up reference-safe pruning.
            struct FactCandidate {
                fact_id: String,
                tier: i64,
                fact_type: String,
                subject_id: String,
                dedup_key: String,
                valid: bool,
                stale: bool,
                last_seen_at: String,
            }

            let facts: Vec<FactCandidate> = {
                let mut stmt = conn.prepare(
                    "SELECT fact_id, tier, fact_type, subject_id, dedup_key, valid, stale, last_seen_at FROM facts",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok(FactCandidate {
                        fact_id: r.get(0)?,
                        tier: r.get(1)?,
                        fact_type: r.get(2)?,
                        subject_id: r.get(3)?,
                        dedup_key: r.get(4)?,
                        valid: r.get::<_, i64>(5)? != 0,
                        stale: r.get::<_, i64>(6)? != 0,
                        last_seen_at: r.get(7)?,
                    })
                })?;
                rows.collect::<Result<Vec<_>, _>>()?
            };

            // Protect the latest DEFAULT_KEEP_FACTS_PER_KEY generations per
            // (fact_type, subject_id, dedup_key) so timeline diffs remain available.
            let mut protected_facts: HashSet<&str> = HashSet::new();
            let mut facts_by_key: HashMap<(&str, &str, &str), Vec<&FactCandidate>> = HashMap::new();
            for fact in &facts {
                facts_by_key
                    .entry((
                        fact.fact_type.as_str(),
                        fact.subject_id.as_str(),
                        fact.dedup_key.as_str(),
                    ))
                    .or_default()
                    .push(fact);
            }
            for group in facts_by_key.values_mut() {
                group.sort_by(|a, b| {
                    let ta = parse_rfc3339(&a.last_seen_at);
                    let tb = parse_rfc3339(&b.last_seen_at);
                    tb.cmp(&ta).then_with(|| b.fact_id.cmp(&a.fact_id))
                });
                for fact in group.iter().take(DEFAULT_KEEP_FACTS_PER_KEY) {
                    protected_facts.insert(fact.fact_id.as_str());
                }
            }

            let refs: Vec<(String, String, String)> = {
                let mut stmt = conn.prepare(
                    "SELECT parent_fact_id, ref_kind, ref_id FROM fact_refs",
                )?;
                let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
                rows.collect::<Result<Vec<_>, _>>()?
            };

            let mut deleted_fact_ids: HashSet<String> = HashSet::new();
            // Fixed-point loop: delete highest tier first (L2 -> L1) while no surviving parent references it.
            loop {
                let mut referenced_by_survivor: HashSet<&str> = HashSet::new();
                for (parent_id, ref_kind, ref_id) in &refs {
                    if ref_kind == "fact" && !deleted_fact_ids.contains(parent_id) {
                        referenced_by_survivor.insert(ref_id.as_str());
                    }
                }

                let mut newly_deleted = Vec::new();
                for tier in [2i64, 1i64] {
                    for fact in &facts {
                        if fact.tier != tier || deleted_fact_ids.contains(&fact.fact_id) {
                            continue;
                        }
                        if fact.valid && !fact.stale {
                            continue;
                        }
                        if protected_facts.contains(fact.fact_id.as_str()) {
                            continue;
                        }
                        if referenced_by_survivor.contains(fact.fact_id.as_str()) {
                            continue;
                        }
                        let Some(last_seen) = parse_rfc3339(&fact.last_seen_at) else {
                            continue;
                        };
                        if last_seen <= cutoff {
                            newly_deleted.push(fact.fact_id.clone());
                        }
                    }
                }

                if newly_deleted.is_empty() {
                    break;
                }
                for fid in newly_deleted {
                    deleted_fact_ids.insert(fid);
                }
            }

            for fid in &deleted_fact_ids {
                delete_card_fts_on(conn, fid, "live_fact")?;
                conn.execute("DELETE FROM facts WHERE fact_id = ?1", params![fid])?;
            }

            // 2. Collect canonical snapshots still referenced by surviving facts.
            let protected_snapshots: HashSet<&str> = refs
                .iter()
                .filter(|(parent_id, ref_kind, _)| {
                    ref_kind == "canonical" && !deleted_fact_ids.contains(parent_id)
                })
                .map(|(_, _, ref_id)| ref_id.as_str())
                .collect();

            struct SnapshotCandidate {
                snapshot_id: String,
                device_id: Option<String>,
                source_kind: String,
                observed_at: String,
                ttl_sec: i64,
                valid: bool,
            }

            let snapshots: Vec<SnapshotCandidate> = {
                let mut stmt = conn.prepare(
                    "SELECT snapshot_id, device_id, source_kind, last_seen_at, ttl_sec, valid
                     FROM canonical_snapshots",
                )?;
                let rows = stmt.query_map([], |r| {
                    Ok(SnapshotCandidate {
                        snapshot_id: r.get(0)?,
                        device_id: r.get(1)?,
                        source_kind: r.get(2)?,
                        observed_at: r.get(3)?,
                        ttl_sec: r.get(4)?,
                        valid: r.get::<_, i64>(5)? != 0,
                    })
                })?;
                rows.collect::<Result<Vec<_>, _>>()?
            };

            let mut by_key: HashMap<(Option<&str>, &str), Vec<&SnapshotCandidate>> = HashMap::new();
            for snap in &snapshots {
                by_key
                    .entry((snap.device_id.as_deref(), snap.source_kind.as_str()))
                    .or_default()
                    .push(snap);
            }

            let mut delete_snapshot_ids: Vec<String> = Vec::new();
            for group in by_key.values_mut() {
                group.sort_by(|a, b| {
                    let ta = parse_rfc3339(&a.observed_at);
                    let tb = parse_rfc3339(&b.observed_at);
                    tb.cmp(&ta).then_with(|| b.snapshot_id.cmp(&a.snapshot_id))
                });
                for snap in group.iter().skip(keep_snapshots_per_key) {
                    if protected_snapshots.contains(snap.snapshot_id.as_str()) {
                        continue;
                    }
                    let Some(observed) = parse_rfc3339(&snap.observed_at) else {
                        continue;
                    };
                    let expires = observed + Duration::seconds(snap.ttl_sec.max(0));
                    let eligible_invalid = !snap.valid && observed <= cutoff;
                    let eligible_expired = expires <= cutoff;
                    if eligible_invalid || eligible_expired {
                        delete_snapshot_ids.push(snap.snapshot_id.clone());
                    }
                }
            }

            for sid in &delete_snapshot_ids {
                conn.execute(
                    "DELETE FROM canonical_snapshots WHERE snapshot_id = ?1",
                    params![sid],
                )?;
            }

            Ok(PruneFactIntentResult {
                deleted_facts: deleted_fact_ids.len() as u64,
                deleted_snapshots: delete_snapshot_ids.len() as u64,
            })
        })
    }
}

fn parse_rfc3339(raw: &str) -> Option<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(raw).ok()
}
