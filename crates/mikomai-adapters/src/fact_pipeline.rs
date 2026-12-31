//! Adapter implementation of `mikomai_core::domain::fact_intent::FactIntentPort`
//! backed by `mikomai_store::SqliteStore`, plus deterministic L0 canonical snapshot
//! to L1 fact and `IndexCard` projection pipelines.

use chrono::{DateTime, Utc};
use mikomai_core::domain::fact_intent::{
    CanonicalSnapshotRecord, CardSearchHit, EpisodicCardRecord, FactIntentGraphSnapshot,
    FactIntentPort, FactProvenanceKind, FactRecord, FactRefKindSpec, FactRefRecord, FactTierKind,
    FactUpsertResult, IntentRecord, IntentStatusKind, NewFactRecord, ObservationState, RunRecord,
    RunStatusKind, SnapshotStatusKind,
};
use mikomai_core::domain::index_card::{
    format_age_label, format_live_fact_title, format_past_context_title, CardKind, IndexCard,
};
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
            episodic_cards,
        })
    }
}

/// Projects a live `FactRow` into a compact `IndexCard` for planner prompt rendering.
pub fn project_fact_to_card(fact: &FactRow, now_rfc3339: &str) -> IndexCard {
    let age_label = compute_age_label(&fact.last_seen_at, now_rfc3339);
    IndexCard {
        card_id: fact.fact_id.clone(),
        kind: CardKind::LiveFact,
        subject_id: fact.subject_id.clone(),
        title: fact.title.clone(),
        anomaly_flags: fact.anomaly_flags.clone(),
        body: Some(fact.body_json.clone()),
        age_label,
    }
}

/// Projects an `EpisodicCardRow` into a `PastContext` `IndexCard` (hint-only).
pub fn project_episodic_to_card(card: &EpisodicCardRow, now_rfc3339: &str) -> IndexCard {
    let age_label = compute_age_label(&card.created_at, now_rfc3339);
    let subject = card
        .subject_entities
        .first()
        .cloned()
        .unwrap_or_else(|| "global".into());
    IndexCard {
        card_id: card.card_id.clone(),
        kind: CardKind::PastContext,
        subject_id: subject.clone(),
        title: format_past_context_title(&card.card_id, &subject, &card.summary, &age_label),
        anomaly_flags: Vec::new(),
        body: Some(card.summary.clone()),
        age_label,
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
        "fetch_routing" | "routing" | "routes" => {
            ingest_routing_observation(store, device_id, raw_command, payload_json, observed_at)
        }
        "mac_table" | "mac_entry" => {
            ingest_mac_observation(store, device_id, raw_command, payload_json, observed_at)
        }
        "arp" | "fetch_arp" => ingest_neighbor_observation(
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
        "graph_neighbors" | "locate_endpoint" | "graph_path" | "graph_impact" => {
            ingest_graph_observation(
                store,
                tool_kind,
                device_id,
                raw_command,
                payload_json,
                observed_at,
            )
        }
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
    let snap_id = format!("snap-{source_kind}-{}", short_id());
    store
        .append_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: snap_id.clone(),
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
    let title = format_live_fact_title(
        &fact_id,
        subject,
        source_kind,
        &metric,
        &[],
        "0s ago",
    );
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
        store.append_canonical_snapshot(&snap).map_err(store_err)?;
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
        store.append_canonical_snapshot(&snap).map_err(store_err)?;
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
    #[serde(default)]
    entries: Vec<MacEntryItem>,
    #[serde(default)]
    truncated: bool,
}

#[derive(Debug, Default, Deserialize)]
struct MacEntryItem {
    #[serde(default)]
    mac: Option<String>,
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
    let snap_id = format!("snap-mac-{}", short_id());
    store
        .append_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: snap_id.clone(),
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
    let body = format!(r#"{{"count":{count},"truncated":{}}}"#, parsed.truncated);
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
    unresolved_peers: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    missing_hops: Vec<serde::de::IgnoredAny>,
    #[serde(default)]
    stale_nodes: Vec<serde::de::IgnoredAny>,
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
        + parsed.affected_devices.len();
    let status = if count == 0 {
        SnapshotStatus::ObservedEmpty
    } else {
        SnapshotStatus::ObservedData
    };
    let hash = sha256_hex(payload_json);
    let snap_id = format!("snap-gr-{}", short_id());
    store
        .append_canonical_snapshot(&CanonicalSnapshotRow {
            snapshot_id: snap_id.clone(),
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

fn outcome_fact_id(outcome: FactUpsertOutcome) -> String {
    match outcome {
        FactUpsertOutcome::Inserted { fact_id }
        | FactUpsertOutcome::Deduplicated { fact_id, .. }
        | FactUpsertOutcome::Replaced { fact_id, .. } => fact_id,
    }
}

fn compute_age_label(ts_rfc3339: &str, now_rfc3339: &str) -> String {
    let parsed_ts = DateTime::parse_from_rfc3339(ts_rfc3339).map(|d| d.with_timezone(&Utc));
    let parsed_now = DateTime::parse_from_rfc3339(now_rfc3339).map(|d| d.with_timezone(&Utc));
    match (parsed_ts, parsed_now) {
        (Ok(ts), Ok(now)) => format_age_label((now - ts).num_seconds()),
        _ => "0s ago".into(),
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
        assert!(arp_cards[0].title.contains("3件 (unique MAC: 2)"), "{:?}", arp_cards[0]);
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
        let mut table_task = mikomai_core::TaskSnapshot::new("NakaokuGWのNDP状態を確認してください");
        table_task.evidence.push(mikomai_core::Evidence::from_tool(
            serde_json::json!({"ndp": ndp_entries}).to_string(),
            Some("NakaokuGW".into()),
            Some("get_state".into()),
        ));
        let table_out = mikomai_core::block_on(
            mikomai_core::response::present_completion_with_analytics(
                &table_task,
                "draft",
                "",
                "",
                "",
                &MockInference("LAN1で20件のSTALEを確認しました。"),
                Some(&analytics),
            ),
        );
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
        assert!(ds_out.contains("【観測実測照合補足 (ARP × NDP)】"), "{ds_out}");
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
        let rt_out = mikomai_core::block_on(
            mikomai_core::response::present_completion_with_analytics(
                &rt_task,
                "draft",
                "",
                "",
                "",
                &MockInference("IPv4デフォルトルートはゲートウェイ指定なしです。"),
                Some(&analytics),
            ),
        );
        assert!(rt_out.contains("【デフォルトルート観測詳細】"), "{rt_out}");
        assert!(rt_out.contains("`TUNNEL[1]`"), "{rt_out}");
        assert!(rt_out.contains("`LAN2(DHCP)`"), "{rt_out}");
    }
}
