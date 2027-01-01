//! Unit tests for the DB-driven fact/intent SQLite store.

use super::*;
use crate::SqliteStore;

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
                title: "[H-012] PAST_CHAT | 198.51.100.20 | 収容ポート特定(SW-A Gi0/12) | 10m ago"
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

#[test]
fn graph_listing_queries_respect_include_invalid_and_return_refs() {
    let store = SqliteStore::in_memory().unwrap();
    store.create_run(&sample_run("run-g1")).unwrap();
    store
        .enqueue_intent(&IntentRow {
            intent_id: "int-g1".into(),
            run_id: "run-g1".into(),
            lane: IntentLane::SessionIo,
            tool_kind: "fetch_arp".into(),
            device_id: Some("R1".into()),
            params_json: "{}".into(),
            status: IntentStatus::Succeeded,
            result_fact_ids: vec!["L1-g1".into()],
            error_summary: None,
            created_at: "2026-12-30T10:00:00Z".into(),
            finished_at: Some("2026-12-30T10:00:02Z".into()),
        })
        .unwrap();

    store
        .append_canonical_snapshot(&sample_snapshot(
            "snap-g1",
            Some("R1"),
            "arp",
            SnapshotStatus::ObservedData,
            "h1",
            "[]",
            "2026-12-30T10:00:00Z",
        ))
        .unwrap();
    store
        .append_canonical_snapshot(&sample_snapshot(
            "snap-g2",
            Some("R1"),
            "arp",
            SnapshotStatus::ObservedData,
            "h2",
            "[{}]",
            "2026-12-30T10:05:00Z",
        ))
        .unwrap();

    store
        .upsert_fact(
            &sample_fact(
                "L1-g1",
                FactTier::L1,
                "arp",
                "R1",
                "entry",
                "L1 entry",
                "{}",
                "2026-12-30T10:05:00Z",
            ),
            &[FactRefRow {
                parent_fact_id: "L1-g1".into(),
                ref_kind: FactRefKind::Canonical,
                ref_id: "snap-g2".into(),
                ref_hash: "h2".into(),
            }],
        )
        .unwrap();
    store
        .upsert_fact(
            &sample_fact(
                "L2-g1",
                FactTier::L2,
                "diagnosis",
                "R1",
                "check",
                "L2 diagnosis",
                "{}",
                "2026-12-30T10:06:00Z",
            ),
            &[FactRefRow {
                parent_fact_id: "L2-g1".into(),
                ref_kind: FactRefKind::Fact,
                ref_id: "L1-g1".into(),
                ref_hash: "h2".into(),
            }],
        )
        .unwrap();
    store.invalidate_fact("L1-g1").unwrap();

    assert_eq!(store.list_recent_runs(10).unwrap().len(), 1);
    assert_eq!(store.list_recent_intents(10).unwrap().len(), 1);

    assert_eq!(store.list_canonical_snapshots(false, 10).unwrap().len(), 1);
    assert_eq!(store.list_canonical_snapshots(true, 10).unwrap().len(), 2);

    let valid_only_facts = store.list_facts(false, 10).unwrap();
    assert_eq!(valid_only_facts.len(), 1);
    assert_eq!(valid_only_facts[0].fact_id, "L2-g1");
    assert!(valid_only_facts[0].stale);

    let all_facts = store.list_facts(true, 10).unwrap();
    assert_eq!(all_facts.len(), 2);

    let refs = store.list_all_fact_refs().unwrap();
    assert_eq!(refs.len(), 2);
    assert!(refs
        .iter()
        .any(|r| r.parent_fact_id == "L1-g1" && r.ref_id == "snap-g2"));
    assert!(refs
        .iter()
        .any(|r| r.parent_fact_id == "L2-g1" && r.ref_id == "L1-g1"));
}

