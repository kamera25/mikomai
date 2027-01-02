//! Adapter implementation of `mikomai_core::domain::fact_intent::FactIntentPort`
//! backed by `mikomai_store::SqliteStore`, plus deterministic L0 canonical snapshot
//! to L1 fact and `IndexCard` projection pipelines.

use chrono::{DateTime, Utc};
use mikomai_core::domain::fact_intent::{
    compute_fact_diff, compute_snapshot_diff, CanonicalSnapshotRecord, CardSearchHit,
    EpisodicCardRecord, FactDetailRecord, FactHistoryEntry, FactIntentGraphSnapshot,
    FactIntentPort, FactProvenanceKind, FactRecord, FactRefKindSpec, FactRefRecord,
    FactSupersedesRecord, FactTierKind, FactUpsertResult, IntentRecord, IntentStatusKind,
    NewFactRecord, ObservationState, PruneFactIntentReport, RunRecord, RunStatusKind,
    SnapshotHistoryEntry, SnapshotStatusKind,
};
use mikomai_core::domain::index_card::{format_live_fact_title, CardKind, IndexCard};
use mikomai_core::domain::observation_analytics::{
    ArpNdpDualStackSummary, DefaultRouteInfo, DualStackMacEntry, ObservationAnalyticsPort,
    ObservationAnalyticsReport, TableAggregate,
};
use mikomai_core::domain::planner_action::IntentLaneSpec;
use mikomai_core::error::{CoreError, CoreResult};
use mikomai_store::error::{StoreError, StoreErrorKind};
use mikomai_store::fact_intent::{
    CanonicalSnapshotRow, CardFtsHit, EpisodicCardRow, FactProvenance, FactRefKind, FactRefRow,
    FactRow, FactTier, FactUpsertOutcome, IntentLane, IntentRow, IntentStatus, NewFactInput,
    ObservationCoverage, RunRow, RunStatus, SnapshotStatus,
};
use mikomai_store::observation_analytics::{
    analyze_observations, normalize_mac_address, ObservationInput,
};
use mikomai_store::SqliteStore;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const DEFAULT_SNAPSHOT_TTL_SEC: i64 = 300;
const PROBE_SNAPSHOT_TTL_SEC: i64 = 60;
const KNOWLEDGE_SNAPSHOT_TTL_SEC: i64 = 10 * 365 * 24 * 60 * 60;

#[derive(Clone)]
pub struct SqliteFactIntentPort {
    store: SqliteStore,
}

impl SqliteFactIntentPort {
    pub fn new(store: SqliteStore) -> Self {
        Self { store }
    }

    pub fn store(&self) -> &SqliteStore {
        &self.store
    }
}

impl FactIntentPort for SqliteFactIntentPort {
    fn create_run(&self, row: &RunRecord) -> CoreResult<()> {
        self.store.create_run(&to_store_run(row)).map_err(store_err)
    }

    fn get_run(&self, run_id: &str) -> CoreResult<Option<RunRecord>> {
        self.store
            .get_run(run_id)
            .map(|opt| opt.map(from_store_run))
            .map_err(store_err)
    }

    fn update_run_status(
        &self,
        run_id: &str,
        status: RunStatusKind,
        step_count: i64,
        updated_at: &str,
    ) -> CoreResult<()> {
        self.store
            .update_run_status(run_id, to_store_run_status(status), step_count, updated_at)
            .map_err(store_err)
    }

    fn append_canonical_snapshot(&self, row: &CanonicalSnapshotRecord) -> CoreResult<Vec<String>> {
        self.store
            .append_canonical_snapshot(&to_store_snapshot(row))
            .map_err(store_err)
    }

    fn check_observation_coverage(
        &self,
        device_id: Option<&str>,
        source_kind: &str,
    ) -> CoreResult<ObservationState> {
        let cov = self
            .store
            .check_observation_coverage(device_id, source_kind)
            .map_err(store_err)?;
        Ok(match cov {
            ObservationCoverage::ObservedData(s) => ObservationState::ObservedData {
                snapshot: from_store_snapshot(s),
            },
            ObservationCoverage::ObservedEmpty(s) => ObservationState::ObservedEmpty {
                snapshot: from_store_snapshot(s),
            },
            ObservationCoverage::Error(s) => ObservationState::Error {
                snapshot: from_store_snapshot(s),
            },
            ObservationCoverage::Unobserved => ObservationState::Unobserved,
        })
    }

    fn upsert_fact(
        &self,
        input: &NewFactRecord,
        refs: &[FactRefRecord],
    ) -> CoreResult<FactUpsertResult> {
        let store_refs: Vec<FactRefRow> = refs.iter().map(to_store_fact_ref).collect();
        let outcome = self
            .store
            .upsert_fact(&to_store_new_fact(input), &store_refs)
            .map_err(store_err)?;
        Ok(match outcome {
            FactUpsertOutcome::Inserted { fact_id } => FactUpsertResult::Inserted { fact_id },
            FactUpsertOutcome::Deduplicated {
                fact_id,
                seen_count,
            } => FactUpsertResult::Deduplicated {
                fact_id,
                seen_count,
            },
            FactUpsertOutcome::Replaced {
                fact_id,
                invalidated_fact_ids,
                staled_fact_ids,
            } => FactUpsertResult::Replaced {
                fact_id,
                invalidated_fact_ids,
                staled_fact_ids,
            },
        })
    }

    fn list_live_facts(
        &self,
        subject_id: Option<&str>,
        limit: usize,
    ) -> CoreResult<Vec<FactRecord>> {
        self.store
            .list_live_facts(subject_id, limit)
            .map(|rows| rows.into_iter().map(from_store_fact).collect())
            .map_err(store_err)
    }

    fn get_fact(&self, fact_id: &str) -> CoreResult<Option<FactRecord>> {
        self.store
            .get_fact(fact_id)
            .map(|opt| opt.map(from_store_fact))
            .map_err(store_err)
    }

    fn get_fact_detail(
        &self,
        fact_id: &str,
        now_rfc3339: &str,
    ) -> CoreResult<Option<FactDetailRecord>> {
        let Some(fact_row) = self.store.get_fact(fact_id).map_err(store_err)? else {
            return Ok(None);
        };
        let refs = self.store.list_fact_refs(fact_id).map_err(store_err)?;
        let mut snapshots = Vec::new();
        for r in refs {
            if r.ref_kind == FactRefKind::Canonical {
                if let Some(snap) = self
                    .store
                    .get_canonical_snapshot(&r.ref_id)
                    .map_err(store_err)?
                {
                    snapshots.push(from_store_snapshot(snap));
                }
            }
        }
        let default_ttl = match fact_row.fact_type.as_str() {
            "ping_reachability" | "tcp_reachability" => PROBE_SNAPSHOT_TTL_SEC,
            "rag_reference" => KNOWLEDGE_SNAPSHOT_TTL_SEC,
            _ => DEFAULT_SNAPSHOT_TTL_SEC,
        };
        let ttl_sec = snapshots
            .iter()
            .map(|s| s.ttl_sec)
            .min()
            .unwrap_or(default_ttl);
        let age_sec = compute_elapsed_secs(&fact_row.last_seen_at, now_rfc3339);
        let expired = if fact_row.fact_type == "rag_reference" {
            !fact_row.valid || fact_row.stale
        } else {
            !fact_row.valid || fact_row.stale || age_sec > ttl_sec
        };
        let recommended_tool = match fact_row.fact_type.as_str() {
            "ping_reachability" => Some("self_network_ping".into()),
            "tcp_reachability" => Some("self_network_test_connection".into()),
            "routing_summary" => Some("fetch_routing".into()),
            "arp_table_summary" => Some("get_state(resource=arp)".into()),
            "ndp_table_summary" => Some("get_state(resource=ndp)".into()),
            "mac_table_summary" => Some("get_state(resource=mac_entry)".into()),
            "rag_reference" => Some("query_rag".into()),
            "config_state" => Some("fetch_config".into()),
            "graph_neighbors"
            | "graph_path"
            | "graph_impact"
            | "graph_route_impact"
            | "graph_common_transit"
            | "graph_vlan_continuity"
            | "locate_endpoint" => Some(fact_row.fact_type.clone()),
            ft if ft.ends_with("_state") => {
                let res = ft.trim_end_matches("_state");
                Some(format!("get_state(resource={res})"))
            }
            _ => None,
        };
        Ok(Some(FactDetailRecord {
            fact: from_store_fact(fact_row),
            snapshots,
            expired,
            age_sec,
            ttl_sec,
            recommended_tool,
        }))
    }

    fn find_fact_ids_by_snapshot_id(&self, snapshot_id: &str) -> CoreResult<Vec<String>> {
        self.store
            .find_fact_ids_by_snapshot_id(snapshot_id)
            .map_err(store_err)
    }

    fn enqueue_intents(&self, rows: &[IntentRecord]) -> CoreResult<()> {
        let store_rows: Vec<IntentRow> = rows.iter().map(to_store_intent).collect();
        self.store.enqueue_intents(&store_rows).map_err(store_err)
    }

    fn list_intents_for_run(
        &self,
        run_id: &str,
        status: Option<IntentStatusKind>,
    ) -> CoreResult<Vec<IntentRecord>> {
        self.store
            .list_intents_for_run(run_id, status.map(to_store_intent_status))
            .map(|rows| rows.into_iter().map(from_store_intent).collect())
            .map_err(store_err)
    }

    fn update_intent_status(
        &self,
        intent_id: &str,
        status: IntentStatusKind,
        result_fact_ids: &[String],
        error_summary: Option<&str>,
        finished_at: Option<&str>,
    ) -> CoreResult<()> {
        self.store
            .update_intent_status(
                intent_id,
                to_store_intent_status(status),
                result_fact_ids,
                error_summary,
                finished_at,
            )
            .map_err(store_err)
    }

    fn insert_episodic_card(&self, card: &EpisodicCardRecord, keywords: &str) -> CoreResult<()> {
        self.store
            .insert_episodic_card(&to_store_episodic_card(card), keywords)
            .map_err(store_err)
    }

    fn list_recent_episodic_cards(&self, limit: usize) -> CoreResult<Vec<EpisodicCardRecord>> {
        self.store
            .list_recent_episodic_cards(limit)
            .map(|rows| rows.into_iter().map(from_store_episodic_card).collect())
            .map_err(store_err)
    }

    fn search_cards_fts(&self, query: &str, limit: usize) -> CoreResult<Vec<CardSearchHit>> {
        self.store
            .search_cards_fts(query, limit)
            .map(|rows| rows.into_iter().map(from_store_fts_hit).collect())
            .map_err(store_err)
    }

    fn record_tool_observation(
        &self,
        tool_kind: &str,
        device_id: Option<&str>,
        raw_command: Option<&str>,
        payload_json: &str,
        observed_at: &str,
    ) -> CoreResult<Vec<IndexCard>> {
        ingest_tool_observation(
            &self.store,
            tool_kind,
            device_id,
            raw_command,
            payload_json,
            observed_at,
        )
    }

    fn load_fact_intent_graph(
        &self,
        include_invalid: bool,
        limit: usize,
    ) -> CoreResult<FactIntentGraphSnapshot> {
        let runs = self
            .store
            .list_recent_runs(limit)
            .map_err(store_err)?
            .into_iter()
            .map(from_store_run)
            .collect();
        let intents = self
            .store
            .list_recent_intents(limit)
            .map_err(store_err)?
            .into_iter()
            .map(from_store_intent)
            .collect();
        let snapshots = self
            .store
            .list_canonical_snapshots(include_invalid, limit)
            .map_err(store_err)?
            .into_iter()
            .map(from_store_snapshot)
            .collect();
        let facts: Vec<FactRecord> = self
            .store
            .list_facts(include_invalid, limit)
            .map_err(store_err)?
            .into_iter()
            .map(from_store_fact)
            .collect();
        let loaded_fact_ids: std::collections::HashSet<&str> =
            facts.iter().map(|f| f.fact_id.as_str()).collect();
        let fact_refs = self
            .store
            .list_all_fact_refs()
            .map_err(store_err)?
            .into_iter()
            .filter(|r| loaded_fact_ids.contains(r.parent_fact_id.as_str()))
            .map(from_store_fact_ref)
            .collect();
        let supersedes_edges = self
            .store
            .list_all_fact_supersedes()
            .map_err(store_err)?
            .into_iter()
            .filter(|e| {
                loaded_fact_ids.contains(e.new_fact_id.as_str())
                    || loaded_fact_ids.contains(e.old_fact_id.as_str())
            })
            .map(|e| FactSupersedesRecord {
                new_fact_id: e.new_fact_id,
                old_fact_id: e.old_fact_id,
                created_at: e.created_at,
            })
            .collect();
        let episodic_cards = self
            .store
            .list_recent_episodic_cards(limit)
            .map_err(store_err)?
            .into_iter()
            .map(from_store_episodic_card)
            .collect();
        Ok(FactIntentGraphSnapshot {
            runs,
            intents,
            snapshots,
            facts,
            fact_refs,
            supersedes_edges,
            episodic_cards,
        })
    }

    fn prune_fact_intent(
        &self,
        retention_sec: i64,
        keep_snapshots_per_key: usize,
    ) -> CoreResult<PruneFactIntentReport> {
        let res = self
            .store
            .prune_fact_intent(retention_sec, keep_snapshots_per_key)
            .map_err(store_err)?;
        Ok(PruneFactIntentReport {
            deleted_facts: res.deleted_facts,
            deleted_snapshots: res.deleted_snapshots,
        })
    }

    fn get_fact_history(
        &self,
        fact_type: &str,
        subject_id: &str,
        dedup_key: &str,
        limit: usize,
    ) -> CoreResult<Vec<FactHistoryEntry>> {
        let rows: Vec<FactRecord> = self
            .store
            .list_fact_history(fact_type, subject_id, dedup_key, limit)
            .map_err(store_err)?
            .into_iter()
            .map(from_store_fact)
            .collect();
        let mut out = Vec::with_capacity(rows.len());
        for (idx, fact) in rows.iter().enumerate() {
            let diff_from_previous = rows.get(idx + 1).map(|prev| compute_fact_diff(prev, fact));
            out.push(FactHistoryEntry {
                fact: fact.clone(),
                diff_from_previous,
            });
        }
        Ok(out)
    }

