use crate::error::{AdapterError, AdapterResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const GRAPH_TTL_MINUTES: i64 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndpointLookup {
    IpByMac,
    MacByIp,
    InterfaceByMac,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphDataKind {
    Config,
    Routing,
    Arp,
    Interfaces,
    Lldp,
    MacTable,
    Bgp,
    Ospf,
    MacEntry,
    IpsecConnection,
    IkeSa,
    OspfNeighbor,
    Isis,
    Bfd,
    Ndp,
    Vrrp,
    Lacp,
    Tunnel,
    RoutingPolicy,
    PrefixSet,
    PolicyForwarding,
    AclEntry,
    AclBinding,
    Nat,
    DhcpRelay,
    Qos,
    QosInterface,
    Pim,
    Igmp,
    Mpls,
    DnsServer,
    SyslogServer,
    AaaServer,
    Snmp,
    TelemetrySubscription,
    PlatformComponent,
    System,
}

impl GraphDataKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Config => "config",
            Self::Routing => "routing",
            Self::Arp => "arp",
            Self::Interfaces => "interfaces",
            Self::Lldp => "lldp",
            Self::MacTable => "mac_table",
            Self::Bgp => "bgp",
            Self::Ospf => "ospf",
            Self::MacEntry => "mac_entry",
            Self::IpsecConnection => "ipsec_connection",
            Self::IkeSa => "ike_sa",
            Self::OspfNeighbor => "ospf_neighbor",
            Self::Isis => "isis",
            Self::Bfd => "bfd",
            Self::Ndp => "ndp",
            Self::Vrrp => "vrrp",
            Self::Lacp => "lacp",
            Self::Tunnel => "tunnel",
            Self::RoutingPolicy => "routing_policy",
            Self::PrefixSet => "prefix_set",
            Self::PolicyForwarding => "policy_forwarding",
            Self::AclEntry => "acl_entry",
            Self::AclBinding => "acl_binding",
            Self::Nat => "nat",
            Self::DhcpRelay => "dhcp_relay",
            Self::Qos => "qos",
            Self::QosInterface => "qos_interface",
            Self::Pim => "pim",
            Self::Igmp => "igmp",
            Self::Mpls => "mpls",
            Self::DnsServer => "dns_server",
            Self::SyslogServer => "syslog_server",
            Self::AaaServer => "aaa_server",
            Self::Snmp => "snmp",
            Self::TelemetrySubscription => "telemetry_subscription",
            Self::PlatformComponent => "platform_component",
            Self::System => "system",
        }
    }
}

/// An observation payload accepted from any platform's collectors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphIngestInput {
    pub source_id: String,
    pub collected_at: DateTime<Utc>,
    pub device_name: String,
    pub kind: GraphDataKind,
    pub raw: String,
    pub normalized: Option<Value>,
    pub canonical: Option<Value>,
    pub evidence: Option<Value>,
    pub normalizer_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphQuery {
    pub query: String,
    pub device_name: Option<String>,
    pub ip_address: Option<String>,
    pub vlan: Option<u32>,
    pub acl: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphQueryResult {
    pub fresh: bool,
    pub requires_refresh: bool,
    pub facts: Vec<Value>,
    pub relationships: Vec<Value>,
    pub citations: Vec<Value>,
    pub canonical: Vec<Value>,
    pub candidate_devices: Vec<Value>,
}

/// One embedded knowledge chunk stored in SQLite `rag_chunks`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagChunkRecord {
    pub path: String,
    pub text: String,
    pub brand: String,
    pub title: String,
    pub summary: String,
    pub os_version: String,
    pub category: String,
    pub command_type: String,
    pub target_model: String,
    pub chunk_index: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub content_hash: String,
    pub embedding: Vec<f32>,
}

/// Candidate returned by vector or full-text search before evidence reranking.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagChunkCandidate {
    pub path: String,
    pub text: String,
    pub brand: String,
    pub chunk_index: usize,
    pub distance: f32,
}