#[test]
fn prune_respects_retention_references_and_snapshot_generations() {
    let store = SqliteStore::in_memory().unwrap();
    let old_ts = "2026-12-01T10:00:00Z";
    let mid_ts = "2026-12-02T10:00:00Z";
    let recent_ts = "2026-12-20T10:00:00Z";
    let now_ts = "2026-12-21T10:00:00Z";

    // Three generations of (R1, arp) snapshots: old (expired+invalid), mid (invalid), recent (valid).
    store
        .append_canonical_snapshot(&sample_snapshot(
            "snap-old",
            Some("R1"),
            "arp",
            SnapshotStatus::ObservedData,
            "h1",
            "[]",
            old_ts,
        ))
        .unwrap();
    store
        .append_canonical_snapshot(&sample_snapshot(
            "snap-mid",
            Some("R1"),
            "arp",
            SnapshotStatus::ObservedData,
            "h2",
            "[]",
            mid_ts,
        ))
        .unwrap();
    store
        .append_canonical_snapshot(&sample_snapshot(
            "snap-new",
            Some("R1"),
            "arp",
            SnapshotStatus::ObservedData,
            "h3",
            "[]",
            recent_ts,
        ))
        .unwrap();

    // Another snapshot referenced by a live L1 fact must NOT be deleted even if old.
    store
        .append_canonical_snapshot(&sample_snapshot(
            "snap-pinned-1",
            Some("R2"),
            "routing",
            SnapshotStatus::ObservedData,
            "hp1",
            "[]",
            old_ts,
        ))
        .unwrap();
    store
        .append_canonical_snapshot(&sample_snapshot(
            "snap-pinned-2",
            Some("R2"),
            "routing",
            SnapshotStatus::ObservedData,
            "hp2",
            "[]",
            mid_ts,
        ))
        .unwrap();
    store
        .append_canonical_snapshot(&sample_snapshot(
            "snap-pinned-3",
            Some("R2"),
            "routing",
            SnapshotStatus::ObservedData,
            "hp3",
            "[]",
            recent_ts,
        ))
        .unwrap();

    // Old L1 referenced by an old stale L2: both should be reclaimed together (L2 first, then L1).
    store
        .upsert_fact(
            &sample_fact(
                "L1-old",
                FactTier::L1,
                "arp",
                "R1",
                "old",
                "old L1",
                "{}",
                old_ts,
            ),
            &[FactRefRow {
                parent_fact_id: "L1-old".into(),
                ref_kind: FactRefKind::Canonical,
                ref_id: "snap-old".into(),
                ref_hash: "h1".into(),
            }],
        )
        .unwrap();
    store
        .upsert_fact(
            &sample_fact(
                "L2-old",
                FactTier::L2,
                "diag",
                "R1",
                "old_d",
                "old L2",
                "{}",
                old_ts,
            ),
            &[FactRefRow {
                parent_fact_id: "L2-old".into(),
                ref_kind: FactRefKind::Fact,
                ref_id: "L1-old".into(),
                ref_hash: "h1".into(),
            }],
        )
        .unwrap();
    store.invalidate_fact("L1-old").unwrap();

    // Live L1 pinning snap-pinned-1 must survive.
    store
        .upsert_fact(
            &sample_fact(
                "L1-live",
                FactTier::L1,
                "routing",
                "R2",
                "live",
                "live L1",
                "{}",
                old_ts,
            ),
            &[FactRefRow {
                parent_fact_id: "L1-live".into(),
                ref_kind: FactRefKind::Canonical,
                ref_id: "snap-pinned-1".into(),
                ref_hash: "hp1".into(),
            }],
        )
        .unwrap();

    // Retention = 7 days, keep latest 2 snapshots per (device_id, source_kind).
    // Recent generations per fact key (up to DEFAULT_KEEP_FACTS_PER_KEY) are preserved for timeline diffs,
    // and any snapshot still referenced by those surviving facts stays protected.
    let res = store.prune_fact_intent_at(now_ts, 7 * 86_400, 2).unwrap();
    assert_eq!(res.deleted_facts, 0);
    assert_eq!(res.deleted_snapshots, 0);

    assert!(store.get_fact("L1-old").unwrap().is_some());
    assert!(store.get_fact("L2-old").unwrap().is_some());
    assert!(store.get_fact("L1-live").unwrap().is_some());

    assert!(store.get_canonical_snapshot("snap-old").unwrap().is_some());
    assert!(store.get_canonical_snapshot("snap-mid").unwrap().is_some());
    assert!(store.get_canonical_snapshot("snap-new").unwrap().is_some());
    assert!(store
        .get_canonical_snapshot("snap-pinned-1")
        .unwrap()
        .is_some());

    // Immediate manual prune (retention = 0) still preserves live fact and latest 2 snapshots.
    let res2 = store.prune_fact_intent_at(now_ts, 0, 2).unwrap();
    assert_eq!(res2.deleted_facts, 0);
    assert_eq!(res2.deleted_snapshots, 0);
}

