use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ToolKind {
    SelfNetworkPing,
    SelfNetworkTraceroute,
    SelfNetworkTestConnection,
    #[serde(rename = "self_network_test_net_connection")]
    SelfNetworkTestNetConnection,
    NetworkQueryNwDb,
    QueryNwDb,
    QueryRag,
    QueryNetworkGraph,
    GetSubgraph,
    GraphNeighbors,
    GraphPath,
    GraphImpact,
    GraphRouteImpact,
    GraphCommonTransit,
    GraphVlanContinuity,
    LocateEndpoint,
    ReadFact,
    SearchFacts,
    FindIpByMac,
    FindMacByIp,
    FindInterfaceByMac,
    SelfNetworkRoute,
    NetworkGetIpInfo,
    NetworkListSerialPorts,
    NetworkSendConsoleMessage,
    NetworkPacketAnalyze,
    NetworkPacketPrepare,
    NetworkPacketSafety,
    NetworkShow,
    NetworkConfig,
    FetchConfig,
    FetchRouting,
    FetchArp,
    GetState,
    QueryState,
    DiffState,
    RequireHostRegistered,
    SelfNetworkNwdiag,
    SelfNetworkPortDiagram,
    ValidateCiscoConfig,
    GetOperationPlan,
    AskUserChoice,
    AskInterfaceChoice,
    AskIpaddressChoice,
    NetworkFtpDownload,
    NetworkFtpUpload,
    NetworkTftpDownload,
    NetworkTftpUpload,
}