    fn get_snapshot_history(
        &self,
        device_id: Option<&str>,
        source_kind: &str,
        raw_command: Option<&str>,
        limit: usize,
    ) -> CoreResult<Vec<SnapshotHistoryEntry>> {
        let rows: Vec<CanonicalSnapshotRecord> = self
            .store
            .list_canonical_snapshot_history(device_id, source_kind, raw_command, limit)
            .map_err(store_err)?
            .into_iter()
            .map(from_store_snapshot)
            .collect();
        let mut out = Vec::with_capacity(rows.len());
        for (idx, snapshot) in rows.iter().enumerate() {
            let diff_from_previous = rows
                .get(idx + 1)
                .map(|prev| compute_snapshot_diff(prev, snapshot));
            out.push(SnapshotHistoryEntry {
                snapshot: snapshot.clone(),
                diff_from_previous,
            });
        }
        Ok(out)
    }
}

/// Stateless SQLite-backed implementation of `ObservationAnalyticsPort`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SqliteObservationAnalytics;

impl ObservationAnalyticsPort for SqliteObservationAnalytics {
    fn analyze_evidence(
        &self,
        evidence: &[mikomai_core::Evidence],
    ) -> CoreResult<ObservationAnalyticsReport> {
        let inputs: Vec<ObservationInput> = evidence
            .iter()
            .map(|item| ObservationInput {
                tool: item.source.tool.clone(),
                request: item.source.request.clone(),
                success: item.source.success,
                content: item.content.clone(),
            })
            .collect();
        let output = analyze_observations(&inputs).map_err(store_err)?;
        Ok(ObservationAnalyticsReport {
            tables: output
                .tables
                .into_iter()
                .map(|t| TableAggregate {
                    table_key: t.table_key,
                    total: t.total,
                    by_iface: t.by_iface,
                    state_field: t.state_field,
                    by_state: t.by_state,
                    by_iface_state: t.by_iface_state,
                })
                .collect(),
            arp_ndp_dual_stack: output.arp_ndp_dual_stack.map(|ds| ArpNdpDualStackSummary {
                arp_total: ds.arp_total,
                ndp_total: ds.ndp_total,
                arp_by_iface: ds.arp_by_iface,
                arp_unique_macs_by_iface: ds.arp_unique_macs_by_iface,
                ndp_by_iface: ds.ndp_by_iface,
                ndp_unique_macs_by_iface: ds.ndp_unique_macs_by_iface,
                dual_stack_macs: ds
                    .dual_stack_macs
                    .into_iter()
                    .map(|e| DualStackMacEntry {
                        mac: e.mac,
                        ipv4_entries: e.ipv4_entries,
                        ipv6_entries: e.ipv6_entries,
                        ndp_total_count: e.ndp_total_count,
                        ndp_by_iface: e.ndp_by_iface,
                    })
                    .collect(),
                ipv6_to_macs: ds.ipv6_to_macs,
                all_macs: ds.all_macs,
            }),
            default_routes: output
                .default_routes
                .into_iter()
                .map(|r| DefaultRouteInfo {
                    family: r.family,
                    destination: r.destination,
                    gateway: r.gateway,
                    interface: r.interface,
                    route_type: r.route_type,
                })
                .collect(),
        })
    }
}

fn ingest_tool_observation(
    store: &SqliteStore,
    tool_kind: &str,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
    observed_at: &str,
) -> CoreResult<Vec<IndexCard>> {
    match tool_kind {
        "fetch_routing" | "routing" | "routes" | "self_network_route" => {
            ingest_routing_observation(store, device_id, raw_command, payload_json, observed_at)
        }
        "mac_table" | "mac_entry" => {
            ingest_mac_observation(store, device_id, raw_command, payload_json, observed_at)
        }
        "arp" | "fetch_arp" | "self_network_arp" => ingest_neighbor_observation(
            store,
            "arp",
            "arp_table",
            "mac_address",
            device_id,
            raw_command,
            payload_json,
            observed_at,
        ),
        "ndp" => ingest_neighbor_observation(
            store,
            "ndp",
            "ndp",
            "link_layer_address",
            device_id,
            raw_command,
            payload_json,
            observed_at,
        ),
        "graph_neighbors"
        | "locate_endpoint"
        | "graph_path"
        | "graph_impact"
        | "graph_route_impact"
        | "graph_common_transit"
        | "graph_vlan_continuity" => ingest_graph_observation(
            store,
            tool_kind,
            device_id,
            raw_command,
            payload_json,
            observed_at,
        ),
        "self_network_ping" | "ping" => {
            ingest_ping_observation(store, device_id, raw_command, payload_json, observed_at)
        }
        "self_network_test_connection" | "self_network_test_net_connection" | "tcp_probe" => {
            ingest_tcp_connection_observation(
                store,
                device_id,
                raw_command,
                payload_json,
                observed_at,
            )
        }
        "query_rag" | "query_nw_db" | "network_query_nw_db" | "prefetch_rag" => {
            ingest_rag_observation(store, device_id, raw_command, payload_json, observed_at)
        }
        "config" | "fetch_config" => {
            ingest_config_observation(store, device_id, raw_command, payload_json, observed_at)
        }
        "tunnel"
        | "interfaces"
        | "system"
        | "lldp"
        | "bgp"
        | "ospf"
        | "ospf_neighbor"
        | "isis"
        | "bfd"
        | "vrrp"
        | "lacp"
        | "routing_policy"
        | "prefix_set"
        | "policy_forwarding"
        | "acl_entry"
        | "acl_binding"
        | "nat"
        | "dhcp_relay"
        | "qos"
        | "qos_interface"
        | "pim"
        | "igmp"
        | "mpls"
        | "dns_server"
        | "syslog_server"
        | "aaa_server"
        | "snmp"
        | "snmp_get"
        | "snmp_walk"
        | "self_network_dns"
        | "self_network_traceroute"
        | "telemetry_subscription"
        | "platform_component"
        | "ipsec_connection"
        | "ike_sa" => ingest_generic_state_observation(
            store,
            tool_kind,
            device_id,
            raw_command,
            payload_json,
            observed_at,
        ),
        _ => Ok(Vec::new()),
    }
}

#[allow(clippy::too_many_arguments)]
fn ingest_neighbor_observation(
    store: &SqliteStore,
    source_kind: &str,
    table_key: &str,
    mac_field: &str,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
    observed_at: &str,
) -> CoreResult<Vec<IndexCard>> {
    let mut total = 0usize;
    let mut by_iface = std::collections::BTreeMap::<String, usize>::new();
    let mut unique_macs = std::collections::BTreeSet::<String>::new();
    if let Ok(serde_json::Value::Object(obj)) =
        serde_json::from_str::<serde_json::Value>(payload_json)
    {
        if let Some(arr) = obj.get(table_key).and_then(serde_json::Value::as_array) {
            total = arr.len();
            for entry in arr {
                let iface = entry
                    .get("interface")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("unknown");
                *by_iface.entry(iface.to_string()).or_default() += 1;
                if let Some(mac) = entry
                    .get(mac_field)
                    .and_then(serde_json::Value::as_str)
                    .map(normalize_mac_address)
                    .filter(|m| !m.is_empty())
                {
                    unique_macs.insert(mac);
                }
            }
        }
    }

    let subject = device_id.unwrap_or("unknown");
    let status = if total == 0 {
        SnapshotStatus::ObservedEmpty
    } else {
        SnapshotStatus::ObservedData
    };
    let hash = sha256_hex(payload_json);
    let (snap_id, _, _) = store
        .append_or_dedup_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: format!("snap-{source_kind}-{}", short_id()),
            device_id: device_id.map(str::to_owned),
            source_kind: source_kind.into(),
            status,
            content_hash: hash.clone(),
            payload_json: payload_json.into(),
            raw_command: raw_command.map(str::to_owned),
            observed_at: observed_at.into(),
            ttl_sec: DEFAULT_SNAPSHOT_TTL_SEC,
            valid: true,
        })
        .map_err(store_err)?;

    let fact_id = format!("F-{}", short_id());
    let metric = format!("{total}件 (unique MAC: {})", unique_macs.len());
    let title = format_live_fact_title(&fact_id, subject, source_kind, &metric, &[], "0s ago");
    let body = serde_json::json!({
        "table_key": table_key,
        "count": total,
        "unique_mac_count": unique_macs.len(),
        "by_interface": by_iface,
    })
    .to_string();
    let outcome = store
        .upsert_fact(
            &NewFactInput {
                fact_id: fact_id.clone(),
                tier: FactTier::L1,
                provenance: FactProvenance::Deterministic,
                fact_type: format!("{source_kind}_table_summary"),
                subject_id: subject.into(),
                dedup_key: source_kind.into(),
                title: title.clone(),
                body_json: body.clone(),
                anomaly_flags: Vec::new(),
                observed_at: observed_at.into(),
                fts_keywords: format!("{subject} {source_kind} {table_key}"),
            },
            &[FactRefRow {
                parent_fact_id: fact_id,
                ref_kind: FactRefKind::Canonical,
                ref_id: snap_id,
                ref_hash: hash,
            }],
        )
        .map_err(store_err)?;
    let l1_fact_id = outcome_fact_id(outcome);
    let mut cards = vec![IndexCard {
        card_id: l1_fact_id,
        kind: CardKind::LiveFact,
        subject_id: subject.into(),
        title,
        anomaly_flags: Vec::new(),
        body: Some(body),
        age_label: "0s ago".into(),
    }];
    // Derive persistent L2 ARP×NDP dual-stack correlation fact when both L1 facts exist.
    if matches!(source_kind, "arp" | "ndp") {
        if let Ok(Some(l2_card)) =
            derive_arp_ndp_dual_stack_l2_fact(store, subject, observed_at)
        {
            cards.push(l2_card);
        }
    }
    Ok(cards)
}

/// Persists an L2 derived `arp_ndp_dual_stack` fact referencing both the live
/// `arp` and `ndp` L1 facts via `fact_refs` so updating either automatically
/// propagates `stale = 1` to the correlation fact.
fn derive_arp_ndp_dual_stack_l2_fact(
    store: &SqliteStore,
    subject: &str,
    observed_at: &str,
) -> CoreResult<Option<IndexCard>> {
    let live = store
        .list_live_facts(Some(subject), 50)
        .map_err(store_err)?;
    let arp_fact = live.iter().find(|f| f.fact_type == "arp_table_summary");
    let ndp_fact = live.iter().find(|f| f.fact_type == "ndp_table_summary");
    let (Some(arp_f), Some(ndp_f)) = (arp_fact, ndp_fact) else {
        return Ok(None);
    };
    let snaps = store
        .list_canonical_snapshots(false, 100)
        .map_err(store_err)?;
    let arp_s = snaps
        .iter()
        .find(|s| s.device_id.as_deref() == Some(subject) && s.source_kind == "arp");
    let ndp_s = snaps
        .iter()
        .find(|s| s.device_id.as_deref() == Some(subject) && s.source_kind == "ndp");
    let (Some(arp_s), Some(ndp_s)) = (arp_s, ndp_s) else {
        return Ok(None);
    };
    if arp_s.status != SnapshotStatus::ObservedData
        || ndp_s.status != SnapshotStatus::ObservedData
    {
        return Ok(None);
    }
    let mut arp_by_mac = std::collections::BTreeMap::<String, Vec<String>>::new();
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&arp_s.payload_json) {
        for entry in val
            .get("arp_table")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
        {
            if let (Some(ip), Some(mac)) = (
                entry.get("ip_address").and_then(serde_json::Value::as_str),
                entry
                    .get("mac_address")
                    .and_then(serde_json::Value::as_str)
                    .map(normalize_mac_address)
                    .filter(|m| !m.is_empty()),
            ) {
                arp_by_mac.entry(mac).or_default().push(ip.to_owned());
            }
        }
    }
    let mut dual_stack = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&ndp_s.payload_json) {
        for entry in val
            .get("ndp")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
        {
            if let (Some(ip), Some(mac)) = (
                entry.get("ip_address").and_then(serde_json::Value::as_str),
                entry
                    .get("link_layer_address")
                    .and_then(serde_json::Value::as_str)
                    .map(normalize_mac_address)
                    .filter(|m| !m.is_empty()),
            ) {
                if let Some(v4_ips) = arp_by_mac.get(&mac) {
                    if seen.insert(mac.clone()) {
                        dual_stack.push(serde_json::json!({
                            "mac": mac,
                            "ipv4": v4_ips,
                            "ipv6_sample": ip,
                        }));
                    }
                }
            }
        }
    }
    let count = dual_stack.len();
    let fact_id = format!("F-{}", short_id());
    let metric = format!("dual-stack MAC: {count}件");
    let title = format_live_fact_title(
        &fact_id,
        subject,
        "arp_ndp_dual_stack",
        &metric,
        &[],
        "0s ago",
    );
    let body = serde_json::json!({
        "resource": "arp_ndp_dual_stack",
        "dual_stack_mac_count": count,
        "entries": dual_stack,
    })
    .to_string();
    let arp_hash = sha256_hex(&arp_f.body_json);
    let ndp_hash = sha256_hex(&ndp_f.body_json);
    let outcome = store
        .upsert_fact(
            &NewFactInput {
                fact_id: fact_id.clone(),
                tier: FactTier::L2,
                provenance: FactProvenance::Deterministic,
                fact_type: "arp_ndp_dual_stack".into(),
                subject_id: subject.into(),
                dedup_key: "arp_ndp_dual_stack".into(),
                title: title.clone(),
                body_json: body.clone(),
                anomaly_flags: Vec::new(),
                observed_at: observed_at.into(),
                fts_keywords: format!("{subject} arp ndp dual_stack mac"),
            },
            &[
                FactRefRow {
                    parent_fact_id: fact_id.clone(),
                    ref_kind: FactRefKind::Fact,
                    ref_id: arp_f.fact_id.clone(),
                    ref_hash: arp_hash,
                },
                FactRefRow {
                    parent_fact_id: fact_id,
                    ref_kind: FactRefKind::Fact,
                    ref_id: ndp_f.fact_id.clone(),
                    ref_hash: ndp_hash,
                },
            ],
        )
        .map_err(store_err)?;
    Ok(Some(IndexCard {
        card_id: outcome_fact_id(outcome),
        kind: CardKind::LiveFact,
        subject_id: subject.into(),
        title,
        anomaly_flags: Vec::new(),
        body: Some(body),
        age_label: "0s ago".into(),
    }))
}

