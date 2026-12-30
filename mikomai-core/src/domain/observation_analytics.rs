//! Pure domain types and port for SQL-backed deterministic observation analytics.

use crate::error::CoreResult;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TableAggregate {
    pub table_key: String,
    pub total: usize,
    pub by_iface: BTreeMap<String, usize>,
    pub state_field: Option<String>,
    pub by_state: BTreeMap<String, usize>,
    pub by_iface_state: BTreeMap<String, BTreeMap<String, usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DualStackMacEntry {
    pub mac: String,
    pub ipv4_entries: Vec<(String, String)>,
    pub ipv6_entries: Vec<(String, String)>,
    pub ndp_total_count: usize,
    pub ndp_by_iface: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ArpNdpDualStackSummary {
    pub arp_total: usize,
    pub ndp_total: usize,
    pub arp_by_iface: BTreeMap<String, usize>,
    pub arp_unique_macs_by_iface: BTreeMap<String, usize>,
    pub ndp_by_iface: BTreeMap<String, usize>,
    pub ndp_unique_macs_by_iface: BTreeMap<String, usize>,
    pub dual_stack_macs: Vec<DualStackMacEntry>,
    /// All observed IPv6 -> set of lowercase MACs across raw NDP entries.
    pub ipv6_to_macs: HashMap<String, BTreeSet<String>>,
    /// All known lowercase MACs observed in ARP or NDP.
    pub all_macs: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DefaultRouteInfo {
    pub family: String,
    pub destination: String,
    pub gateway: String,
    pub interface: String,
    pub route_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ObservationAnalyticsReport {
    pub tables: Vec<TableAggregate>,
    pub arp_ndp_dual_stack: Option<ArpNdpDualStackSummary>,
    pub default_routes: Vec<DefaultRouteInfo>,
}

/// Outbound port allowing `mikomai-core` to delegate relational table
/// aggregation, cross-table joins (e.g. ARP x NDP), and route summarization to
/// the SQLite analytics engine without depending on `mikomai-store`.
pub trait ObservationAnalyticsPort: Send + Sync {
    fn analyze_evidence(
        &self,
        evidence: &[crate::Evidence],
    ) -> CoreResult<ObservationAnalyticsReport>;
}