impl ToolKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::SelfNetworkPing => "self_network_ping",
            Self::SelfNetworkTraceroute => "self_network_traceroute",
            Self::SelfNetworkTestConnection => "self_network_test_connection",
            Self::SelfNetworkTestNetConnection => "self_network_test_net_connection",
            Self::NetworkQueryNwDb => "network_query_nw_db",
            Self::QueryNwDb => "query_nw_db",
            Self::QueryRag => "query_rag",
            Self::QueryNetworkGraph => "query_network_graph",
            Self::GetSubgraph => "get_subgraph",
            Self::GraphNeighbors => "graph_neighbors",
            Self::GraphPath => "graph_path",
            Self::GraphImpact => "graph_impact",
            Self::GraphRouteImpact => "graph_route_impact",
            Self::GraphCommonTransit => "graph_common_transit",
            Self::GraphVlanContinuity => "graph_vlan_continuity",
            Self::LocateEndpoint => "locate_endpoint",
            Self::ReadFact => "read_fact",
            Self::SearchFacts => "search_facts",
            Self::FindIpByMac => "find_ip_by_mac",
            Self::FindMacByIp => "find_mac_by_ip",
            Self::FindInterfaceByMac => "find_interface_by_mac",
            Self::SelfNetworkRoute => "self_network_route",
            Self::NetworkGetIpInfo => "network_get_ip_info",
            Self::NetworkListSerialPorts => "network_list_serial_ports",
            Self::NetworkSendConsoleMessage => "network_send_console_message",
            Self::NetworkPacketAnalyze => "network_packet_analyze",
            Self::NetworkPacketPrepare => "network_packet_prepare",
            Self::NetworkPacketSafety => "network_packet_safety",
            Self::NetworkShow => "network_show",
            Self::NetworkConfig => "network_config",
            Self::FetchConfig => "fetch_config",
            Self::FetchRouting => "fetch_routing",
            Self::FetchArp => "fetch_arp",
            Self::GetState => "get_state",
            Self::QueryState => "query_state",
            Self::DiffState => "diff_state",
            Self::RequireHostRegistered => "require_host_registered",
            Self::SelfNetworkNwdiag => "self_network_nwdiag",
            Self::SelfNetworkPortDiagram => "self_network_port_diagram",
            Self::ValidateCiscoConfig => "validate_cisco_config",
            Self::GetOperationPlan => "get_operation_plan",
            Self::AskUserChoice => "ask_user_choice",
            Self::AskInterfaceChoice => "ask_interface_choice",
            Self::AskIpaddressChoice => "ask_ipaddress_choice",
            Self::NetworkFtpDownload => "network_ftp_download",
            Self::NetworkFtpUpload => "network_ftp_upload",
            Self::NetworkTftpDownload => "network_tftp_download",
            Self::NetworkTftpUpload => "network_tftp_upload",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::SelfNetworkPing => "Ping",
            Self::SelfNetworkTraceroute => "Traceroute",
            Self::SelfNetworkTestConnection | Self::SelfNetworkTestNetConnection => {
                "Test Connection"
            }
            Self::NetworkQueryNwDb | Self::QueryNwDb | Self::QueryRag => "NWDB検索",
            Self::QueryNetworkGraph => "ネットワークグラフ検索",
            Self::GetSubgraph => "部分グラフ取得",
            Self::GraphNeighbors => "隣接機器探索",
            Self::GraphPath => "経路探索",
            Self::GraphImpact => "影響範囲分析",
            Self::GraphRouteImpact => "経路消失影響分析",
            Self::GraphCommonTransit => "共通経由機器分析",
            Self::GraphVlanContinuity => "VLAN連続性検証",
            Self::LocateEndpoint => "端末位置特定",
            Self::ReadFact => "Fact詳細参照",
            Self::SearchFacts => "Factカード検索",
            Self::FindIpByMac => "MACからIP検索",
            Self::FindMacByIp => "IPからMAC検索",
            Self::FindInterfaceByMac => "MACからポート検索",
            Self::SelfNetworkRoute => "Route Table",
            Self::NetworkGetIpInfo => "IP Info",
            Self::NetworkListSerialPorts => "Serial Ports",
            Self::NetworkSendConsoleMessage => "Console Message",
            Self::NetworkPacketAnalyze => "Packet Analysis",
            Self::NetworkPacketPrepare => "DHCP Packet Preview",
            Self::NetworkPacketSafety => "Packet Safety Worker",
            Self::NetworkShow => "Show Command",
            Self::NetworkConfig => "Config Command",
            Self::FetchConfig => "Fetch Config",
            Self::FetchRouting => "Fetch Routing",
            Self::FetchArp => "Fetch ARP",
            Self::GetState => "State取得",
            Self::QueryState => "保存済みState検索",
            Self::DiffState => "State差分",
            Self::RequireHostRegistered => "ホスト登録要求",
            Self::SelfNetworkNwdiag => "ネットワーク図生成",
            Self::SelfNetworkPortDiagram => "ポート収容図生成",
            Self::ValidateCiscoConfig => "Cisco設定検証",
            Self::GetOperationPlan => "変更計画照会",
            Self::AskUserChoice => "ユーザ選択",
            Self::AskInterfaceChoice => "インターフェース選択",
            Self::AskIpaddressChoice => "IPアドレス選択",
            Self::NetworkFtpDownload => "FTPダウンロード",
            Self::NetworkFtpUpload => "FTPアップロード",
            Self::NetworkTftpDownload => "TFTPダウンロード",
            Self::NetworkTftpUpload => "TFTPアップロード",
        }
    }

    pub fn is_device_target_tool(&self) -> bool {
        matches!(
            self,
            Self::GetState | Self::FetchConfig | Self::FetchRouting | Self::FetchArp
        )
    }

    /// Tools in this set may inspect the local system or network devices but
    /// must not change a device, transfer destination, or serial-console state.
    pub fn is_read_only(&self) -> bool {
        matches!(
            self,
            Self::SelfNetworkPing
                | Self::SelfNetworkTraceroute
                | Self::SelfNetworkTestConnection
                | Self::SelfNetworkTestNetConnection
                | Self::NetworkQueryNwDb
                | Self::QueryNwDb
                | Self::QueryRag
                | Self::QueryState
                | Self::DiffState
                | Self::QueryNetworkGraph
                | Self::GetSubgraph
                | Self::GraphNeighbors
                | Self::GraphPath
                | Self::GraphImpact
                | Self::GraphRouteImpact
                | Self::GraphCommonTransit
                | Self::GraphVlanContinuity
                | Self::LocateEndpoint
                | Self::ReadFact
                | Self::SearchFacts
                | Self::FindIpByMac
                | Self::FindMacByIp
                | Self::FindInterfaceByMac
                | Self::SelfNetworkRoute
                | Self::NetworkGetIpInfo
                | Self::NetworkListSerialPorts
                | Self::NetworkPacketAnalyze
                | Self::NetworkPacketPrepare
                | Self::NetworkPacketSafety
                | Self::NetworkShow
                | Self::GetState
                | Self::FetchConfig
                | Self::FetchRouting
                | Self::FetchArp
                | Self::RequireHostRegistered
                | Self::SelfNetworkNwdiag
                | Self::SelfNetworkPortDiagram
                | Self::ValidateCiscoConfig
                | Self::AskUserChoice
                | Self::AskInterfaceChoice
                | Self::AskIpaddressChoice
        )
    }
}