#[derive(Debug, Default, Deserialize)]
struct RoutingPayload {
    #[serde(default)]
    family: Option<String>,
    #[serde(default)]
    routes: Vec<RouteItem>,
    #[serde(default)]
    ipv4_routes: Vec<RouteItem>,
    #[serde(default)]
    ipv6_routes: Vec<RouteItem>,
    #[serde(default)]
    has_ipv4_default: Option<bool>,
    #[serde(default)]
    has_ipv6_default: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
struct RouteItem {
    #[serde(default)]
    prefix: Option<String>,
    #[serde(default)]
    destination: Option<String>,
}

impl RouteItem {
    fn dest_str(&self) -> &str {
        self.prefix
            .as_deref()
            .or(self.destination.as_deref())
            .unwrap_or("")
            .trim()
    }
}

fn ingest_routing_observation(
    store: &SqliteStore,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
    observed_at: &str,
) -> CoreResult<Vec<IndexCard>> {
    let parsed: RoutingPayload = serde_json::from_str(payload_json).unwrap_or_default();
    let subject = device_id.unwrap_or("unknown");

    let mut v4_routes = Vec::new();
    let mut v6_routes = Vec::new();
    for r in &parsed.routes {
        if r.dest_str().contains(':') {
            v6_routes.push(r.dest_str());
        } else if !r.dest_str().is_empty() {
            v4_routes.push(r.dest_str());
        }
    }
    for r in &parsed.ipv4_routes {
        if !r.dest_str().is_empty() {
            v4_routes.push(r.dest_str());
        }
    }
    for r in &parsed.ipv6_routes {
        if !r.dest_str().is_empty() {
            v6_routes.push(r.dest_str());
        }
    }

    let family = parsed.family.as_deref().unwrap_or("both").to_lowercase();
    let record_v4 = family == "ipv4" || family == "v4" || family == "both" || family == "all";
    let record_v6 = family == "ipv6" || family == "v6" || family == "both" || family == "all";

    let mut cards = Vec::new();
    let mut anomaly_flags = Vec::new();
    let mut refs = Vec::new();

    if record_v4 {
        let has_default = parsed.has_ipv4_default.unwrap_or_else(|| {
            v4_routes
                .iter()
                .any(|p| *p == "0.0.0.0/0" || *p == "default")
        });
        let status = if v4_routes.is_empty() {
            SnapshotStatus::ObservedEmpty
        } else {
            SnapshotStatus::ObservedData
        };
        let hash = sha256_hex(payload_json);
        let snap_id = format!("snap-rt4-{}", short_id());
        let snap = CanonicalSnapshotRow {
            snapshot_id: snap_id.clone(),
            device_id: device_id.map(str::to_owned),
            source_kind: "routing_v4".into(),
            status,
            content_hash: hash.clone(),
            payload_json: payload_json.into(),
            raw_command: raw_command.map(str::to_owned),
            observed_at: observed_at.into(),
            ttl_sec: DEFAULT_SNAPSHOT_TTL_SEC,
            valid: true,
        };
        let (snap_id, _, _) = store
            .append_or_dedup_canonical_snapshot(&snap)
            .map_err(store_err)?;
        refs.push(FactRefRow {
            parent_fact_id: String::new(),
            ref_kind: FactRefKind::Canonical,
            ref_id: snap_id,
            ref_hash: hash,
        });
        if !has_default {
            anomaly_flags.push("ipv4_default_missing".into());
        }
    }

    if record_v6 {
        let has_default = parsed
            .has_ipv6_default
            .unwrap_or_else(|| v6_routes.iter().any(|p| *p == "::/0" || *p == "default"));
        let status = if v6_routes.is_empty() {
            SnapshotStatus::ObservedEmpty
        } else {
            SnapshotStatus::ObservedData
        };
        let hash = sha256_hex(payload_json);
        let snap_id = format!("snap-rt6-{}", short_id());
        let snap = CanonicalSnapshotRow {
            snapshot_id: snap_id.clone(),
            device_id: device_id.map(str::to_owned),
            source_kind: "routing_v6".into(),
            status,
            content_hash: hash.clone(),
            payload_json: payload_json.into(),
            raw_command: raw_command.map(str::to_owned),
            observed_at: observed_at.into(),
            ttl_sec: DEFAULT_SNAPSHOT_TTL_SEC,
            valid: true,
        };
        let (snap_id, _, _) = store
            .append_or_dedup_canonical_snapshot(&snap)
            .map_err(store_err)?;
        refs.push(FactRefRow {
            parent_fact_id: String::new(),
            ref_kind: FactRefKind::Canonical,
            ref_id: snap_id,
            ref_hash: hash,
        });
        if !has_default {
            anomaly_flags.push("ipv6_default_missing".into());
        }
    }

    let total = v4_routes.len() + v6_routes.len();
    let label = match (record_v4, record_v6) {
        (true, true) => "routing(v4/v6)",
        (true, false) => "routing(v4)",
        _ => "routing(v6)",
    };
    let fact_id = format!("F-{}", short_id());
    let metric = format!("{total}件");
    let title = format_live_fact_title(&fact_id, subject, label, &metric, &anomaly_flags, "0s ago");
    for r in &mut refs {
        r.parent_fact_id = fact_id.clone();
    }
    let body = format!(
        r#"{{"v4_count":{},"v6_count":{},"total":{}}}"#,
        v4_routes.len(),
        v6_routes.len(),
        total
    );
    let outcome = store
        .upsert_fact(
            &NewFactInput {
                fact_id: fact_id.clone(),
                tier: FactTier::L1,
                provenance: FactProvenance::Deterministic,
                fact_type: "routing_summary".into(),
                subject_id: subject.into(),
                dedup_key: label.into(),
                title: title.clone(),
                body_json: body.clone(),
                anomaly_flags: anomaly_flags.clone(),
                observed_at: observed_at.into(),
                fts_keywords: format!("{subject} {label} routing {}", anomaly_flags.join(" ")),
            },
            &refs,
        )
        .map_err(store_err)?;
    let persisted_id = outcome_fact_id(outcome);
    cards.push(IndexCard {
        card_id: persisted_id,
        kind: CardKind::LiveFact,
        subject_id: subject.into(),
        title,
        anomaly_flags,
        body: Some(body),
        age_label: "0s ago".into(),
    });
    Ok(cards)
}

#[derive(Debug, Default, Deserialize)]
struct MacTablePayload {
    #[serde(default, alias = "mac_entry")]
    entries: Vec<MacEntryItem>,
    #[serde(default)]
    truncated: bool,
}

#[derive(Debug, Default, Deserialize, serde::Serialize)]
struct MacEntryItem {
    #[serde(default, alias = "mac_address")]
    mac: Option<String>,
    #[serde(default)]
    interface: Option<String>,
    #[serde(default)]
    vlan: Option<u64>,
    #[serde(default)]
    entry_type: Option<String>,
}

fn ingest_mac_observation(
    store: &SqliteStore,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
    observed_at: &str,
) -> CoreResult<Vec<IndexCard>> {
    let parsed: MacTablePayload = serde_json::from_str(payload_json).unwrap_or_default();
    let subject = device_id.unwrap_or("unknown");
    let count = parsed.entries.len();
    let _first_mac = parsed.entries.first().and_then(|e| e.mac.as_deref());
    let status = if count == 0 {
        SnapshotStatus::ObservedEmpty
    } else {
        SnapshotStatus::ObservedData
    };
    let hash = sha256_hex(payload_json);
    let (snap_id, _, _) = store
        .append_or_dedup_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: format!("snap-mac-{}", short_id()),
            device_id: device_id.map(str::to_owned),
            source_kind: "mac_table".into(),
            status,
            content_hash: hash.clone(),
            payload_json: payload_json.into(),
            raw_command: raw_command.map(str::to_owned),
            observed_at: observed_at.into(),
            ttl_sec: DEFAULT_SNAPSHOT_TTL_SEC,
            valid: true,
        })
        .map_err(store_err)?;

    let mut anomaly_flags = Vec::new();
    if parsed.truncated {
        anomaly_flags.push("mac_table_truncated".into());
    }
    let fact_id = format!("F-{}", short_id());
    let metric = format!("{count}件");
    let title = format_live_fact_title(
        &fact_id,
        subject,
        "mac_table",
        &metric,
        &anomaly_flags,
        "0s ago",
    );
    let sample_entries: Vec<&MacEntryItem> = parsed.entries.iter().take(50).collect();
    let body = serde_json::json!({
        "count": count,
        "truncated": parsed.truncated,
        "entries": sample_entries,
    })
    .to_string();
    let outcome = store
        .upsert_fact(
            &NewFactInput {
                fact_id: fact_id.clone(),
                tier: FactTier::L1,
                provenance: FactProvenance::Deterministic,
                fact_type: "mac_table_summary".into(),
                subject_id: subject.into(),
                dedup_key: "mac_table".into(),
                title: title.clone(),
                body_json: body.clone(),
                anomaly_flags: anomaly_flags.clone(),
                observed_at: observed_at.into(),
                fts_keywords: format!("{subject} mac_table {}", anomaly_flags.join(" ")),
            },
            &[FactRefRow {
                parent_fact_id: fact_id,
                ref_kind: FactRefKind::Canonical,
                ref_id: snap_id,
                ref_hash: hash,
            }],
        )
        .map_err(store_err)?;
    Ok(vec![IndexCard {
        card_id: outcome_fact_id(outcome),
        kind: CardKind::LiveFact,
        subject_id: subject.into(),
        title,
        anomaly_flags,
        body: Some(body),
        age_label: "0s ago".into(),
    }])
}

#[derive(Debug, Default, Deserialize)]
struct GraphPayload {
    #[serde(default)]
    neighbors: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    matches: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    hops: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    affected_devices: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    affected_subnets: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    invalidated_routes: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    affected_endpoints: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    isolated_devices: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    edge_ports: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    sightings: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    blackholed_scopes: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    fallback_scopes: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    loop_risk_scopes: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    dominators: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    partial_overlaps: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    islands: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    breaks: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    unresolved_peers: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    missing_hops: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    missing_resources: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    stale_nodes: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    certainty: Option<String>,
}

fn ingest_graph_observation(
    store: &SqliteStore,
    tool_kind: &str,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
    observed_at: &str,
) -> CoreResult<Vec<IndexCard>> {
    let parsed: GraphPayload = serde_json::from_str(payload_json).unwrap_or_default();
    let subject = device_id.unwrap_or("topology");
    let count = parsed.neighbors.len()
        + parsed.matches.len()
        + parsed.hops.len()
        + parsed.affected_devices.len()
        + parsed.affected_subnets.len()
        + parsed.invalidated_routes.len()
        + parsed.affected_endpoints.len()
        + parsed.isolated_devices.len()
        + parsed.edge_ports.len()
        + parsed.sightings.len()
        + parsed.blackholed_scopes.len()
        + parsed.fallback_scopes.len()
        + parsed.loop_risk_scopes.len()
        + parsed.dominators.len()
        + parsed.partial_overlaps.len()
        + parsed.islands.len()
        + parsed.breaks.len();
    let status = if count == 0 {
        SnapshotStatus::ObservedEmpty
    } else {
        SnapshotStatus::ObservedData
    };
    let hash = sha256_hex(payload_json);
    let (snap_id, _, _) = store
        .append_or_dedup_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: format!("snap-gr-{}", short_id()),
            device_id: device_id.map(str::to_owned),
            source_kind: tool_kind.into(),
            status,
            content_hash: hash.clone(),
            payload_json: payload_json.into(),
            raw_command: raw_command.map(str::to_owned),
            observed_at: observed_at.into(),
            ttl_sec: DEFAULT_SNAPSHOT_TTL_SEC,
            valid: true,
        })
        .map_err(store_err)?;

    let mut anomaly_flags = Vec::new();
    if !parsed.unresolved_peers.is_empty() {
        anomaly_flags.push("unresolved_peer".into());
    }
    if !parsed.missing_hops.is_empty() {
        anomaly_flags.push("missing_hop".into());
    }
    if !parsed.missing_resources.is_empty() {
        anomaly_flags.push("missing_resources".into());
    }
    if parsed.certainty.as_deref() == Some("unknown") {
        anomaly_flags.push("uncertain".into());
    }
    if !parsed.stale_nodes.is_empty() {
        anomaly_flags.push("stale_nodes".into());
    }

    let fact_id = format!("F-{}", short_id());
    let metric = format!("{count}件");
    let title = format_live_fact_title(
        &fact_id,
        subject,
        tool_kind,
        &metric,
        &anomaly_flags,
        "0s ago",
    );
    let body = format!(
        r#"{{"tool":"{tool_kind}","count":{count},"unresolved_peers":{},"missing_hops":{},"stale_nodes":{}}}"#,
        parsed.unresolved_peers.len(),
        parsed.missing_hops.len(),
        parsed.stale_nodes.len()
    );
    let outcome = store
        .upsert_fact(
            &NewFactInput {
                fact_id: fact_id.clone(),
                tier: FactTier::L1,
                provenance: FactProvenance::Deterministic,
                fact_type: tool_kind.into(),
                subject_id: subject.into(),
                dedup_key: tool_kind.into(),
                title: title.clone(),
                body_json: body.clone(),
                anomaly_flags: anomaly_flags.clone(),
                observed_at: observed_at.into(),
                fts_keywords: format!("{subject} {tool_kind} {}", anomaly_flags.join(" ")),
            },
            &[FactRefRow {
                parent_fact_id: fact_id,
                ref_kind: FactRefKind::Canonical,
                ref_id: snap_id,
                ref_hash: hash,
            }],
        )
        .map_err(store_err)?;
    Ok(vec![IndexCard {
        card_id: outcome_fact_id(outcome),
        kind: CardKind::LiveFact,
        subject_id: subject.into(),
        title,
        anomaly_flags,
        body: Some(body),
        age_label: "0s ago".into(),
    }])
}