/// Stored chunk projection used to preview and expand a selected source.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RagDocumentChunk {
    pub path: String,
    pub text: String,
    pub chunk_index: usize,
    pub title: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubgraphRequest {
    pub roots: Vec<String>,
    pub depth: u8,
    pub relations: Vec<SubgraphRelation>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubgraphRelation {
    Interface,
    Bgp,
    Vrf,
    Route,
    Ospf,
    MacEntry,
    IpsecConnection,
    IkeSa,
    OspfNeighbor,
    Isis,
    Bfd,
    Lldp,
    Ndp,
    Vrrp,
    Lacp,
    Tunnel,
    RoutingPolicy,
    PrefixSet,
    PolicyForwarding,
    AclEntry,
    AclBinding,
    Nat,
    DhcpRelay,
    Qos,
    QosInterface,
    Pim,
    Igmp,
    Mpls,
    DnsServer,
    SyslogServer,
    AaaServer,
    Snmp,
    TelemetrySubscription,
    PlatformComponent,
    System,
    PeerLldp,
    L3Adjacent,
    PeerBgp,
    PeerOspf,
    PeerBfd,
    PeerTunnel,
    PeerIpsec,
    OnInterface,
    LagMember,
    EndpointSeenOn,
}

impl SubgraphRelation {
    pub(super) fn kinds(self) -> Vec<String> {
        let table = match self {
            Self::Interface => return vec!["has_interface".into(), "interface".into()],
            Self::Bgp => return vec!["device_has_bgp".into(), "bgp".into(), "peer_bgp".into()],
            Self::Vrf => return vec!["device_has_vrf".into(), "vrf".into()],
            Self::Route => return vec!["device_has_route".into(), "route".into()],
            Self::PeerLldp => return vec!["peer_lldp".into()],
            Self::L3Adjacent => return vec!["l3_adjacent".into()],
            Self::PeerBgp => return vec!["peer_bgp".into()],
            Self::PeerOspf => return vec!["peer_ospf".into()],
            Self::PeerBfd => return vec!["peer_bfd".into()],
            Self::PeerTunnel => return vec!["peer_tunnel".into()],
            Self::PeerIpsec => return vec!["peer_ipsec".into()],
            Self::OnInterface => return vec!["on_interface".into()],
            Self::LagMember => return vec!["lag_member".into()],
            Self::EndpointSeenOn => return vec!["endpoint_seen_on".into()],
            Self::Ospf => "ospf",
            Self::MacEntry => "mac_entry",
            Self::IpsecConnection => "ipsec_connection",
            Self::IkeSa => "ike_sa",
            Self::OspfNeighbor => "ospf_neighbor",
            Self::Isis => "isis",
            Self::Bfd => "bfd",
            Self::Lldp => "lldp",
            Self::Ndp => "ndp",
            Self::Vrrp => "vrrp",
            Self::Lacp => "lacp",
            Self::Tunnel => "tunnel",
            Self::RoutingPolicy => "routing_policy",
            Self::PrefixSet => "prefix_set",
            Self::PolicyForwarding => "policy_forwarding",
            Self::AclEntry => "acl_entry",
            Self::AclBinding => "acl_binding",
            Self::Nat => "nat",
            Self::DhcpRelay => "dhcp_relay",
            Self::Qos => "qos",
            Self::QosInterface => "qos_interface",
            Self::Pim => "pim",
            Self::Igmp => "igmp",
            Self::Mpls => "mpls",
            Self::DnsServer => "dns_server",
            Self::SyslogServer => "syslog_server",
            Self::AaaServer => "aaa_server",
            Self::Snmp => "snmp",
            Self::TelemetrySubscription => "telemetry_subscription",
            Self::PlatformComponent => "platform_component",
            Self::System => "system",
        };
        vec![format!("device_has_{table}")]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubgraphResult {
    pub nodes: Vec<Value>,
    pub edges: Vec<Value>,
    pub missing_roots: Vec<String>,
}

/// Request for `graph_neighbors`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeighborsRequest {
    pub device: String,
    #[serde(default = "default_depth_one")]
    pub depth: u8,
    #[serde(default)]
    pub relations: Vec<String>,
    #[serde(default = "default_true")]
    pub include_stale: bool,
}

fn default_depth_one() -> u8 {
    1
}

fn default_true() -> bool {
    true
}

/// Request for `graph_path`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathRequest {
    pub src: String,
    pub dst: String,
    #[serde(default = "default_max_hops")]
    pub max_hops: u8,
    #[serde(default = "default_true")]
    pub include_stale: bool,
}

fn default_max_hops() -> u8 {
    8
}

/// Request for `graph_impact`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImpactRequest {
    pub device: String,
    #[serde(default)]
    pub interface: Option<String>,
    #[serde(default = "default_true")]
    pub include_stale: bool,
}

/// Request for `locate_endpoint`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocateEndpointRequest {
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub mac: Option<String>,
    #[serde(default = "default_true")]
    pub include_stale: bool,
}

/// Maximum number of devices to auto-refresh on stale/missing traversal hits.
pub const MAX_AUTO_REFRESH_DEVICES: usize = 3;

impl SubgraphRequest {
    pub(super) fn validate(&self) -> AdapterResult<()> {
        if self.roots.is_empty()
            || self.roots.len() > 32
            || self.roots.iter().any(|r| r.trim().is_empty())
        {
            return Err(AdapterError::internal(
                "get_subgraph roots must contain 1–32 non-empty device names",
            ));
        }
        if self.depth > 8 || self.relations.is_empty() {
            return Err(AdapterError::internal(
                "get_subgraph requires depth 0–8 and non-empty relations",
            ));
        }
        Ok(())
    }
}

/// This tool communicates the host-registration requirement to the caller.
/// Native UI code owns registration and presents the appropriate flow.
pub fn require_host_registered() -> mikomai_core::port::ToolResult {
    mikomai_core::port::ToolResult {
        success: false,
        output:
            "ホスト名の登録が必要です。IPアドレスおよびFQDNを直接指定したリモート接続は行えません。"
                .into(),
    }
}