#[test]
fn fact_history_keeps_latest_20_generations_and_prunes_older() {
    let store = SqliteStore::in_memory().unwrap();
    let now_ts = "2026-01-20T00:00:00Z";

    // Insert 22 generations for the same (fact_type, subject_id, dedup_key).
    // Generations 0..=20 will be invalidated by newer ones; only gen 21 stays valid.
    for gen in 0..22 {
        let day = gen + 1;
        let ts = format!("2026-01-{day:02}T00:00:00Z");
        let input = NewFactInput {
            fact_id: format!("F-gen-{gen:02}"),
            tier: FactTier::L1,
            provenance: FactProvenance::Deterministic,
            fact_type: "interface_status".into(),
            subject_id: "r1.example".into(),
            dedup_key: "eth0".into(),
            title: format!("eth0 gen {gen}"),
            body_json: format!(r#"{{"status":"up","counter":{gen}}}"#),
            anomaly_flags: Vec::new(),
            observed_at: ts,
            fts_keywords: "eth0".into(),
        };
        store.upsert_fact(&input, &[]).unwrap();
    }

    let history_before = store
        .list_fact_history("interface_status", "r1.example", "eth0", 50)
        .unwrap();
    assert_eq!(history_before.len(), 22);
    assert_eq!(history_before[0].fact_id, "F-gen-21");
    assert!(history_before[0].valid);
    assert!(!history_before[1].valid);

    let res = store.prune_fact_intent_at(now_ts, 0, 20).unwrap();
    assert_eq!(res.deleted_facts, 2);

    let history_after = store
        .list_fact_history("interface_status", "r1.example", "eth0", 50)
        .unwrap();
    assert_eq!(history_after.len(), DEFAULT_KEEP_FACTS_PER_KEY);
    assert_eq!(history_after[0].fact_id, "F-gen-21");
    assert_eq!(history_after.last().unwrap().fact_id, "F-gen-02");
}

#[test]
fn snapshot_history_filters_by_raw_command() {
    let store = SqliteStore::in_memory().unwrap();
    for (id, cmd, ts, hash) in [
        ("s1", "show arp", "2026-01-01T00:00:00Z", "h1"),
        ("s2", "show mac", "2026-01-01T00:01:00Z", "h2"),
        ("s3", "show arp", "2026-01-01T00:02:00Z", "h3"),
    ] {
        store
            .append_canonical_snapshot(&CanonicalSnapshotRow {
                snapshot_id: id.into(),
                device_id: Some("sw1".into()),
                source_kind: "cli".into(),
                status: SnapshotStatus::ObservedData,
                content_hash: hash.into(),
                payload_json: format!(r#"{{"cmd":"{cmd}","id":"{id}"}}"#),
                raw_command: Some(cmd.into()),
                observed_at: ts.into(),
                ttl_sec: 300,
                valid: true,
            })
            .unwrap();
    }

    let arp_history = store
        .list_canonical_snapshot_history(Some("sw1"), "cli", Some("show arp"), 10)
        .unwrap();
    assert_eq!(arp_history.len(), 2);
    assert_eq!(arp_history[0].snapshot_id, "s3");
    assert_eq!(arp_history[1].snapshot_id, "s1");

    let all_history = store
        .list_canonical_snapshot_history(Some("sw1"), "cli", None, 10)
        .unwrap();
    assert_eq!(all_history.len(), 3);
}

#[test]
fn snapshot_deduplicates_matching_content_and_extends_ttl_without_stale() {
    let store = SqliteStore::in_memory().unwrap();
    let s1 = sample_snapshot(
        "snap-1",
        Some("r1.example"),
        "config",
        SnapshotStatus::ObservedData,
        "hash-same",
        r#"{"line_count":10}"#,
        "2026-01-01T00:00:00Z",
    );
    let (id1, dedup1, staled1) = store.append_or_dedup_canonical_snapshot(&s1).unwrap();
    assert_eq!(id1, "snap-1");
    assert!(!dedup1);
    assert!(staled1.is_empty());

    let mut f1 = sample_fact(
        "F-1",
        FactTier::L1,
        "config_state",
        "r1.example",
        "config",
        "[F-1] r1.example config: 10行 (0s ago)",
        r#"{"line_count":10}"#,
        "2026-01-01T00:00:00Z",
    );
    f1.fts_keywords = "r1 config".into();
    store
        .upsert_fact(
            &f1,
            &[FactRefRow {
                parent_fact_id: "F-1".into(),
                ref_kind: FactRefKind::Canonical,
                ref_id: id1.clone(),
                ref_hash: "hash-same".into(),
            }],
        )
        .unwrap();

    // Same payload & hash re-observed later -> deduplicated, TTL extended, no stale!
    let s2 = sample_snapshot(
        "snap-2",
        Some("r1.example"),
        "config",
        SnapshotStatus::ObservedData,
        "hash-same",
        r#"{"line_count":10}"#,
        "2026-01-01T00:04:00Z",
    );
    let (id2, dedup2, staled2) = store.append_or_dedup_canonical_snapshot(&s2).unwrap();
    assert_eq!(id2, "snap-1");
    assert!(dedup2);
    assert!(staled2.is_empty());

    let (seen, last_seen): (i64, String) = store
        .with_conn(|conn| {
            conn.query_row(
                "SELECT seen_count, last_seen_at FROM canonical_snapshots WHERE snapshot_id = 'snap-1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(Into::into)
        })
        .unwrap();
    assert_eq!(seen, 2);
    assert_eq!(last_seen, "2026-01-01T00:04:00Z");

    // Pruning at 00:06:00 (past original 00:05:00 expiry, inside extended 00:09:00 window) keeps it.
    let kept = store
        .prune_fact_intent_at("2026-01-01T00:06:00Z", 0, 0)
        .unwrap();
    assert_eq!(kept.deleted_snapshots, 0);

    // Dependent fact remains live & non-stale.
    let live = store.get_fact("F-1").unwrap().unwrap();
    assert!(live.valid);
    assert!(!live.stale);
}

#[test]
fn fact_upsert_deduplicates_with_random_id_prefix_and_chains_supersedes() {
    let store = SqliteStore::in_memory().unwrap();
    let f1 = sample_fact(
        "F-aaa",
        FactTier::L1,
        "config_state",
        "r1.example",
        "config",
        "[F-aaa] r1.example config: 10行 (0s ago)",
        r#"{"line_count":10}"#,
        "2026-01-01T00:00:00Z",
    );
    assert!(matches!(
        store.upsert_fact(&f1, &[]).unwrap(),
        FactUpsertOutcome::Inserted { ref fact_id } if fact_id == "F-aaa"
    ));

    // Different generated ID prefix & age suffix, same body -> deduplicated!
    let f1_dup = sample_fact(
        "F-bbb",
        FactTier::L1,
        "config_state",
        "r1.example",
        "config",
        "[F-bbb] r1.example config: 10行 (5m ago)",
        r#"{"line_count":10}"#,
        "2026-01-01T00:05:00Z",
    );
    assert!(matches!(
        store.upsert_fact(&f1_dup, &[]).unwrap(),
        FactUpsertOutcome::Deduplicated { ref fact_id, seen_count: 2 } if fact_id == "F-aaa"
    ));
    assert!(store.list_all_fact_supersedes().unwrap().is_empty());

    // Changed content -> new fact supersedes F-aaa.
    let f2 = sample_fact(
        "F-ccc",
        FactTier::L1,
        "config_state",
        "r1.example",
        "config",
        "[F-ccc] r1.example config: 12行 (0s ago)",
        r#"{"line_count":12}"#,
        "2026-01-01T00:10:00Z",
    );
    assert!(matches!(
        store.upsert_fact(&f2, &[]).unwrap(),
        FactUpsertOutcome::Replaced { ref fact_id, ref invalidated_fact_ids, .. }
            if fact_id == "F-ccc" && invalidated_fact_ids == &vec!["F-aaa".to_owned()]
    ));

    // Third generation -> F-ddd supersedes F-ccc.
    let f3 = sample_fact(
        "F-ddd",
        FactTier::L1,
        "config_state",
        "r1.example",
        "config",
        "[F-ddd] r1.example config: 15行 (0s ago)",
        r#"{"line_count":15}"#,
        "2026-01-01T00:15:00Z",
    );
    store.upsert_fact(&f3, &[]).unwrap();

    let edges = store.list_all_fact_supersedes().unwrap();
    assert_eq!(edges.len(), 2);
    assert!(edges
        .iter()
        .any(|e| e.new_fact_id == "F-ddd" && e.old_fact_id == "F-ccc"));
    assert!(edges
        .iter()
        .any(|e| e.new_fact_id == "F-ccc" && e.old_fact_id == "F-aaa"));

    // Old generations stay preserved with valid = false.
    assert!(!store.get_fact("F-aaa").unwrap().unwrap().valid);
    assert!(!store.get_fact("F-ccc").unwrap().unwrap().valid);
    assert!(store.get_fact("F-ddd").unwrap().unwrap().valid);

    // Head extraction returns only F-ddd.
    let live = store.list_live_facts(Some("r1.example"), 10).unwrap();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].fact_id, "F-ddd");
}

#[test]
fn find_fact_ids_by_snapshot_id_returns_only_live_head_canonical_refs() {
    let store = SqliteStore::in_memory().unwrap();
    let s1 = sample_snapshot(
        "snap-1",
        Some("r1.example"),
        "tunnel",
        SnapshotStatus::ObservedData,
        "hash-1",
        r#"{"tunnel":[{"name":"TUNNEL[1]","status":"up"}]}"#,
        "2026-01-01T00:00:00Z",
    );
    store.append_canonical_snapshot(&s1).unwrap();

    let f1 = sample_fact(
        "F-tun-1",
        FactTier::L1,
        "tunnel_state",
        "r1.example",
        "tunnel",
        "[F-tun-1] r1.example | tunnel | 1/1 up | 0s ago",
        r#"{"up":1}"#,
        "2026-01-01T00:00:00Z",
    );
    let r1 = FactRefRow {
        parent_fact_id: "F-tun-1".into(),
        ref_kind: FactRefKind::Canonical,
        ref_id: "snap-1".into(),
        ref_hash: "hash-1".into(),
    };
    store.upsert_fact(&f1, &[r1]).unwrap();
    assert_eq!(
        store.find_fact_ids_by_snapshot_id("snap-1").unwrap(),
        vec!["F-tun-1".to_owned()]
    );
    assert!(store
        .find_fact_ids_by_snapshot_id("snap-missing")
        .unwrap()
        .is_empty());

    // Replacing F-tun-1 with F-tun-2 referencing a new snapshot removes F-tun-1 from live heads.
    let s2 = sample_snapshot(
        "snap-2",
        Some("r1.example"),
        "tunnel",
        SnapshotStatus::ObservedData,
        "hash-2",
        r#"{"tunnel":[{"name":"TUNNEL[1]","status":"down"}]}"#,
        "2026-01-01T00:05:00Z",
    );
    store.append_canonical_snapshot(&s2).unwrap();
    let f2 = sample_fact(
        "F-tun-2",
        FactTier::L1,
        "tunnel_state",
        "r1.example",
        "tunnel",
        "[F-tun-2] r1.example | tunnel | 0/1 up | 0s ago",
        r#"{"up":0}"#,
        "2026-01-01T00:05:00Z",
    );
    let r2 = FactRefRow {
        parent_fact_id: "F-tun-2".into(),
        ref_kind: FactRefKind::Canonical,
        ref_id: "snap-2".into(),
        ref_hash: "hash-2".into(),
    };
    store.upsert_fact(&f2, &[r2]).unwrap();
    assert!(store
        .find_fact_ids_by_snapshot_id("snap-1")
        .unwrap()
        .is_empty());
    assert_eq!(
        store.find_fact_ids_by_snapshot_id("snap-2").unwrap(),
        vec!["F-tun-2".to_owned()]
    );
}