#[derive(Debug, Default)]
struct ParsedPingSummary {
    host: Option<String>,
    transmitted: Option<u64>,
    received: Option<u64>,
    packet_loss_pct: Option<f64>,
    rtt_min_ms: Option<f64>,
    rtt_avg_ms: Option<f64>,
    rtt_max_ms: Option<f64>,
    explicit_success: Option<bool>,
}

fn parse_number_before(text: &str, marker: &str) -> Option<f64> {
    let idx = text.find(marker)?;
    let prefix = text[..idx].trim_end();
    let token = prefix
        .rsplit(|c: char| !(c.is_ascii_digit() || c == '.'))
        .next()
        .filter(|s| !s.is_empty())?;
    token.parse::<f64>().ok()
}

fn parse_number_after(text: &str, marker: &str) -> Option<f64> {
    let idx = text.find(marker)?;
    let rest = text[idx + marker.len()..].trim_start();
    let token = rest
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .next()
        .filter(|s| !s.is_empty())?;
    token.parse::<f64>().ok()
}

fn parse_ping_text_into(text: &str, out: &mut ParsedPingSummary) {
    for line in text.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();

        // Header: "PING 192.0.2.1 (192.0.2.1): 56 data bytes" or "Pinging 192.0.2.1 with 32 bytes..."
        if out.host.is_none() {
            if let Some(rest) = trimmed
                .strip_prefix("PING ")
                .or_else(|| trimmed.strip_prefix("Pinging "))
            {
                if let Some(host) = rest.split_whitespace().next() {
                    let clean = host.trim_matches(|c: char| matches!(c, '(' | ')' | ':' | ','));
                    if !clean.is_empty() {
                        out.host = Some(clean.to_owned());
                    }
                }
            }
        }

        // POSIX / macOS / Linux: "4 packets transmitted, 4 packets received, 0.0% packet loss"
        if lower.contains("packets transmitted") {
            if out.transmitted.is_none() {
                out.transmitted =
                    parse_number_before(&lower, "packets transmitted").map(|v| v as u64);
            }
            if out.received.is_none() {
                out.received = parse_number_before(&lower, "packets received")
                    .or_else(|| parse_number_before(&lower, "received"))
                    .map(|v| v as u64);
            }
            if out.packet_loss_pct.is_none() {
                out.packet_loss_pct = parse_number_before(&lower, "% packet loss");
            }
        }

        // Windows: "Packets: Sent = 4, Received = 4, Lost = 0 (0% loss)"
        if lower.contains("sent =") && lower.contains("received =") {
            if out.transmitted.is_none() {
                out.transmitted = parse_number_after(&lower, "sent =").map(|v| v as u64);
            }
            if out.received.is_none() {
                out.received = parse_number_after(&lower, "received =").map(|v| v as u64);
            }
            if out.packet_loss_pct.is_none() {
                out.packet_loss_pct = parse_number_before(&lower, "% loss");
            }
        }

        // macOS/BSD: "round-trip min/avg/max/stddev = 1.234/2.345/3.456/0.500 ms"
        // Linux:     "rtt min/avg/max/mdev = 1.234/2.345/3.456/0.500 ms"
        if (lower.starts_with("round-trip ") || lower.starts_with("rtt "))
            && lower.contains("min/avg/max")
        {
            if let Some((_, rhs)) = trimmed.split_once('=') {
                let stats = rhs.split_whitespace().next().unwrap_or("");
                let mut parts = stats.split('/').filter_map(|p| p.parse::<f64>().ok());
                out.rtt_min_ms = out.rtt_min_ms.or_else(|| parts.next());
                out.rtt_avg_ms = out.rtt_avg_ms.or_else(|| parts.next());
                out.rtt_max_ms = out.rtt_max_ms.or_else(|| parts.next());
            }
        }

        // Windows: "Minimum = 1ms, Maximum = 3ms, Average = 2ms"
        if lower.contains("minimum =") && lower.contains("average =") {
            out.rtt_min_ms = out
                .rtt_min_ms
                .or_else(|| parse_number_after(&lower, "minimum ="));
            out.rtt_max_ms = out
                .rtt_max_ms
                .or_else(|| parse_number_after(&lower, "maximum ="));
            out.rtt_avg_ms = out
                .rtt_avg_ms
                .or_else(|| parse_number_after(&lower, "average ="));
        }
    }
}

fn parse_ping_summary(payload_json: &str) -> ParsedPingSummary {
    let mut summary = ParsedPingSummary::default();
    if let Ok(serde_json::Value::Object(obj)) =
        serde_json::from_str::<serde_json::Value>(payload_json)
    {
        summary.host = obj
            .get("host")
            .or_else(|| obj.get("target"))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        summary.explicit_success = obj.get("success").and_then(serde_json::Value::as_bool);
        summary.transmitted = obj.get("transmitted").and_then(serde_json::Value::as_u64);
        summary.received = obj.get("received").and_then(serde_json::Value::as_u64);
        summary.packet_loss_pct = obj
            .get("packet_loss_pct")
            .or_else(|| obj.get("loss_pct"))
            .and_then(serde_json::Value::as_f64);
        summary.rtt_min_ms = obj.get("rtt_min_ms").and_then(serde_json::Value::as_f64);
        summary.rtt_avg_ms = obj.get("rtt_avg_ms").and_then(serde_json::Value::as_f64);
        summary.rtt_max_ms = obj.get("rtt_max_ms").and_then(serde_json::Value::as_f64);
        if let Some(output) = obj.get("output").and_then(serde_json::Value::as_str) {
            parse_ping_text_into(output, &mut summary);
        }
    } else {
        parse_ping_text_into(payload_json, &mut summary);
    }
    summary
}

fn ingest_ping_observation(
    store: &SqliteStore,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
    observed_at: &str,
) -> CoreResult<Vec<IndexCard>> {
    let parsed = parse_ping_summary(payload_json);
    let subject = device_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(parsed.host.as_deref())
        .unwrap_or("unknown");

    let success = match (
        parsed.explicit_success,
        parsed.received,
        parsed.packet_loss_pct,
    ) {
        (Some(false), _, _) => false,
        (_, Some(0), _) => false,
        (_, _, Some(loss)) if loss >= 100.0 => false,
        (Some(true), _, _) => true,
        (_, Some(recv), _) if recv > 0 => true,
        _ => false,
    };

    let status = if success {
        SnapshotStatus::ObservedData
    } else {
        SnapshotStatus::Error
    };

    let hash = sha256_hex(payload_json);
    let (snap_id, _, _) = store
        .append_or_dedup_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: format!("snap-ping-{}", short_id()),
            device_id: Some(subject.to_owned()),
            source_kind: "ping".into(),
            status,
            content_hash: hash.clone(),
            payload_json: payload_json.into(),
            raw_command: raw_command.map(str::to_owned),
            observed_at: observed_at.into(),
            ttl_sec: PROBE_SNAPSHOT_TTL_SEC,
            valid: true,
        })
        .map_err(store_err)?;

    let mut anomaly_flags = Vec::new();
    if !success {
        anomaly_flags.push("ping_failed".into());
    } else if let Some(loss) = parsed.packet_loss_pct {
        if loss > 0.0 {
            anomaly_flags.push("partial_packet_loss".into());
        }
    }

    let mut parts = vec![if success {
        "OK".to_owned()
    } else {
        "FAIL".to_owned()
    }];
    if let (Some(recv), Some(tx)) = (parsed.received, parsed.transmitted) {
        parts.push(format!("{recv}/{tx}"));
    }
    if let Some(loss) = parsed.packet_loss_pct {
        if (loss - loss.round()).abs() < 0.05 {
            parts.push(format!("loss {:.0}%", loss));
        } else {
            parts.push(format!("loss {:.1}%", loss));
        }
    }
    if let Some(avg) = parsed.rtt_avg_ms {
        parts.push(format!("avg {:.2}ms", avg));
    }
    let metric = parts.join(" ");

    let fact_id = format!("F-{}", short_id());
    let title =
        format_live_fact_title(&fact_id, subject, "ping", &metric, &anomaly_flags, "0s ago");
    let body = serde_json::json!({
        "host": subject,
        "success": success,
        "transmitted": parsed.transmitted,
        "received": parsed.received,
        "packet_loss_pct": parsed.packet_loss_pct,
        "rtt_min_ms": parsed.rtt_min_ms,
        "rtt_avg_ms": parsed.rtt_avg_ms,
        "rtt_max_ms": parsed.rtt_max_ms,
    })
    .to_string();

    let outcome = store
        .upsert_fact(
            &NewFactInput {
                fact_id: fact_id.clone(),
                tier: FactTier::L1,
                provenance: FactProvenance::Deterministic,
                fact_type: "ping_reachability".into(),
                subject_id: subject.into(),
                dedup_key: "ping".into(),
                title: title.clone(),
                body_json: body.clone(),
                anomaly_flags: anomaly_flags.clone(),
                observed_at: observed_at.into(),
                fts_keywords: format!(
                    "{subject} ping reachability {} {}",
                    if success { "ok success" } else { "fail error" },
                    anomaly_flags.join(" ")
                ),
            },
            &[FactRefRow {
                parent_fact_id: fact_id,
                ref_kind: FactRefKind::Canonical,
                ref_id: snap_id,
                ref_hash: hash,
            }],
        )
        .map_err(store_err)?;
    Ok(vec![IndexCard {
        card_id: outcome_fact_id(outcome),
        kind: CardKind::LiveFact,
        subject_id: subject.into(),
        title,
        anomaly_flags,
        body: Some(body),
        age_label: "0s ago".into(),
    }])
}

fn ingest_tcp_connection_observation(
    store: &SqliteStore,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
    observed_at: &str,
) -> CoreResult<Vec<IndexCard>> {
    let mut host = device_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let mut port: Option<u64> = None;
    let mut protocol = "tcp".to_owned();
    let mut explicit_success: Option<bool> = None;
    let mut rtt_ms: Option<f64> = None;
    let mut text_source = payload_json.to_owned();

    if let Ok(serde_json::Value::Object(obj)) =
        serde_json::from_str::<serde_json::Value>(payload_json)
    {
        if let Some(h) = obj
            .get("host")
            .or_else(|| obj.get("target"))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            host = host.or_else(|| Some(h.to_owned()));
        }
        port = obj.get("port").and_then(serde_json::Value::as_u64);
        if let Some(p) = obj
            .get("protocol")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            protocol = p.to_ascii_lowercase();
        }
        explicit_success = obj.get("success").and_then(serde_json::Value::as_bool);
        rtt_ms = obj.get("rtt_ms").and_then(serde_json::Value::as_f64);
        if let Some(out) = obj.get("output").and_then(serde_json::Value::as_str) {
            text_source = out.to_owned();
        }
    }

    let lower = text_source.to_ascii_lowercase();
    if rtt_ms.is_none() {
        rtt_ms = parse_number_before(&lower, "ms");
    }
    if port.is_none() {
        port = parse_number_after(&text_source, "ポート ").map(|v| v as u64);
    }
    let success = explicit_success.unwrap_or_else(|| {
        text_source.contains("接続成功")
            || lower.contains("connected")
            || lower.contains("tcp test succeeded")
    });

    let subject = host.as_deref().unwrap_or("unknown");
    let status = if success {
        SnapshotStatus::ObservedData
    } else {
        SnapshotStatus::Error
    };
    let hash = sha256_hex(payload_json);
    let (snap_id, _, _) = store
        .append_or_dedup_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: format!("snap-tcp-{}", short_id()),
            device_id: Some(subject.to_owned()),
            source_kind: "tcp_probe".into(),
            status,
            content_hash: hash.clone(),
            payload_json: payload_json.into(),
            raw_command: raw_command.map(str::to_owned),
            observed_at: observed_at.into(),
            ttl_sec: PROBE_SNAPSHOT_TTL_SEC,
            valid: true,
        })
        .map_err(store_err)?;

    let mut anomaly_flags = Vec::new();
    if !success {
        anomaly_flags.push("tcp_probe_failed".into());
    }

    let port_label = port
        .map(|p| format!("{protocol}/{p}"))
        .unwrap_or_else(|| protocol.clone());
    let mut parts = vec![
        if success {
            "OK".to_owned()
        } else {
            "FAIL".to_owned()
        },
        port_label.clone(),
    ];
    if let Some(ms) = rtt_ms {
        parts.push(format!("{ms:.0}ms"));
    }
    let metric = parts.join(" ");
    let fact_id = format!("F-{}", short_id());
    let title = format_live_fact_title(
        &fact_id,
        subject,
        "tcp_probe",
        &metric,
        &anomaly_flags,
        "0s ago",
    );
    let dedup_key = port
        .map(|p| format!("{protocol}:{p}"))
        .unwrap_or_else(|| protocol.clone());
    let body = serde_json::json!({
        "host": subject,
        "protocol": protocol,
        "port": port,
        "success": success,
        "rtt_ms": rtt_ms,
    })
    .to_string();

    let outcome = store
        .upsert_fact(
            &NewFactInput {
                fact_id: fact_id.clone(),
                tier: FactTier::L1,
                provenance: FactProvenance::Deterministic,
                fact_type: "tcp_reachability".into(),
                subject_id: subject.into(),
                dedup_key,
                title: title.clone(),
                body_json: body.clone(),
                anomaly_flags: anomaly_flags.clone(),
                observed_at: observed_at.into(),
                fts_keywords: format!(
                    "{subject} tcp_probe {port_label} reachability {} {}",
                    if success { "ok success" } else { "fail error" },
                    anomaly_flags.join(" ")
                ),
            },
            &[FactRefRow {
                parent_fact_id: fact_id,
                ref_kind: FactRefKind::Canonical,
                ref_id: snap_id,
                ref_hash: hash,
            }],
        )
        .map_err(store_err)?;
    Ok(vec![IndexCard {
        card_id: outcome_fact_id(outcome),
        kind: CardKind::LiveFact,
        subject_id: subject.into(),
        title,
        anomaly_flags,
        body: Some(body),
        age_label: "0s ago".into(),
    }])
}

