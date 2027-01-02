//! Multi-layer network graph domain model and common analysis envelopes.

use super::prefix::IpPrefix;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::net::IpAddr;

/// 3-valued certainty reported by every graph analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Certainty {
    Confirmed,
    Inferred,
    Unknown,
}

impl Certainty {
    /// Combine two certainties conservatively (weakest wins).
    pub fn combine(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            (Self::Inferred, _) | (_, Self::Inferred) => Self::Inferred,
            (Self::Confirmed, Self::Confirmed) => Self::Confirmed,
        }
    }
}

/// Default TTL in minutes for freshness checks.
pub const DEFAULT_GRAPH_TTL_MINUTES: i64 = 15;
/// Maximum number of stale/missing devices suggested for automatic refresh.
pub const DEFAULT_MAX_AUTO_REFRESH_DEVICES: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PortRef {
    pub device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
}

impl PortRef {
    pub fn device_only(device: impl Into<String>) -> Self {
        Self {
            device: device.into(),
            interface: None,
        }
    }

    pub fn with_interface(device: impl Into<String>, interface: impl Into<String>) -> Self {
        Self {
            device: device.into(),
            interface: Some(interface.into()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    LldpLink,
    LagMember,
    L3Adjacent,
    BgpPeer,
    OspfNeighbor,
    BfdSession,
    TunnelPeer,
    IpsecPeer,
}

impl EdgeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LldpLink => "peer_lldp",
            Self::LagMember => "lag_member",
            Self::L3Adjacent => "l3_adjacent",
            Self::BgpPeer => "peer_bgp",
            Self::OspfNeighbor => "peer_ospf",
            Self::BfdSession => "peer_bfd",
            Self::TunnelPeer => "peer_tunnel",
            Self::IpsecPeer => "peer_ipsec",
        }
    }

    pub fn from_db_kind(kind: &str) -> Option<Self> {
        match kind {
            "peer_lldp" => Some(Self::LldpLink),
            "lag_member" => Some(Self::LagMember),
            "l3_adjacent" => Some(Self::L3Adjacent),
            "peer_bgp" => Some(Self::BgpPeer),
            "peer_ospf" => Some(Self::OspfNeighbor),
            "peer_bfd" => Some(Self::BfdSession),
            "peer_tunnel" => Some(Self::TunnelPeer),
            "peer_ipsec" => Some(Self::IpsecPeer),
            _ => None,
        }
    }

    pub fn is_physical_or_l2(self) -> bool {
        matches!(self, Self::LldpLink | Self::LagMember)
    }

    pub fn is_l3_routing(self) -> bool {
        matches!(
            self,
            Self::L3Adjacent | Self::BgpPeer | Self::OspfNeighbor | Self::BfdSession
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeConfidence {
    ConfirmedLldpAndL3,
    ConfirmedBidirectional,
    ObservedLldpAndL3,
    ObservedLldp,
    ObservedOspf,
    ObservedBgp,
    ObservedBfd,
    ObservedTunnel,
    ObservedIpsec,
    InferredSubnet,
}

impl EdgeConfidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ConfirmedLldpAndL3 => "confirmed_lldp_and_l3",
            Self::ConfirmedBidirectional => "confirmed_bidirectional",
            Self::ObservedLldpAndL3 => "observed_lldp_and_l3",
            Self::ObservedLldp => "observed_lldp",
            Self::ObservedOspf => "observed_ospf",
            Self::ObservedBgp => "observed_bgp",
            Self::ObservedBfd => "observed_bfd",
            Self::ObservedTunnel => "observed_tunnel",
            Self::ObservedIpsec => "observed_ipsec",
            Self::InferredSubnet => "inferred_subnet",
        }
    }