impl std::str::FromStr for ToolKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "self_network_ping" => Ok(Self::SelfNetworkPing),
            "self_network_traceroute" => Ok(Self::SelfNetworkTraceroute),
            "self_network_test_connection" => Ok(Self::SelfNetworkTestConnection),
            "self_network_test_net_connection" => Ok(Self::SelfNetworkTestNetConnection),
            "network_query_nw_db" => Ok(Self::NetworkQueryNwDb),
            "query_nw_db" => Ok(Self::QueryNwDb),
            "query_rag" => Ok(Self::QueryRag),
            "query_network_graph" => Ok(Self::QueryNetworkGraph),
            "get_subgraph" => Ok(Self::GetSubgraph),
            "graph_neighbors" => Ok(Self::GraphNeighbors),
            "graph_path" => Ok(Self::GraphPath),
            "graph_impact" => Ok(Self::GraphImpact),
            "graph_route_impact" => Ok(Self::GraphRouteImpact),
            "graph_common_transit" => Ok(Self::GraphCommonTransit),
            "graph_vlan_continuity" => Ok(Self::GraphVlanContinuity),
            "locate_endpoint" => Ok(Self::LocateEndpoint),
            "read_fact" => Ok(Self::ReadFact),
            "search_facts" => Ok(Self::SearchFacts),
            "find_ip_by_mac" => Ok(Self::FindIpByMac),
            "find_mac_by_ip" => Ok(Self::FindMacByIp),
            "find_interface_by_mac" => Ok(Self::FindInterfaceByMac),
            "self_network_route" => Ok(Self::SelfNetworkRoute),
            "network_get_ip_info" => Ok(Self::NetworkGetIpInfo),
            "network_list_serial_ports" => Ok(Self::NetworkListSerialPorts),
            "network_send_console_message" => Ok(Self::NetworkSendConsoleMessage),
            "network_packet_analyze" => Ok(Self::NetworkPacketAnalyze),
            "network_packet_prepare" => Ok(Self::NetworkPacketPrepare),
            "network_packet_safety" => Ok(Self::NetworkPacketSafety),
            "network_show" => Ok(Self::NetworkShow),
            "network_config" => Ok(Self::NetworkConfig),
            "fetch_config" => Ok(Self::FetchConfig),
            "fetch_routing" => Ok(Self::FetchRouting),
            "fetch_arp" => Ok(Self::FetchArp),
            "get_state" => Ok(Self::GetState),
            "query_state" => Ok(Self::QueryState),
            "diff_state" => Ok(Self::DiffState),
            "require_host_registered" => Ok(Self::RequireHostRegistered),
            "self_network_nwdiag" => Ok(Self::SelfNetworkNwdiag),
            "self_network_port_diagram" => Ok(Self::SelfNetworkPortDiagram),
            "validate_cisco_config" => Ok(Self::ValidateCiscoConfig),
            "get_operation_plan" => Ok(Self::GetOperationPlan),
            "ask_user_choice" => Ok(Self::AskUserChoice),
            "ask_interface_choice" => Ok(Self::AskInterfaceChoice),
            "ask_ipaddress_choice" => Ok(Self::AskIpaddressChoice),
            "network_ftp_download" => Ok(Self::NetworkFtpDownload),
            "network_ftp_upload" => Ok(Self::NetworkFtpUpload),
            "network_tftp_download" => Ok(Self::NetworkTftpDownload),
            "network_tftp_upload" => Ok(Self::NetworkTftpUpload),
            _ => Err(format!("Unknown tool: {}", s)),
        }
    }
}

impl std::fmt::Display for ToolKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