fn ingest_rag_observation(
    store: &SqliteStore,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
    observed_at: &str,
) -> CoreResult<Vec<IndexCard>> {
    let mut query = raw_command.unwrap_or("").trim().to_owned();
    let mut brand = device_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let mut citations = Vec::<String>::new();
    let mut excerpt = String::new();

    if let Ok(serde_json::Value::Object(obj)) =
        serde_json::from_str::<serde_json::Value>(payload_json)
    {
        if let Some(q) = obj
            .get("query")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            query = q.to_owned();
        }
        if let Some(b) = obj
            .get("brand")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            brand = Some(b.to_owned());
        }
        if let Some(arr) = obj.get("citations").and_then(serde_json::Value::as_array) {
            for item in arr {
                let path = item
                    .as_str()
                    .or_else(|| item.get("source_path").and_then(serde_json::Value::as_str))
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(p) = path {
                    if !citations.iter().any(|c| c == p) {
                        citations.push(p.to_owned());
                    }
                }
            }
        }
        if let Some(out) = obj.get("output").and_then(serde_json::Value::as_str) {
            let trimmed = out.trim();
            let mut short: String = trimmed.chars().take(1500).collect();
            if trimmed.chars().count() > 1500 {
                short.push('…');
            }
            excerpt = short;
        }
    } else {
        let trimmed = payload_json.trim();
        let mut short: String = trimmed.chars().take(1500).collect();
        if trimmed.chars().count() > 1500 {
            short.push('…');
        }
        excerpt = short;
    }

    let subject = brand.as_deref().unwrap_or("nw-docs");
    let status = if !citations.is_empty() || !excerpt.is_empty() {
        SnapshotStatus::ObservedData
    } else {
        SnapshotStatus::ObservedEmpty
    };
    let hash = sha256_hex(payload_json);
    let (snap_id, _, _) = store
        .append_or_dedup_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: format!("snap-rag-{}", short_id()),
            device_id: Some(subject.to_owned()),
            source_kind: "rag_document".into(),
            status,
            content_hash: hash.clone(),
            payload_json: payload_json.into(),
            raw_command: (!query.is_empty()).then_some(query.clone()),
            observed_at: observed_at.into(),
            ttl_sec: KNOWLEDGE_SNAPSHOT_TTL_SEC,
            valid: true,
        })
        .map_err(store_err)?;

    let first_doc = citations
        .first()
        .and_then(|p| p.rsplit('/').next())
        .filter(|s| !s.is_empty());
    let metric = match (first_doc, citations.len()) {
        (Some(doc), n) if n > 1 => format!("{doc} 他{}件", n - 1),
        (Some(doc), _) => doc.to_owned(),
        (None, _) if !query.is_empty() => query.chars().take(32).collect(),
        _ => "参照資料".to_owned(),
    };
    let fact_id = format!("F-{}", short_id());
    let title = format_live_fact_title(&fact_id, subject, "rag", &metric, &[], "0s ago");
    let dedup_seed = if !citations.is_empty() {
        citations.join("|")
    } else {
        query.clone()
    };
    let dedup_key = format!("rag:{}", &sha256_hex(&dedup_seed)[..12]);
    let body = serde_json::json!({
        "query": query,
        "brand": subject,
        "citations": citations,
        "excerpt": excerpt,
    })
    .to_string();

    let outcome = store
        .upsert_fact(
            &NewFactInput {
                fact_id: fact_id.clone(),
                tier: FactTier::L1,
                provenance: FactProvenance::Deterministic,
                fact_type: "rag_reference".into(),
                subject_id: subject.into(),
                dedup_key,
                title: title.clone(),
                body_json: body.clone(),
                anomaly_flags: Vec::new(),
                observed_at: observed_at.into(),
                fts_keywords: format!("{subject} rag knowledge {query} {}", citations.join(" ")),
            },
            &[FactRefRow {
                parent_fact_id: fact_id,
                ref_kind: FactRefKind::Canonical,
                ref_id: snap_id,
                ref_hash: hash,
            }],
        )
        .map_err(store_err)?;
    Ok(vec![IndexCard {
        card_id: outcome_fact_id(outcome),
        kind: CardKind::LiveFact,
        subject_id: subject.into(),
        title,
        anomaly_flags: Vec::new(),
        body: Some(body),
        age_label: "0s ago".into(),
    }])
}

fn ingest_config_observation(
    store: &SqliteStore,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
    observed_at: &str,
) -> CoreResult<Vec<IndexCard>> {
    let subject = device_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown");
    let line_count = payload_json.lines().count();
    let status = if payload_json.trim().is_empty() {
        SnapshotStatus::ObservedEmpty
    } else {
        SnapshotStatus::ObservedData
    };
    let hash = sha256_hex(payload_json);
    let (snap_id, _, _) = store
        .append_or_dedup_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: format!("snap-cfg-{}", short_id()),
            device_id: Some(subject.to_owned()),
            source_kind: "config".into(),
            status,
            content_hash: hash.clone(),
            payload_json: payload_json.into(),
            raw_command: raw_command.map(str::to_owned),
            observed_at: observed_at.into(),
            ttl_sec: DEFAULT_SNAPSHOT_TTL_SEC,
            valid: true,
        })
        .map_err(store_err)?;

    let metric = if line_count == 0 {
        "0行".to_owned()
    } else {
        format!("{line_count}行")
    };
    let fact_id = format!("F-{}", short_id());
    let title = format_live_fact_title(&fact_id, subject, "config", &metric, &[], "0s ago");
    let preview: String = payload_json.chars().take(4000).collect();
    let structured_summaries = mikomai_core::response::extract_config_fact_summaries(payload_json);
    let body = serde_json::json!({
        "resource": "config",
        "line_count": line_count,
        "truncated": payload_json.chars().count() > 4000,
        "preview": preview,
        "summaries": structured_summaries,
    })
    .to_string();

    let outcome = store
        .upsert_fact(
            &NewFactInput {
                fact_id: fact_id.clone(),
                tier: FactTier::L1,
                provenance: FactProvenance::Deterministic,
                fact_type: "config_state".into(),
                subject_id: subject.into(),
                dedup_key: "config".into(),
                title: title.clone(),
                body_json: body.clone(),
                anomaly_flags: Vec::new(),
                observed_at: observed_at.into(),
                fts_keywords: format!("{subject} config running-config fetch_config"),
            },
            &[FactRefRow {
                parent_fact_id: fact_id,
                ref_kind: FactRefKind::Canonical,
                ref_id: snap_id,
                ref_hash: hash,
            }],
        )
        .map_err(store_err)?;
    Ok(vec![IndexCard {
        card_id: outcome_fact_id(outcome),
        kind: CardKind::LiveFact,
        subject_id: subject.into(),
        title,
        anomaly_flags: Vec::new(),
        body: Some(body),
        age_label: "0s ago".into(),
    }])
}

fn ingest_generic_state_observation(
    store: &SqliteStore,
    resource: &str,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
    observed_at: &str,
) -> CoreResult<Vec<IndexCard>> {
    let subject = device_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown");

    let mut count = 0usize;
    let mut up_count = 0usize;
    let mut has_status_field = false;
    let mut parsed_value = None;

    if let Ok(val) = serde_json::from_str::<serde_json::Value>(payload_json) {
        if let Some(obj) = val.as_object() {
            if let Some(arr) = obj.get(resource).and_then(serde_json::Value::as_array) {
                count = arr.len();
                for item in arr {
                    if let Some(st) = item
                        .get("status")
                        .or_else(|| item.get("oper_status"))
                        .or_else(|| item.get("state"))
                        .and_then(serde_json::Value::as_str)
                    {
                        has_status_field = true;
                        if st.eq_ignore_ascii_case("up")
                            || st.eq_ignore_ascii_case("connected")
                            || st.eq_ignore_ascii_case("established")
                        {
                            up_count += 1;
                        }
                    }
                }
            } else {
                for (k, v) in obj {
                    if k == "metadata" {
                        continue;
                    }
                    if let Some(arr) = v.as_array() {
                        count += arr.len();
                        for item in arr {
                            if let Some(st) = item
                                .get("status")
                                .or_else(|| item.get("oper_status"))
                                .or_else(|| item.get("state"))
                                .and_then(serde_json::Value::as_str)
                            {
                                has_status_field = true;
                                if st.eq_ignore_ascii_case("up")
                                    || st.eq_ignore_ascii_case("connected")
                                    || st.eq_ignore_ascii_case("established")
                                {
                                    up_count += 1;
                                }
                            }
                        }
                    } else if !v.is_null() {
                        count += 1;
                    }
                }
            }
        } else if let Some(arr) = val.as_array() {
            count = arr.len();
        }
        parsed_value = Some(val);
    }

    let status = if count == 0 {
        SnapshotStatus::ObservedEmpty
    } else {
        SnapshotStatus::ObservedData
    };
    let hash = sha256_hex(payload_json);
    let (snap_id, _, _) = store
        .append_or_dedup_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: format!("snap-st-{}", short_id()),
            device_id: Some(subject.to_owned()),
            source_kind: resource.into(),
            status,
            content_hash: hash.clone(),
            payload_json: payload_json.into(),
            raw_command: raw_command.map(str::to_owned),
            observed_at: observed_at.into(),
            ttl_sec: DEFAULT_SNAPSHOT_TTL_SEC,
            valid: true,
        })
        .map_err(store_err)?;

    let metric = if has_status_field && count > 0 {
        format!("{up_count}/{count} up")
    } else if count == 0 {
        "0件".to_owned()
    } else {
        format!("{count}件")
    };
    let fact_id = format!("F-{}", short_id());
    let title = format_live_fact_title(&fact_id, subject, resource, &metric, &[], "0s ago");
    let body = if payload_json.chars().count() <= 4000 {
        if parsed_value.is_some() {
            payload_json.to_owned()
        } else {
            serde_json::json!({
                "resource": resource,
                "count": count,
                "raw": payload_json,
            })
            .to_string()
        }
    } else {
        let truncated: String = payload_json.chars().take(4000).collect();
        serde_json::json!({
            "resource": resource,
            "count": count,
            "truncated": true,
            "preview": truncated,
        })
        .to_string()
    };

    let outcome = store
        .upsert_fact(
            &NewFactInput {
                fact_id: fact_id.clone(),
                tier: FactTier::L1,
                provenance: FactProvenance::Deterministic,
                fact_type: format!("{resource}_state"),
                subject_id: subject.into(),
                dedup_key: resource.into(),
                title: title.clone(),
                body_json: body.clone(),
                anomaly_flags: Vec::new(),
                observed_at: observed_at.into(),
                fts_keywords: format!("{subject} {resource} state get_state"),
            },
            &[FactRefRow {
                parent_fact_id: fact_id,
                ref_kind: FactRefKind::Canonical,
                ref_id: snap_id.clone(),
                ref_hash: hash.clone(),
            }],
        )
        .map_err(store_err)?;
    let mut cards = vec![IndexCard {
        card_id: outcome_fact_id(outcome),
        kind: CardKind::LiveFact,
        subject_id: subject.into(),
        title,
        anomaly_flags: Vec::new(),
        body: Some(body),
        age_label: "0s ago".into(),
    }];

    // Config-derived local extracts (e.g. `dhcp_relay` from `section interface`)
    // store the extracted view as the L0 canonical snapshot and also project a
    // Config L1 fact referencing that L0 snapshot.
    if resource == "dhcp_relay" {
        let cfg_fact_id = format!("F-{}", short_id());
        let cfg_title = format_live_fact_title(
            &cfg_fact_id,
            subject,
            "config",
            &format!("from {resource} ({metric})"),
            &[],
            "0s ago",
        );
        let cfg_body = serde_json::json!({
            "resource": "config",
            "derived_from": resource,
            "filter": "section interface",
            "snapshot_id": snap_id,
            "count": count,
        })
        .to_string();
        let cfg_outcome = store
            .upsert_fact(
                &NewFactInput {
                    fact_id: cfg_fact_id.clone(),
                    tier: FactTier::L1,
                    provenance: FactProvenance::Deterministic,
                    fact_type: "config_state".into(),
                    subject_id: subject.into(),
                    dedup_key: format!("config:{resource}"),
                    title: cfg_title.clone(),
                    body_json: cfg_body.clone(),
                    anomaly_flags: Vec::new(),
                    observed_at: observed_at.into(),
                    fts_keywords: format!("{subject} config {resource} section interface"),
                },
                &[FactRefRow {
                    parent_fact_id: cfg_fact_id,
                    ref_kind: FactRefKind::Canonical,
                    ref_id: snap_id,
                    ref_hash: hash,
                }],
            )
            .map_err(store_err)?;
        cards.push(IndexCard {
            card_id: outcome_fact_id(cfg_outcome),
            kind: CardKind::LiveFact,
            subject_id: subject.into(),
            title: cfg_title,
            anomaly_flags: Vec::new(),
            body: Some(cfg_body),
            age_label: "0s ago".into(),
        });
    }

    Ok(cards)
}