    pub fn from_label(label: Option<&str>, kind: EdgeKind) -> Self {
        match label {
            Some("confirmed_lldp_and_l3") => Self::ConfirmedLldpAndL3,
            Some("confirmed_bidirectional") => Self::ConfirmedBidirectional,
            Some("observed_lldp_and_l3") => Self::ObservedLldpAndL3,
            Some("observed_lldp") => Self::ObservedLldp,
            Some("observed_ospf") => Self::ObservedOspf,
            Some("observed_bgp") => Self::ObservedBgp,
            Some("observed_bfd") => Self::ObservedBfd,
            Some("observed_tunnel") => Self::ObservedTunnel,
            Some("observed_ipsec") => Self::ObservedIpsec,
            Some("inferred_subnet") => Self::InferredSubnet,
            _ => match kind {
                EdgeKind::LldpLink => Self::ObservedLldp,
                EdgeKind::OspfNeighbor => Self::ObservedOspf,
                EdgeKind::BgpPeer => Self::ObservedBgp,
                EdgeKind::BfdSession => Self::ObservedBfd,
                EdgeKind::TunnelPeer => Self::ObservedTunnel,
                EdgeKind::IpsecPeer => Self::ObservedIpsec,
                EdgeKind::LagMember => Self::ConfirmedBidirectional,
                EdgeKind::L3Adjacent => Self::InferredSubnet,
            },
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::ConfirmedLldpAndL3 => 0,
            Self::ConfirmedBidirectional => 1,
            Self::ObservedLldpAndL3 => 2,
            Self::ObservedLldp => 3,
            Self::ObservedOspf | Self::ObservedBgp | Self::ObservedBfd => 4,
            Self::ObservedTunnel | Self::ObservedIpsec => 5,
            Self::InferredSubnet => 6,
        }
    }

    pub fn is_confirmed(self) -> bool {
        !matches!(self, Self::InferredSubnet)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceKind {
    Physical,
    Lag,
    Svi,
    SubInterface,
    Loopback,
    Tunnel,
    Unknown,
}

impl InterfaceKind {
    pub fn infer_from_name(name: &str) -> Self {
        let lower = name.trim().to_ascii_lowercase();
        if lower.starts_with("vlan") || lower.starts_with("irb") || lower.starts_with("bvi") {
            Self::Svi
        } else if lower.starts_with("port-channel")
            || lower.starts_with("po") && lower[2..].chars().all(|c| c.is_ascii_digit())
            || lower.starts_with("ae") && lower[2..].chars().all(|c| c.is_ascii_digit())
            || lower.starts_with("bond")
            || lower.starts_with("lag")
        {
            Self::Lag
        } else if lower.starts_with("loopback") || lower.starts_with("lo") {
            Self::Loopback
        } else if lower.starts_with("tunnel")
            || lower.starts_with("tun")
            || lower.starts_with("gre")
        {
            Self::Tunnel
        } else if lower.contains('.') {
            Self::SubInterface
        } else if !lower.is_empty() {
            Self::Physical
        } else {
            Self::Unknown
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkStatus {
    Up,
    Down,
    Unknown,
}

impl LinkStatus {
    pub fn from_label(raw: Option<&str>) -> Self {
        match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("up") | Some("active") | Some("connected") => Self::Up,
            Some("down")
            | Some("administratively down")
            | Some("admin-down")
            | Some("disabled")
            | Some("err-disabled") => Self::Down,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitchportMode {
    Access,
    Trunk,
    Routed,
    Unknown,
}

/// Set of VLAN IDs (1..=4094), compactly stored as a sorted set or `All`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "vlans", rename_all = "snake_case")]
pub enum VlanSet {
    All,
    None,
    List(BTreeSet<u16>),
}

impl VlanSet {
    pub fn contains(&self, vlan_id: u16) -> bool {
        match self {
            Self::All => (1..=4094).contains(&vlan_id),
            Self::None => false,
            Self::List(set) => set.contains(&vlan_id),
        }
    }

    /// Parse VLAN list expressions such as `"1,10-20,100"`, `"all"`, `"1-4094"`, `"none"`.
    pub fn parse_spec(raw: &str) -> Self {
        let s = raw.trim().to_ascii_lowercase();
        if s.is_empty() || s == "none" {
            return Self::None;
        }
        if s == "all" || s == "1-4094" {
            return Self::All;
        }
        let mut set = BTreeSet::new();
        for token in s.split(',') {
            let tok = token.trim();
            if tok.is_empty() {
                continue;
            }
            if let Some((start_s, end_s)) = tok.split_once('-') {
                if let (Ok(start), Ok(end)) =
                    (start_s.trim().parse::<u16>(), end_s.trim().parse::<u16>())
                {
                    let lo = start.min(end).max(1);
                    let hi = start.max(end).min(4094);
                    for v in lo..=hi {
                        set.insert(v);
                    }
                }
            } else if let Ok(v) = tok.parse::<u16>() {
                if (1..=4094).contains(&v) {
                    set.insert(v);
                }
            }
        }
        if set.is_empty() {
            Self::None
        } else {
            Self::List(set)
        }
    }

    /// Compact range display string (e.g. `"1,10-12,20"`).
    pub fn to_range_string(&self) -> String {
        match self {
            Self::All => "all".to_string(),
            Self::None => "none".to_string(),
            Self::List(set) => {
                let mut iter = set.iter().copied();
                let Some(mut start) = iter.next() else {
                    return "none".to_string();
                };
                let mut end = start;
                let mut parts = Vec::new();
                for v in iter {
                    if v == end + 1 {
                        end = v;
                    } else {
                        if start == end {
                            parts.push(start.to_string());
                        } else {
                            parts.push(format!("{start}-{end}"));
                        }
                        start = v;
                        end = v;
                    }
                }
                if start == end {
                    parts.push(start.to_string());
                } else {
                    parts.push(format!("{start}-{end}"));
                }
                parts.join(",")
            }
        }
    }
}

impl FromIterator<u16> for VlanSet {
    fn from_iter<T: IntoIterator<Item = u16>>(iter: T) -> Self {
        let set: BTreeSet<u16> = iter
            .into_iter()
            .filter(|v| (1..=4094).contains(v))
            .collect();
        if set.is_empty() {
            Self::None
        } else {
            Self::List(set)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwitchportConfig {
    pub mode: SwitchportMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access_vlan: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_vlan: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trunk_allowed_vlans: Option<VlanSet>,
}

impl SwitchportConfig {
    /// Returns whether `vlan_id` is explicitly permitted, denied, or unknown on this port.
    pub fn allows_vlan(&self, vlan_id: u16) -> Option<bool> {
        match self.mode {
            SwitchportMode::Access => self.access_vlan.map(|v| v == vlan_id),
            SwitchportMode::Trunk => self
                .trunk_allowed_vlans
                .as_ref()
                .map(|allowed| allowed.contains(vlan_id)),
            SwitchportMode::Routed => Some(false),
            SwitchportMode::Unknown => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceNode {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<String>,
    pub fresh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_minutes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterfaceNode {
    pub device: String,
    pub name: String,
    pub kind: InterfaceKind,
    pub status: LinkStatus,
    #[serde(default)]
    pub vrf: String,
    #[serde(default)]
    pub ipv4_addrs: Vec<IpPrefix>,
    #[serde(default)]
    pub ipv6_addrs: Vec<IpPrefix>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vlan_id: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub switchport: Option<SwitchportConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lag_parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<String>,
    pub fresh: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LagMember {
    pub member_interface: String,
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synchronization: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collecting: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distributing: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LagGroup {
    pub device: String,
    pub aggregate_interface: String,
    #[serde(default)]
    pub members: Vec<LagMember>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_links: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<String>,
    pub fresh: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VlanDefinition {
    pub device: String,
    pub vlan_id: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub status: LinkStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<String>,
    pub fresh: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteEntry {
    pub device: String,
    pub vrf: String,
    pub prefix: IpPrefix,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_hop_ip: Option<IpAddr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out_interface: Option<String>,
    #[serde(default)]
    pub protocol: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_distance: Option<u16>,
    #[serde(default = "default_true")]
    pub active: bool,
    #[serde(default)]
    pub is_blackhole: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<String>,
    pub fresh: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VrrpState {
    Master,
    Backup,
    Init,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VrrpGroup {
    pub device: String,
    pub vrf: String,
    pub interface: String,
    pub vrid: u8,
    #[serde(default)]
    pub virtual_ips: Vec<IpAddr>,
    pub state: VrrpState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master_address: Option<IpAddr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<String>,
    pub fresh: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArpNdpEntry {
    pub device: String,
    pub vrf: String,
    pub ip: IpAddr,
    pub mac: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<String>,
    pub source_kind: String, // "arp" or "ndp"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<String>,
    pub fresh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_minutes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacSighting {
    pub device: String,
    pub vrf: String,
    pub mac: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vlan_id: Option<u16>,
    pub interface: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<String>,
    pub fresh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_minutes: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnresolvedPeer {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chassis_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mgmt_ip: Option<String>,
    #[serde(default)]
    pub seen_from: Vec<PortRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdge {
    pub key: String,
    pub kind: EdgeKind,
    pub from: PortRef,
    pub to: PortRef,
    pub confidence: EdgeConfidence,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subnet: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_at: Option<String>,
    pub fresh: bool,
}

/// Complete typed snapshot assembled by adapters (or unit tests) and passed into `NetworkGraph`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkGraphSnapshot {
    #[serde(default)]
    pub devices: Vec<DeviceNode>,
    #[serde(default)]
    pub interfaces: Vec<InterfaceNode>,
    #[serde(default)]
    pub lags: Vec<LagGroup>,
    #[serde(default)]
    pub vlans: Vec<VlanDefinition>,
    #[serde(default)]
    pub routes: Vec<RouteEntry>,
    #[serde(default)]
    pub vrrp_groups: Vec<VrrpGroup>,
    #[serde(default)]
    pub arp_ndp: Vec<ArpNdpEntry>,
    #[serde(default)]
    pub mac_entries: Vec<MacSighting>,
    #[serde(default)]
    pub unresolved_peers: Vec<UnresolvedPeer>,
    #[serde(default)]
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MissingResource {
    pub device: String,
    pub resource: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct UnresolvedPeerRef {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mgmt_ip: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Citation {
    pub device_name: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collected_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_minutes: Option<i64>,
}

/// Common response wrapper with 3-valued certainty, freshness, gaps, and provenance citations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisEnvelope<T> {
    pub certainty: Certainty,
    pub fresh: bool,
    pub stale_nodes: Vec<String>,
    pub missing_resources: Vec<MissingResource>,
    pub unresolved_peers: Vec<UnresolvedPeerRef>,
    pub refresh_candidates: Vec<String>,
    pub max_auto_refresh: usize,
    pub citations: Vec<Citation>,
    #[serde(flatten)]
    pub result: T,
}

impl<T> AnalysisEnvelope<T> {
    pub fn build(
        certainty: Certainty,
        stale_nodes: BTreeSet<String>,
        missing_resources: BTreeSet<MissingResource>,
        unresolved_peers: BTreeSet<UnresolvedPeerRef>,
        citations: BTreeSet<Citation>,
        result: T,
    ) -> Self {
        let stale_list: Vec<String> = stale_nodes.into_iter().collect();
        let missing_list: Vec<MissingResource> = missing_resources.into_iter().collect();
        let unresolved_list: Vec<UnresolvedPeerRef> = unresolved_peers.into_iter().collect();
        let fresh = stale_list.is_empty() && missing_list.is_empty();
        let mut refresh_candidates: Vec<String> = Vec::new();
        let mut seen = BTreeSet::new();
        for name in stale_list
            .iter()
            .chain(missing_list.iter().map(|m| &m.device))
        {
            if !name.is_empty() && seen.insert(name.clone()) {
                refresh_candidates.push(name.clone());
                if refresh_candidates.len() >= DEFAULT_MAX_AUTO_REFRESH_DEVICES {
                    break;
                }
            }
        }
        Self {
            certainty,
            fresh,
            stale_nodes: stale_list,
            missing_resources: missing_list,
            unresolved_peers: unresolved_list,
            refresh_candidates,
            max_auto_refresh: DEFAULT_MAX_AUTO_REFRESH_DEVICES,
            citations: citations.into_iter().collect(),
            result,
        }
    }
}