fn outcome_fact_id(outcome: FactUpsertOutcome) -> String {
    match outcome {
        FactUpsertOutcome::Inserted { fact_id }
        | FactUpsertOutcome::Deduplicated { fact_id, .. }
        | FactUpsertOutcome::Replaced { fact_id, .. } => fact_id,
    }
}

fn compute_elapsed_secs(ts_rfc3339: &str, now_rfc3339: &str) -> i64 {
    let parsed_ts = DateTime::parse_from_rfc3339(ts_rfc3339).map(|d| d.with_timezone(&Utc));
    let parsed_now = DateTime::parse_from_rfc3339(now_rfc3339).map(|d| d.with_timezone(&Utc));
    match (parsed_ts, parsed_now) {
        (Ok(ts), Ok(now)) => (now - ts).num_seconds().max(0),
        _ => 0,
    }
}

fn sha256_hex(raw: &str) -> String {
    let digest = Sha256::digest(raw.as_bytes());
    let mut out = String::with_capacity(64);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

fn short_id() -> String {
    let full = uuid::Uuid::new_v4().simple().to_string();
    full[..8].to_owned()
}

fn store_err(error: StoreError) -> CoreError {
    match error.kind {
        StoreErrorKind::InvalidInput => CoreError::invalid_input(error.message),
        StoreErrorKind::NotFound => CoreError::not_found(error.message),
        _ => CoreError::internal(error.message),
    }
}

fn to_store_run_status(s: RunStatusKind) -> RunStatus {
    match s {
        RunStatusKind::Running => RunStatus::Running,
        RunStatusKind::WaitingChoice => RunStatus::WaitingChoice,
        RunStatusKind::WaitingApproval => RunStatus::WaitingApproval,
        RunStatusKind::Completed => RunStatus::Completed,
        RunStatusKind::Failed => RunStatus::Failed,
        RunStatusKind::Cancelled => RunStatus::Cancelled,
    }
}

fn from_store_run_status(s: RunStatus) -> RunStatusKind {
    match s {
        RunStatus::Running => RunStatusKind::Running,
        RunStatus::WaitingChoice => RunStatusKind::WaitingChoice,
        RunStatus::WaitingApproval => RunStatusKind::WaitingApproval,
        RunStatus::Completed => RunStatusKind::Completed,
        RunStatus::Failed => RunStatusKind::Failed,
        RunStatus::Cancelled => RunStatusKind::Cancelled,
    }
}

fn to_store_run(r: &RunRecord) -> RunRow {
    RunRow {
        run_id: r.run_id.clone(),
        session_id: r.session_id.clone(),
        user_prompt: r.user_prompt.clone(),
        status: to_store_run_status(r.status),
        step_count: r.step_count,
        created_at: r.created_at.clone(),
        updated_at: r.updated_at.clone(),
    }
}

fn from_store_run(r: RunRow) -> RunRecord {
    RunRecord {
        run_id: r.run_id,
        session_id: r.session_id,
        user_prompt: r.user_prompt,
        status: from_store_run_status(r.status),
        step_count: r.step_count,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

fn to_store_snapshot_status(s: SnapshotStatusKind) -> SnapshotStatus {
    match s {
        SnapshotStatusKind::ObservedData => SnapshotStatus::ObservedData,
        SnapshotStatusKind::ObservedEmpty => SnapshotStatus::ObservedEmpty,
        SnapshotStatusKind::Error => SnapshotStatus::Error,
    }
}

fn from_store_snapshot_status(s: SnapshotStatus) -> SnapshotStatusKind {
    match s {
        SnapshotStatus::ObservedData => SnapshotStatusKind::ObservedData,
        SnapshotStatus::ObservedEmpty => SnapshotStatusKind::ObservedEmpty,
        SnapshotStatus::Error => SnapshotStatusKind::Error,
    }
}

fn to_store_snapshot(s: &CanonicalSnapshotRecord) -> CanonicalSnapshotRow {
    CanonicalSnapshotRow {
        snapshot_id: s.snapshot_id.clone(),
        device_id: s.device_id.clone(),
        source_kind: s.source_kind.clone(),
        status: to_store_snapshot_status(s.status),
        content_hash: s.content_hash.clone(),
        payload_json: s.payload_json.clone(),
        raw_command: s.raw_command.clone(),
        observed_at: s.observed_at.clone(),
        ttl_sec: s.ttl_sec,
        valid: s.valid,
    }
}

fn from_store_snapshot(s: CanonicalSnapshotRow) -> CanonicalSnapshotRecord {
    CanonicalSnapshotRecord {
        snapshot_id: s.snapshot_id,
        device_id: s.device_id,
        source_kind: s.source_kind,
        status: from_store_snapshot_status(s.status),
        content_hash: s.content_hash,
        payload_json: s.payload_json,
        raw_command: s.raw_command,
        observed_at: s.observed_at,
        ttl_sec: s.ttl_sec,
        valid: s.valid,
    }
}

fn to_store_fact_tier(t: FactTierKind) -> FactTier {
    match t {
        FactTierKind::L1 => FactTier::L1,
        FactTierKind::L2 => FactTier::L2,
    }
}

fn from_store_fact_tier(t: FactTier) -> FactTierKind {
    match t {
        FactTier::L1 => FactTierKind::L1,
        FactTier::L2 => FactTierKind::L2,
    }
}

fn to_store_provenance(p: FactProvenanceKind) -> FactProvenance {
    match p {
        FactProvenanceKind::Deterministic => FactProvenance::Deterministic,
        FactProvenanceKind::UserInput => FactProvenance::UserInput,
    }
}

fn from_store_provenance(p: FactProvenance) -> FactProvenanceKind {
    match p {
        FactProvenance::Deterministic => FactProvenanceKind::Deterministic,
        FactProvenance::UserInput => FactProvenanceKind::UserInput,
    }
}

fn to_store_new_fact(f: &NewFactRecord) -> NewFactInput {
    NewFactInput {
        fact_id: f.fact_id.clone(),
        tier: to_store_fact_tier(f.tier),
        provenance: to_store_provenance(f.provenance),
        fact_type: f.fact_type.clone(),
        subject_id: f.subject_id.clone(),
        dedup_key: f.dedup_key.clone(),
        title: f.title.clone(),
        body_json: f.body_json.clone(),
        anomaly_flags: f.anomaly_flags.clone(),
        observed_at: f.observed_at.clone(),
        fts_keywords: f.fts_keywords.clone(),
    }
}

fn from_store_fact(f: FactRow) -> FactRecord {
    FactRecord {
        fact_id: f.fact_id,
        tier: from_store_fact_tier(f.tier),
        provenance: from_store_provenance(f.provenance),
        fact_type: f.fact_type,
        subject_id: f.subject_id,
        dedup_key: f.dedup_key,
        title: f.title,
        body_json: f.body_json,
        anomaly_flags: f.anomaly_flags,
        seen_count: f.seen_count,
        first_seen_at: f.first_seen_at,
        last_seen_at: f.last_seen_at,
        valid: f.valid,
        stale: f.stale,
    }
}

fn to_store_fact_ref(r: &FactRefRecord) -> FactRefRow {
    FactRefRow {
        parent_fact_id: r.parent_fact_id.clone(),
        ref_kind: match r.ref_kind {
            FactRefKindSpec::Canonical => FactRefKind::Canonical,
            FactRefKindSpec::Fact => FactRefKind::Fact,
        },
        ref_id: r.ref_id.clone(),
        ref_hash: r.ref_hash.clone(),
    }
}

fn from_store_fact_ref(r: FactRefRow) -> FactRefRecord {
    FactRefRecord {
        parent_fact_id: r.parent_fact_id,
        ref_kind: match r.ref_kind {
            FactRefKind::Canonical => FactRefKindSpec::Canonical,
            FactRefKind::Fact => FactRefKindSpec::Fact,
        },
        ref_id: r.ref_id,
        ref_hash: r.ref_hash,
    }
}

fn to_store_lane(l: IntentLaneSpec) -> IntentLane {
    match l {
        IntentLaneSpec::LocalDb => IntentLane::LocalDb,
        IntentLaneSpec::StatelessIo => IntentLane::StatelessIo,
        IntentLaneSpec::SessionIo => IntentLane::SessionIo,
        IntentLaneSpec::WriteGate => IntentLane::WriteGate,
    }
}

fn from_store_lane(l: IntentLane) -> IntentLaneSpec {
    match l {
        IntentLane::LocalDb => IntentLaneSpec::LocalDb,
        IntentLane::StatelessIo => IntentLaneSpec::StatelessIo,
        IntentLane::SessionIo => IntentLaneSpec::SessionIo,
        IntentLane::WriteGate => IntentLaneSpec::WriteGate,
    }
}

fn to_store_intent_status(s: IntentStatusKind) -> IntentStatus {
    match s {
        IntentStatusKind::Queued => IntentStatus::Queued,
        IntentStatusKind::Running => IntentStatus::Running,
        IntentStatusKind::Succeeded => IntentStatus::Succeeded,
        IntentStatusKind::Failed => IntentStatus::Failed,
        IntentStatusKind::BlockedApproval => IntentStatus::BlockedApproval,
        IntentStatusKind::Cancelled => IntentStatus::Cancelled,
    }
}

fn from_store_intent_status(s: IntentStatus) -> IntentStatusKind {
    match s {
        IntentStatus::Queued => IntentStatusKind::Queued,
        IntentStatus::Running => IntentStatusKind::Running,
        IntentStatus::Succeeded => IntentStatusKind::Succeeded,
        IntentStatus::Failed => IntentStatusKind::Failed,
        IntentStatus::BlockedApproval => IntentStatusKind::BlockedApproval,
        IntentStatus::Cancelled => IntentStatusKind::Cancelled,
    }
}

fn to_store_intent(i: &IntentRecord) -> IntentRow {
    IntentRow {
        intent_id: i.intent_id.clone(),
        run_id: i.run_id.clone(),
        lane: to_store_lane(i.lane),
        tool_kind: i.tool_kind.clone(),
        device_id: i.device_id.clone(),
        params_json: i.params_json.clone(),
        status: to_store_intent_status(i.status),
        result_fact_ids: i.result_fact_ids.clone(),
        error_summary: i.error_summary.clone(),
        created_at: i.created_at.clone(),
        finished_at: i.finished_at.clone(),
    }
}

fn from_store_intent(i: IntentRow) -> IntentRecord {
    IntentRecord {
        intent_id: i.intent_id,
        run_id: i.run_id,
        lane: from_store_lane(i.lane),
        tool_kind: i.tool_kind,
        device_id: i.device_id,
        params_json: i.params_json,
        status: from_store_intent_status(i.status),
        result_fact_ids: i.result_fact_ids,
        error_summary: i.error_summary,
        created_at: i.created_at,
        finished_at: i.finished_at,
    }
}

fn to_store_episodic_card(c: &EpisodicCardRecord) -> EpisodicCardRow {
    EpisodicCardRow {
        card_id: c.card_id.clone(),
        run_id: c.run_id.clone(),
        subject_entities: c.subject_entities.clone(),
        title: c.title.clone(),
        summary: c.summary.clone(),
        created_at: c.created_at.clone(),
    }
}

fn from_store_episodic_card(c: EpisodicCardRow) -> EpisodicCardRecord {
    EpisodicCardRecord {
        card_id: c.card_id,
        run_id: c.run_id,
        subject_entities: c.subject_entities,
        title: c.title,
        summary: c.summary,
        created_at: c.created_at,
    }
}

fn from_store_fts_hit(h: CardFtsHit) -> CardSearchHit {
    CardSearchHit {
        card_id: h.card_id,
        card_kind: h.card_kind,
        subject_id: h.subject_id,
        title: h.title,
        rank: h.rank,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routing_observation_detects_ipv6_default_missing_and_observed_empty() {
        let store = SqliteStore::in_memory().unwrap();
        let port = SqliteFactIntentPort::new(store.clone());

        let payload = r#"{"family":"both","ipv4_routes":[{"prefix":"0.0.0.0/0"}],"ipv6_routes":[{"prefix":"2001:db8::/32"}]}"#;
        let cards = port
            .record_tool_observation(
                "fetch_routing",
                Some("R1"),
                Some("show ip route"),
                payload,
                "2026-12-30T10:00:00Z",
            )
            .unwrap();
        assert_eq!(cards.len(), 1);
        assert!(cards[0]
            .anomaly_flags
            .iter()
            .any(|f| f == "ipv6_default_missing"));
        assert!(cards[0].title.contains("!ipv6_default_missing"));
        assert!(matches!(
            port.check_observation_coverage(Some("R1"), "routing_v4")
                .unwrap(),
            ObservationState::ObservedData { .. }
        ));
        assert!(matches!(
            port.check_observation_coverage(Some("R1"), "routing_v6")
                .unwrap(),
            ObservationState::ObservedData { .. }
        ));

        // Empty IPv6 observation records observed_empty and stales the prior L1 fact
        let empty_v6 = r#"{"family":"ipv6","ipv6_routes":[]}"#;
        let cards2 = port
            .record_tool_observation(
                "fetch_routing",
                Some("R1"),
                Some("show ipv6 route"),
                empty_v6,
                "2026-12-30T10:01:00Z",
            )
            .unwrap();
        assert_eq!(cards2.len(), 1);
        assert!(matches!(
            port.check_observation_coverage(Some("R1"), "routing_v6")
                .unwrap(),
            ObservationState::ObservedEmpty { .. }
        ));
        let prev = port.get_fact(&cards[0].card_id).unwrap().unwrap();
        assert!(prev.stale);
    }

    #[test]
    fn mac_table_and_graph_neighbors_project_cards_with_anomalies() {
        let store = SqliteStore::in_memory().unwrap();
        let port = SqliteFactIntentPort::new(store);

        let mac_cards = port
            .record_tool_observation(
                "mac_table",
                Some("SW-A"),
                Some("show mac address-table"),
                r#"{"entries":[{"mac":"00:00:5e:00:53:20"}],"truncated":true}"#,
                "2026-12-30T10:00:00Z",
            )
            .unwrap();
        assert_eq!(mac_cards.len(), 1);
        assert!(mac_cards[0]
            .anomaly_flags
            .iter()
            .any(|f| f == "mac_table_truncated"));

        let gr_cards = port
            .record_tool_observation(
                "graph_neighbors",
                Some("R1"),
                None,
                r#"{"neighbors":[{}],"unresolved_peers":[{"peer":"UNKNOWN-SW"}]}"#,
                "2026-12-30T10:00:00Z",
            )
            .unwrap();
        assert_eq!(gr_cards.len(), 1);
        assert!(gr_cards[0]
            .anomaly_flags
            .iter()
            .any(|f| f == "unresolved_peer"));
        assert!(gr_cards[0].title.contains("!unresolved_peer"));
    }

    #[test]
    fn arp_and_ndp_observations_ingest_into_fact_graph_with_normalized_mac_counts() {
        let store = SqliteStore::in_memory().unwrap();
        let port = SqliteFactIntentPort::new(store);

        let arp_cards = port
            .record_tool_observation(
                "arp",
                Some("NakaokuGW"),
                Some("show arp"),
                r#"{"arp_table":[
                    {"ip_address":"192.0.2.10","mac_address":"00-00-5E-00-53-01","interface":"LAN1"},
                    {"ip_address":"192.0.2.11","mac_address":"0000.5e00.5301","interface":"LAN1"},
                    {"ip_address":"198.51.100.1","mac_address":"00:00:5e:00:53:02","interface":"LAN2"}
                ]}"#,
                "2026-12-30T10:00:00Z",
            )
            .unwrap();
        assert_eq!(arp_cards.len(), 1);
        assert!(
            arp_cards[0].title.contains("3件 (unique MAC: 2)"),
            "{:?}",
            arp_cards[0]
        );
        assert!(matches!(
            port.check_observation_coverage(Some("NakaokuGW"), "arp")
                .unwrap(),
            ObservationState::ObservedData { .. }
        ));

        let ndp_cards = port
            .record_tool_observation(
                "ndp",
                Some("NakaokuGW"),
                Some("show ipv6 neighbor"),
                r#"{"ndp":[]}"#,
                "2026-12-30T10:01:00Z",
            )
            .unwrap();
        assert_eq!(ndp_cards.len(), 1);
        assert!(matches!(
            port.check_observation_coverage(Some("NakaokuGW"), "ndp")
                .unwrap(),
            ObservationState::ObservedEmpty { .. }
        ));

        // Non-empty NDP sharing a MAC with ARP must derive an L2 `arp_ndp_dual_stack` fact.
        let dual_cards = port
            .record_tool_observation(
                "ndp",
                Some("NakaokuGW"),
                Some("show ipv6 neighbor"),
                r#"{"ndp":[{"ip_address":"2001:db8::10","link_layer_address":"00:00:5e:00:53:10","interface":"lan1"}]}"#,
                "2026-12-30T10:02:00Z",
            )
            .unwrap();
        assert!(dual_cards
            .iter()
            .any(|c| c.title.contains("arp_ndp_dual_stack")));
    }

    #[test]
    fn ping_observations_ingest_into_fact_graph_across_formats() {
        let store = SqliteStore::in_memory().unwrap();
        let port = SqliteFactIntentPort::new(store);

        // macOS/BSD format wrapped in JSON payload
        let mac_payload = serde_json::json!({
            "host": "192.0.2.1",
            "success": true,
            "output": "PING 192.0.2.1 (192.0.2.1): 56 data bytes\n\
                       64 bytes from 192.0.2.1: icmp_seq=0 ttl=64 time=1.234 ms\n\
                       --- 192.0.2.1 ping statistics ---\n\
                       4 packets transmitted, 4 packets received, 0.0% packet loss\n\
                       round-trip min/avg/max/stddev = 1.234/2.345/3.456/0.500 ms\n"
        })
        .to_string();
        let cards = port
            .record_tool_observation(
                "self_network_ping",
                Some("192.0.2.1"),
                Some("ping"),
                &mac_payload,
                "2026-12-31T02:00:00Z",
            )
            .unwrap();
        assert_eq!(cards.len(), 1);
        assert!(cards[0].anomaly_flags.is_empty(), "{:?}", cards[0]);
        assert!(
            cards[0].title.contains("OK 4/4 loss 0% avg 2.35ms"),
            "{:?}",
            cards[0].title
        );
        assert!(matches!(
            port.check_observation_coverage(Some("192.0.2.1"), "ping")
                .unwrap(),
            ObservationState::ObservedData { .. }
        ));

        // Linux format with partial packet loss (raw text)
        let linux_output = "\
PING 198.51.100.1 (198.51.100.1) 56(84) bytes of data.
--- 198.51.100.1 ping statistics ---
4 packets transmitted, 3 received, 25% packet loss, time 3003ms
rtt min/avg/max/mdev = 10.000/12.500/15.000/2.000 ms
";
        let linux_cards = port
            .record_tool_observation(
                "ping",
                None,
                Some("ping"),
                linux_output,
                "2026-12-31T02:01:00Z",
            )
            .unwrap();
        assert_eq!(linux_cards.len(), 1);
        assert_eq!(linux_cards[0].subject_id, "198.51.100.1");
        assert!(linux_cards[0]
            .anomaly_flags
            .iter()
            .any(|f| f == "partial_packet_loss"));
        assert!(
            linux_cards[0].title.contains("OK 3/4 loss 25% avg 12.50ms"),
            "{:?}",
            linux_cards[0].title
        );

        // Windows format with 100% loss
        let win_output = "\
Pinging 203.0.113.1 with 32 bytes of data:
Ping statistics for 203.0.113.1:
    Packets: Sent = 4, Received = 0, Lost = 4 (100% loss),
";
        let win_cards = port
            .record_tool_observation(
                "self_network_ping",
                Some("203.0.113.1"),
                Some("ping"),
                win_output,
                "2026-12-31T02:02:00Z",
            )
            .unwrap();
        assert_eq!(win_cards.len(), 1);
        assert!(win_cards[0]
            .anomaly_flags
            .iter()
            .any(|f| f == "ping_failed"));
        assert!(
            win_cards[0].title.contains("FAIL 0/4 loss 100%"),
            "{:?}",
            win_cards[0].title
        );

        // Verify facts appear in the Fact graph snapshot
        let graph = port.load_fact_intent_graph(false, 20).unwrap();
        assert_eq!(
            graph
                .facts
                .iter()
                .filter(|f| f.fact_type == "ping_reachability")
                .count(),
            3
        );
        assert_eq!(
            graph
                .snapshots
                .iter()
                .filter(|s| s.source_kind == "ping")
                .count(),
            3
        );
    }

    #[test]
    fn tcp_connection_observations_ingest_into_fact_graph() {
        let store = SqliteStore::in_memory().unwrap();
        let port = SqliteFactIntentPort::new(store);

        let ok_payload = serde_json::json!({
            "host": "192.0.2.1",
            "port": 22,
            "protocol": "tcp",
            "success": true,
            "output": "接続成功: 192.0.2.1:22 (ポート 22, 7 ms)"
        })
        .to_string();
        let ok_cards = port
            .record_tool_observation(
                "self_network_test_connection",
                Some("192.0.2.1"),
                Some("tcp_probe"),
                &ok_payload,
                "2026-12-31T02:46:48Z",
            )
            .unwrap();
        assert_eq!(ok_cards.len(), 1);
        assert!(ok_cards[0].anomaly_flags.is_empty(), "{:?}", ok_cards[0]);
        assert!(
            ok_cards[0].title.contains("OK tcp/22 7ms"),
            "{:?}",
            ok_cards[0].title
        );

        let fail_payload = serde_json::json!({
            "host": "198.51.100.1",
            "port": 443,
            "protocol": "tcp",
            "success": false,
            "output": "接続失敗: 198.51.100.1:443"
        })
        .to_string();
        let fail_cards = port
            .record_tool_observation(
                "self_network_test_net_connection",
                Some("198.51.100.1"),
                Some("tcp_probe"),
                &fail_payload,
                "2026-12-31T02:47:00Z",
            )
            .unwrap();
        assert_eq!(fail_cards.len(), 1);
        assert!(fail_cards[0]
            .anomaly_flags
            .iter()
            .any(|f| f == "tcp_probe_failed"));
        assert!(
            fail_cards[0].title.contains("FAIL tcp/443"),
            "{:?}",
            fail_cards[0].title
        );

        let graph = port.load_fact_intent_graph(false, 20).unwrap();
        assert_eq!(
            graph
                .facts
                .iter()
                .filter(|f| f.fact_type == "tcp_reachability")
                .count(),
            2
        );
        assert_eq!(
            graph
                .snapshots
                .iter()
                .filter(|s| s.source_kind == "tcp_probe")
                .count(),
            2
        );
    }

    #[test]
    fn get_fact_detail_differentiates_ttl_and_expiration() {
        let store = SqliteStore::in_memory().unwrap();
        let port = SqliteFactIntentPort::new(store);

        let ping_payload = serde_json::json!({
            "host": "192.0.2.1",
            "success": true,
            "output": "PING 192.0.2.1 (192.0.2.1): 56 data bytes\n\
                       4 packets transmitted, 4 packets received, 0.0% packet loss\n\
                       round-trip min/avg/max/stddev = 1.0/2.0/3.0/0.5 ms\n"
        })
        .to_string();
        let ping_cards = port
            .record_tool_observation(
                "self_network_ping",
                Some("192.0.2.1"),
                Some("ping"),
                &ping_payload,
                "2026-12-31T03:00:00Z",
            )
            .unwrap();
        let ping_id = &ping_cards[0].card_id;

        let tcp_payload = serde_json::json!({
            "host": "192.0.2.1",
            "port": 22,
            "protocol": "tcp",
            "success": true,
            "output": "接続成功: 192.0.2.1:22 (ポート 22, 5 ms)"
        })
        .to_string();
        let tcp_cards = port
            .record_tool_observation(
                "self_network_test_connection",
                Some("192.0.2.1"),
                Some("tcp_probe"),
                &tcp_payload,
                "2026-12-31T03:00:00Z",
            )
            .unwrap();
        let tcp_id = &tcp_cards[0].card_id;

        let arp_cards = port
            .record_tool_observation(
                "arp",
                Some("R1"),
                Some("show arp"),
                r#"{"arp_table":[{"ip_address":"192.0.2.10","mac_address":"00:00:5e:00:53:01","interface":"LAN1"}]}"#,
                "2026-12-31T03:00:00Z",
            )
            .unwrap();
        let arp_id = &arp_cards[0].card_id;

        // 30s later: ping (60s TTL), tcp (60s TTL), and arp (300s TTL) are all fresh.
        let ping_fresh = port
            .get_fact_detail(ping_id, "2026-12-31T03:00:30Z")
            .unwrap()
            .unwrap();
        assert_eq!(ping_fresh.ttl_sec, 60);
        assert_eq!(ping_fresh.age_sec, 30);
        assert!(!ping_fresh.expired);
        assert_eq!(
            ping_fresh.recommended_tool.as_deref(),
            Some("self_network_ping")
        );

        let tcp_fresh = port
            .get_fact_detail(tcp_id, "2026-12-31T03:00:30Z")
            .unwrap()
            .unwrap();
        assert_eq!(tcp_fresh.ttl_sec, 60);
        assert!(!tcp_fresh.expired);
        assert_eq!(
            tcp_fresh.recommended_tool.as_deref(),
            Some("self_network_test_connection")
        );

        // 120s later: ping is expired (120 > 60), arp is still fresh (120 <= 300).
        let ping_expired = port
            .get_fact_detail(ping_id, "2026-12-31T03:02:00Z")
            .unwrap()
            .unwrap();
        assert!(ping_expired.expired);

        let arp_fresh = port
            .get_fact_detail(arp_id, "2026-12-31T03:02:00Z")
            .unwrap()
            .unwrap();
        assert_eq!(arp_fresh.ttl_sec, 300);
        assert!(!arp_fresh.expired);
        assert_eq!(
            arp_fresh.recommended_tool.as_deref(),
            Some("get_state(resource=arp)")
        );
    }

    #[test]
    fn rag_observations_ingest_without_ttl_expiration() {
        let store = SqliteStore::in_memory().unwrap();
        let port = SqliteFactIntentPort::new(store);

        let payload = serde_json::json!({
            "query": "F220 VLAN設定",
            "brand": "fitelnet",
            "citations": [
                {"source_path": "fitelnet/vlan_access.md", "similarity_score": 0.88, "rank": 1},
                {"source_path": "fitelnet/vlan_trunk.md", "similarity_score": 0.74, "rank": 2}
            ],
            "output": "interface GigaEthernet 1/4\n vlan-id 10"
        })
        .to_string();
        let cards = port
            .record_tool_observation(
                "query_rag",
                Some("fitelnet"),
                Some("F220 VLAN設定"),
                &payload,
                "2026-12-31T04:00:00Z",
            )
            .unwrap();
        assert_eq!(cards.len(), 1);
        assert!(cards[0].title.contains("rag | vlan_access.md 他1件"));

        // Even 1 year later, RAG knowledge references must never expire by TTL.
        let detail = port
            .get_fact_detail(&cards[0].card_id, "2027-12-31T04:00:00Z")
            .unwrap()
            .unwrap();
        assert_eq!(detail.fact.fact_type, "rag_reference");
        assert!(!detail.expired);
        assert_eq!(detail.recommended_tool.as_deref(), Some("query_rag"));
        assert_eq!(detail.snapshots[0].source_kind, "rag_document");
    }

    #[test]
    fn generic_get_state_resources_ingest_into_fact_graph() {
        let store = SqliteStore::in_memory().unwrap();
        let port = SqliteFactIntentPort::new(store);

        let tunnel_payload = serde_json::json!({
            "metadata": {"source_device": "NakaokuGW", "resource": "tunnel"},
            "tunnel": [
                {"name": "TUNNEL[1]", "status": "up", "dst": "2001:db8::64"},
                {"name": "TUNNEL[2]", "status": "down", "dst": "2001:db8::65"}
            ]
        })
        .to_string();
        let tunnel_cards = port
            .record_tool_observation(
                "tunnel",
                Some("NakaokuGW"),
                None,
                &tunnel_payload,
                "2026-12-31T04:43:46Z",
            )
            .unwrap();
        assert_eq!(tunnel_cards.len(), 1);
        assert!(
            tunnel_cards[0].title.contains("tunnel | 1/2 up"),
            "{:?}",
            tunnel_cards[0].title
        );
        let detail = port
            .get_fact_detail(&tunnel_cards[0].card_id, "2026-12-31T04:44:00Z")
            .unwrap()
            .unwrap();
        assert_eq!(detail.fact.fact_type, "tunnel_state");
        assert!(!detail.expired);
        assert_eq!(
            detail.recommended_tool.as_deref(),
            Some("get_state(resource=tunnel)")
        );

        let iface_payload = serde_json::json!({
            "interfaces": [
                {"name": "LAN1", "status": "up"},
                {"name": "LAN2", "status": "up"},
                {"name": "LAN3", "status": "down"}
            ]
        })
        .to_string();
        let iface_cards = port
            .record_tool_observation(
                "interfaces",
                Some("NakaokuGW"),
                None,
                &iface_payload,
                "2026-12-31T04:44:00Z",
            )
            .unwrap();
        assert_eq!(iface_cards.len(), 1);
        assert!(
            iface_cards[0].title.contains("interfaces | 2/3 up"),
            "{:?}",
            iface_cards[0].title
        );

        let sys_payload = serde_json::json!({
            "model": "RTX1220",
            "version": "Rev.15.04.01"
        })
        .to_string();
        let sys_cards = port
            .record_tool_observation(
                "system",
                Some("NakaokuGW"),
                None,
                &sys_payload,
                "2026-12-31T04:44:00Z",
            )
            .unwrap();
        assert_eq!(sys_cards.len(), 1);
        assert!(
            sys_cards[0].title.contains("system | 2件"),
            "{:?}",
            sys_cards[0].title
        );
    }

    #[test]
    fn sqlite_analytics_end_to_end_with_present_completion() {
        use mikomai_core::port::{InferencePort, PortFuture};
        struct MockInference(&'static str);
        impl InferencePort for MockInference {
            fn complete<'a>(&'a self, _: &'a str) -> PortFuture<'a, String> {
                Box::pin(async move { Ok(self.0.to_string()) })
            }
        }

        let analytics = SqliteObservationAnalytics;

        // (a) Large table count + minority omission
        let mut ndp_entries: Vec<serde_json::Value> = (0..20)
            .map(|i| {
                serde_json::json!({
                    "interface": "LAN1",
                    "ip_address": format!("2001:db8::{i:x}"),
                    "neighbor_state": "STALE",
                    "link_layer_address": format!("00:00:5e:00:53:{:02x}", i % 10)
                })
            })
            .collect();
        ndp_entries.push(serde_json::json!({
            "interface": "LAN2",
            "ip_address": "2001:db8:1::1",
            "neighbor_state": "DELAY",
            "link_layer_address": "00:00:5e:00:53:10"
        }));
        let mut table_task =
            mikomai_core::TaskSnapshot::new("NakaokuGWのNDP状態を確認してください");
        table_task.evidence.push(mikomai_core::Evidence::from_tool(
            serde_json::json!({"ndp": ndp_entries}).to_string(),
            Some("NakaokuGW".into()),
            Some("get_state".into()),
        ));
        let table_out =
            mikomai_core::block_on(mikomai_core::response::present_completion_with_analytics(
                &table_task,
                "draft",
                "",
                "",
                "",
                &MockInference("LAN1で20件のSTALEを確認しました。"),
                Some(&analytics),
            ));
        assert!(table_out.contains("合計: 21件"), "{table_out}");
        assert!(table_out.contains("LAN1: 20件、LAN2: 1件"), "{table_out}");

        // (b) ARP x NDP dual-stack join & IPv6 mismatch detection
        let arp = serde_json::json!({
            "arp_table": [
                {"ip_address": "192.0.2.10", "mac_address": "00-00-5E-00-53-01", "interface": "LAN1(port1)"},
                {"ip_address": "198.51.100.1", "mac_address": "00:00:5e:00:53:02", "interface": "LAN2"}
            ]
        })
        .to_string();
        let ndp = serde_json::json!({
            "ndp": [
                {"ip_address": "2001:db8::10", "link_layer_address": "0000.5e00.5301", "interface": "LAN1", "neighbor_state": "STALE"},
                {"ip_address": "2001:db8::2", "link_layer_address": "00:00:5e:00:53:02", "interface": "LAN2", "neighbor_state": "REACHABLE"}
            ]
        })
        .to_string();
        let mut ds_task = mikomai_core::TaskSnapshot::new(
            "ARP テーブルと NDP ネイバーテーブルを実機から取得し、同一の MAC アドレスが IPv4 と IPv6 の両方で観測されている端末を比較して",
        );
        ds_task.evidence.push(mikomai_core::Evidence::from_tool(
            arp,
            Some("NakaokuGW".into()),
            Some("get_state".into()),
        ));
        ds_task.evidence.push(mikomai_core::Evidence::from_tool(
            ndp,
            Some("NakaokuGW".into()),
            Some("get_state".into()),
        ));
        let ds_out = mikomai_core::block_on(
            mikomai_core::response::present_completion_with_analytics(
                &ds_task,
                "draft",
                "",
                "",
                "",
                &MockInference(
                    "| `00:00:5e:00:53:01` | 192.0.2.10 | 2001:db8::2 |\n| `00:00:5e:00:53:02` | 198.51.100.1 | 2001:db8::2 |",
                ),
                Some(&analytics),
            ),
        );
        assert!(
            ds_out.contains("【観測実測照合補足 (ARP × NDP)】"),
            "{ds_out}"
        );
        assert!(ds_out.contains("`00:00:5e:00:53:01` | IPv4: 192.0.2.10 (LAN1(port1)) | NDP実測: 1件 (LAN1: 1件) | IPv6例: 2001:db8::10 (LAN1)"), "{ds_out}");

        // (c) Yamaha default route extraction & supplement
        let yamaha_routing = "\
宛先ネットワーク    ゲートウェイ     インタフェース  種別  付加情報
default             -                 TUNNEL[1]    static
宛先ネットワーク         ゲートウェイ             インタフェース  タイプ
default                  fe80::200:5eff:fe00:5301
                                                  LAN2(DHCP)      static";
        let mut rt_task = mikomai_core::TaskSnapshot::new(
            "NakaokuGW のIPv4とIPv6のデフォルトルートを確認して報告してください。",
        );
        let mut ev = mikomai_core::Evidence::from_tool(
            yamaha_routing,
            Some("NakaokuGW".into()),
            Some("fetch_routing".into()),
        );
        ev.source.success = Some(true);
        rt_task.evidence.push(ev);
        let rt_out =
            mikomai_core::block_on(mikomai_core::response::present_completion_with_analytics(
                &rt_task,
                "draft",
                "",
                "",
                "",
                &MockInference("IPv4デフォルトルートはゲートウェイ指定なしです。"),
                Some(&analytics),
            ));
        assert!(rt_out.contains("【デフォルトルート観測詳細】"), "{rt_out}");
        assert!(rt_out.contains("`TUNNEL[1]`"), "{rt_out}");
        assert!(rt_out.contains("`LAN2(DHCP)`"), "{rt_out}");
    }

    #[test]
    fn config_and_dhcp_relay_project_l1_facts_from_l0_snapshots() {
        let store = SqliteStore::in_memory().unwrap();
        let port = SqliteFactIntentPort::new(store);
        let now = "2026-12-31T12:00:00Z";

        let cfg_cards = port
            .record_tool_observation(
                "fetch_config",
                Some("r1"),
                Some("show running-config"),
                "hostname r1\ninterface GigabitEthernet0/1\n ip address 192.0.2.1 255.255.255.0\n",
                now,
            )
            .unwrap();
        assert_eq!(cfg_cards.len(), 1);
        let cfg_detail = port
            .get_fact_detail(&cfg_cards[0].card_id, now)
            .unwrap()
            .unwrap();
        assert_eq!(cfg_detail.fact.fact_type, "config_state");
        assert_eq!(cfg_detail.fact.tier, FactTierKind::L1);
        assert_eq!(cfg_detail.snapshots.len(), 1);
        assert_eq!(cfg_detail.snapshots[0].source_kind, "config");
        assert_eq!(cfg_detail.recommended_tool.as_deref(), Some("fetch_config"));

        let relay_cards = port
            .record_tool_observation(
                "dhcp_relay",
                Some("r1"),
                Some("show_config | local section interface"),
                r#"{"dhcp_relay":[{"interface":"GigabitEthernet0/1","helper_addresses":["198.51.100.10"]}]}"#,
                now,
            )
            .unwrap();
        assert_eq!(relay_cards.len(), 2);
        let relay_detail = port
            .get_fact_detail(&relay_cards[0].card_id, now)
            .unwrap()
            .unwrap();
        let relay_cfg_detail = port
            .get_fact_detail(&relay_cards[1].card_id, now)
            .unwrap()
            .unwrap();
        assert_eq!(relay_detail.fact.fact_type, "dhcp_relay_state");
        assert_eq!(relay_cfg_detail.fact.fact_type, "config_state");
        assert_eq!(relay_cfg_detail.fact.tier, FactTierKind::L1);
        assert_eq!(relay_detail.snapshots.len(), 1);
        assert_eq!(relay_detail.snapshots[0].source_kind, "dhcp_relay");
        assert_eq!(
            relay_detail.snapshots[0].snapshot_id,
            relay_cfg_detail.snapshots[0].snapshot_id
        );
    }

    #[test]
    fn fact_history_and_snapshot_history_compute_structured_diffs() {
        let store = SqliteStore::in_memory().unwrap();
        let port = SqliteFactIntentPort::new(store);

        port.upsert_fact(
            &NewFactRecord {
                fact_id: "F-hist-1".into(),
                tier: FactTierKind::L1,
                provenance: FactProvenanceKind::Deterministic,
                fact_type: "routing_summary".into(),
                subject_id: "r1".into(),
                dedup_key: "default".into(),
                title: "Default route via 198.51.100.1".into(),
                body_json: r#"{"next_hop":"198.51.100.1","metric":10,"raw_output":"line1\nline2"}"#
                    .into(),
                anomaly_flags: vec!["flap".into()],
                observed_at: "2026-01-01T10:00:00Z".into(),
                fts_keywords: "route default".into(),
            },
            &[],
        )
        .unwrap();

        port.upsert_fact(
            &NewFactRecord {
                fact_id: "F-hist-2".into(),
                tier: FactTierKind::L1,
                provenance: FactProvenanceKind::Deterministic,
                fact_type: "routing_summary".into(),
                subject_id: "r1".into(),
                dedup_key: "default".into(),
                title: "Default route via 203.0.113.1".into(),
                body_json: r#"{"next_hop":"203.0.113.1","metric":20,"raw_output":"line1\nline3"}"#
                    .into(),
                anomaly_flags: vec!["asymmetric".into()],
                observed_at: "2026-01-01T10:05:00Z".into(),
                fts_keywords: "route default".into(),
            },
            &[],
        )
        .unwrap();

        let history = port
            .get_fact_history("routing_summary", "r1", "default", 10)
            .unwrap();
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].fact.fact_id, "F-hist-2");
        assert!(history[1].diff_from_previous.is_none());

        let diff = history[0].diff_from_previous.as_ref().unwrap();
        assert!(diff.title_changed);
        assert_eq!(diff.added_flags, vec!["asymmetric"]);
        assert_eq!(diff.removed_flags, vec!["flap"]);
        assert!(diff.field_diffs.iter().any(|d| d.path == "next_hop"
            && d.before.as_deref() == Some("198.51.100.1")
            && d.after.as_deref() == Some("203.0.113.1")));
        assert!(diff.line_diff.as_deref().unwrap_or("").contains("- line2"));
        assert!(diff.line_diff.as_deref().unwrap_or("").contains("+ line3"));
        assert!(diff.summary.contains("next_hop"));

        port.append_canonical_snapshot(&CanonicalSnapshotRecord {
            snapshot_id: "snap-h1".into(),
            device_id: Some("r1".into()),
            source_kind: "cli".into(),
            status: SnapshotStatusKind::ObservedData,
            content_hash: "h1".into(),
            payload_json: r#"{"raw_output":"v1\nok"}"#.into(),
            raw_command: Some("show route".into()),
            observed_at: "2026-01-01T10:00:00Z".into(),
            ttl_sec: 300,
            valid: true,
        })
        .unwrap();
        port.append_canonical_snapshot(&CanonicalSnapshotRecord {
            snapshot_id: "snap-h2".into(),
            device_id: Some("r1".into()),
            source_kind: "cli".into(),
            status: SnapshotStatusKind::ObservedData,
            content_hash: "h2".into(),
            payload_json: r#"{"raw_output":"v2\nok"}"#.into(),
            raw_command: Some("show route".into()),
            observed_at: "2026-01-01T10:05:00Z".into(),
            ttl_sec: 300,
            valid: true,
        })
        .unwrap();

        let snap_history = port
            .get_snapshot_history(Some("r1"), "cli", Some("show route"), 10)
            .unwrap();
        assert_eq!(snap_history.len(), 2);
        let snap_diff = snap_history[0].diff_from_previous.as_ref().unwrap();
        assert!(snap_diff.content_changed);
        assert!(snap_diff
            .line_diff
            .as_deref()
            .unwrap_or("")
            .contains("- v1"));
        assert!(snap_diff
            .line_diff
            .as_deref()
            .unwrap_or("")
            .contains("+ v2"));
    }
}
