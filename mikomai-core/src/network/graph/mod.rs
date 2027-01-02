//! Pure, I/O-free multi-layer network graph model and reachability analysis engines.
//!
//! Covers all five core operational questions:
//! - UC1 (`impact`): Cascading port-shutdown / device failure impact analysis
//! - UC2 (`endpoint`): IP/MAC endpoint switch and edge-port localization
//! - UC3 (`route_impact`): Route disappearance what-if (LPM blackhole vs fallback)
//! - UC4 (`common_transit`): Common transit device / bottleneck identification
//! - UC5 (`vlan_continuity`): L2 VLAN continuity and island detection

pub mod builder;
pub mod common_transit;
pub mod endpoint;
pub mod impact;
pub mod model;
pub mod prefix;
pub mod route_impact;
pub mod traversal;
pub mod vlan_continuity;

pub use builder::NetworkGraph;
pub use common_transit::{
    CommonTransitRequest, CommonTransitResult, FlowSpec, ResolvedFlowPath, TransitCandidate,
};
pub use endpoint::{ArpHitView, EndpointSightingView, LocateEndpointRequest, LocateEndpointResult};
pub use impact::{
    evaluate_operation_impact, AffectedEndpoint, ImpactRequest, ImpactResult, ImpactSeverity,
    ImpactSummary, LagImpact, LostPeer, RouteImpactEntry, VrrpFailoverInfo,
};
pub use model::{
    AnalysisEnvelope, ArpNdpEntry, Certainty, Citation, DeviceNode, EdgeConfidence, EdgeKind,
    GraphEdge, InterfaceKind, InterfaceNode, LagGroup, LagMember, LinkStatus, MacSighting,
    MissingResource, NetworkGraphSnapshot, PortRef, RouteEntry, SwitchportConfig, SwitchportMode,
    UnresolvedPeer, UnresolvedPeerRef, VlanDefinition, VlanSet, VrrpGroup, VrrpState,
    DEFAULT_GRAPH_TTL_MINUTES, DEFAULT_MAX_AUTO_REFRESH_DEVICES,
};
pub use prefix::{normalize_mac, parse_ip_strip_prefix, IpPrefix};
pub use route_impact::{RouteImpactRequest, RouteImpactResult, RouteScopeOutcome};
pub use traversal::{
    EdgeView, NeighborEntry, NeighborsRequest, NeighborsResult, PathHop, PathRequest, PathResult,
};
pub use vlan_continuity::{
    VlanBreak, VlanBreakReason, VlanContinuityRequest, VlanContinuityResult,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    fn dev(name: &str, fresh: bool) -> DeviceNode {
        DeviceNode {
            id: name.to_string(),
            name: name.to_string(),
            vendor: Some("cisco_ios".to_string()),
            observation_id: Some(format!("obs-{name}")),
            observed_at: Some("2027-01-02T00:00:00Z".to_string()),
            fresh,
            age_minutes: Some(if fresh { 1 } else { 120 }),
        }
    }

    fn iface(device: &str, name: &str, status: LinkStatus) -> InterfaceNode {
        InterfaceNode {
            device: device.to_string(),
            name: name.to_string(),
            kind: InterfaceKind::infer_from_name(name),
            status,
            vrf: "default".to_string(),
            ipv4_addrs: Vec::new(),
            ipv6_addrs: Vec::new(),
            vlan_id: None,
            switchport: None,
            lag_parent: None,
            observation_id: None,
            observed_at: Some("2027-01-02T00:00:00Z".to_string()),
            fresh: true,
        }
    }

    fn lldp_edge(d1: &str, i1: &str, d2: &str, i2: &str) -> GraphEdge {
        GraphEdge {
            key: format!("lldp:{d1}:{i1}:{d2}:{i2}"),
            kind: EdgeKind::LldpLink,
            from: PortRef::with_interface(d1, i1),
            to: PortRef::with_interface(d2, i2),
            confidence: EdgeConfidence::ObservedLldp,
            subnet: None,
            observation_id: Some(format!("obs-{d1}")),
            observed_at: Some("2027-01-02T00:00:00Z".to_string()),
            fresh: true,
        }
    }

    #[test]
    fn ip_prefix_parse_and_lpm() {
        let p24 = IpPrefix::parse_cidr("192.0.2.10/24").unwrap();
        assert_eq!(p24.to_string(), "192.0.2.0/24");
        assert!(p24.contains_ip(IpAddr::V4(Ipv4Addr::new(192, 0, 2, 55))));
        assert!(!p24.contains_ip(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 1))));

        let v6 = IpPrefix::parse_cidr("2001:db8:1::5/48").unwrap();
        assert_eq!(v6.to_string(), "2001:db8:1::/48");
        assert!(v6.contains_ip("2001:db8:1::abcd".parse().unwrap()));
        assert!(!v6.contains_ip("2001:db8:2::1".parse().unwrap()));

        let set = VlanSet::parse_spec("1,10-12,100");
        assert!(set.contains(10));
        assert!(set.contains(11));
        assert!(!set.contains(13));
        assert_eq!(set.to_range_string(), "1,10-12,100");
    }

    #[test]
    fn uc1_port_shutdown_lag_degraded_vs_down_and_vrrp() {
        let mut snap = NetworkGraphSnapshot::default();
        snap.devices.push(dev("CORE1", true));
        snap.devices.push(dev("CORE2", true));
        snap.devices.push(dev("SW1", true));

        snap.lags.push(LagGroup {
            device: "CORE1".to_string(),
            aggregate_interface: "Port-channel1".to_string(),
            members: vec![
                LagMember {
                    member_interface: "Gi0/1".to_string(),
                    active: true,
                    synchronization: Some("IN_SYNC".to_string()),
                    collecting: Some(true),
                    distributing: Some(true),
                },
                LagMember {
                    member_interface: "Gi0/2".to_string(),
                    active: true,
                    synchronization: Some("IN_SYNC".to_string()),
                    collecting: Some(true),
                    distributing: Some(true),
                },
            ],
            min_links: Some(1),
            observation_id: None,
            observed_at: None,
            fresh: true,
        });

        snap.edges.push(lldp_edge("CORE1", "Gi0/1", "SW1", "Gi0/1"));
        snap.edges.push(lldp_edge("CORE1", "Gi0/2", "SW1", "Gi0/2"));
        snap.edges.push(lldp_edge("CORE2", "Gi0/1", "SW1", "Gi0/3"));

        // VRRP group on CORE1 backed up by CORE2.
        snap.vrrp_groups.push(VrrpGroup {
            device: "CORE1".to_string(),
            vrf: "default".to_string(),
            interface: "Gi0/1".to_string(),
            vrid: 10,
            virtual_ips: vec!["192.0.2.1".parse().unwrap()],
            state: VrrpState::Master,
            priority: Some(120),
            master_address: Some("192.0.2.2".parse().unwrap()),
            observation_id: None,
            observed_at: None,
            fresh: true,
        });
        snap.vrrp_groups.push(VrrpGroup {
            device: "CORE2".to_string(),
            vrf: "default".to_string(),
            interface: "Gi0/1".to_string(),
            vrid: 10,
            virtual_ips: vec!["192.0.2.1".parse().unwrap()],
            state: VrrpState::Backup,
            priority: Some(100),
            master_address: Some("192.0.2.2".parse().unwrap()),
            observation_id: None,
            observed_at: None,
            fresh: true,
        });

        let g = NetworkGraph::from_snapshot(snap);
        let res = g.analyze_impact(&ImpactRequest {
            device: "CORE1".to_string(),
            interface: Some("Gi0/1".to_string()),
            include_stale: false,
        });
        assert!(res.result.found);
        assert_eq!(res.result.severity, ImpactSeverity::Degraded);
        assert!(!res.result.is_single_point_of_failure);
        let lag = res.result.lag_impact.unwrap();
        assert_eq!(lag.active_before, 2);
        assert_eq!(lag.active_after, 1);
        assert!(!lag.aggregate_down);
        assert_eq!(res.result.vrrp_failover.len(), 1);
        assert!(res.result.vrrp_failover[0].failover_available);
        assert_eq!(res.result.vrrp_failover[0].backup_devices, vec!["CORE2"]);
    }

    #[test]
    fn uc2_locate_endpoint_excludes_uplinks_and_traces_path() {
        let mut snap = NetworkGraphSnapshot::default();
        snap.devices.push(dev("GW1", true));
        snap.devices.push(dev("SW1", true));
        snap.edges.push(lldp_edge("GW1", "Gi0/1", "SW1", "Gi0/24"));

        snap.arp_ndp.push(ArpNdpEntry {
            device: "GW1".to_string(),
            vrf: "default".to_string(),
            ip: "198.51.100.42".parse().unwrap(),
            mac: "00:00:5E:00:53:42".to_string(),
            interface: Some("Vlan10".to_string()),
            source_kind: "arp".to_string(),
            observation_id: Some("obs-arp".to_string()),
            observed_at: Some("2027-01-02T00:00:00Z".to_string()),
            fresh: true,
            age_minutes: Some(1),
        });
        // Uplink sighting on SW1 Gi0/24 must be excluded from edge_ports.
        snap.mac_entries.push(MacSighting {
            device: "SW1".to_string(),
            vrf: "default".to_string(),
            mac: "00:00:5e:00:53:42".to_string(),
            vlan_id: Some(10),
            interface: "Gi0/24".to_string(),
            entry_type: Some("dynamic".to_string()),
            observation_id: Some("obs-mac".to_string()),
            observed_at: Some("2027-01-02T00:00:00Z".to_string()),
            fresh: true,
            age_minutes: Some(1),
        });
        snap.mac_entries.push(MacSighting {
            device: "SW1".to_string(),
            vrf: "default".to_string(),
            mac: "00:00:5e:00:53:42".to_string(),
            vlan_id: Some(10),
            interface: "Gi0/5".to_string(),
            entry_type: Some("dynamic".to_string()),
            observation_id: Some("obs-mac".to_string()),
            observed_at: Some("2027-01-02T00:00:00Z".to_string()),
            fresh: true,
            age_minutes: Some(1),
        });

        let g = NetworkGraph::from_snapshot(snap);
        let res = g.locate_endpoint(&LocateEndpointRequest {
            ip: Some("198.51.100.42".to_string()),
            mac: None,
            vrf: None,
            include_stale: false,
        });
        assert!(res.result.found);
        assert_eq!(res.certainty, Certainty::Confirmed);
        assert_eq!(res.result.edge_ports.len(), 1);
        assert_eq!(res.result.edge_ports[0].device_name, "SW1");
        assert_eq!(res.result.edge_ports[0].interface, "Gi0/5");
        assert_eq!(res.result.l2_trace, vec!["GW1", "SW1"]);
    }

    #[test]
    fn uc3_route_impact_distinguishes_fallback_and_blackhole() {
        let mut snap = NetworkGraphSnapshot::default();
        snap.devices.push(dev("R1", true));
        snap.devices.push(dev("R2", true));

        // R1 has a /24 with default route fallback.
        snap.routes.push(RouteEntry {
            device: "R1".to_string(),
            vrf: "default".to_string(),
            prefix: IpPrefix::parse_cidr("203.0.113.0/24").unwrap(),
            next_hop_ip: Some("192.0.2.2".parse().unwrap()),
            out_interface: Some("Gi0/0".to_string()),
            protocol: "ospf".to_string(),
            metric: Some(10),
            admin_distance: Some(110),
            active: true,
            is_blackhole: false,
            observation_id: None,
            observed_at: None,
            fresh: true,
        });
        snap.routes.push(RouteEntry {
            device: "R1".to_string(),
            vrf: "default".to_string(),
            prefix: IpPrefix::parse_cidr("0.0.0.0/0").unwrap(),
            next_hop_ip: Some("198.51.100.1".parse().unwrap()),
            out_interface: Some("Gi0/1".to_string()),
            protocol: "static".to_string(),
            metric: Some(1),
            admin_distance: Some(1),
            active: true,
            is_blackhole: false,
            observation_id: None,
            observed_at: None,
            fresh: true,
        });
        // R2 only has /24 -> removing it produces a blackhole.
        snap.routes.push(RouteEntry {
            device: "R2".to_string(),
            vrf: "default".to_string(),
            prefix: IpPrefix::parse_cidr("203.0.113.0/24").unwrap(),
            next_hop_ip: Some("192.0.2.3".parse().unwrap()),
            out_interface: Some("Gi0/0".to_string()),
            protocol: "static".to_string(),
            metric: Some(1),
            admin_distance: Some(1),
            active: true,
            is_blackhole: false,
            observation_id: None,
            observed_at: None,
            fresh: true,
        });

        let g = NetworkGraph::from_snapshot(snap);
        let res = g.analyze_route_impact(&RouteImpactRequest {
            prefix: "203.0.113.0/24".to_string(),
            device: None,
            vrf: None,
            next_hop: None,
            include_stale: false,
        });
        assert_eq!(res.result.removed_count, 2);
        assert_eq!(res.result.fallback_scopes.len(), 1);
        assert_eq!(res.result.fallback_scopes[0].device, "R1");
        assert_eq!(
            res.result.fallback_scopes[0].fallback_prefix.as_deref(),
            Some("0.0.0.0/0")
        );
        assert_eq!(res.result.blackholed_scopes.len(), 1);
        assert_eq!(res.result.blackholed_scopes[0].device, "R2");
    }

    #[test]
    fn uc4_common_transit_finds_dominator_device() {
        let mut snap = NetworkGraphSnapshot::default();
        for name in ["A1", "A2", "CORE", "DST1", "DST2"] {
            snap.devices.push(dev(name, true));
        }
        snap.edges.push(lldp_edge("A1", "Gi0/1", "CORE", "Gi0/1"));
        snap.edges.push(lldp_edge("A2", "Gi0/1", "CORE", "Gi0/2"));
        snap.edges.push(lldp_edge("CORE", "Gi0/3", "DST1", "Gi0/1"));
        snap.edges.push(lldp_edge("CORE", "Gi0/4", "DST2", "Gi0/1"));

        let g = NetworkGraph::from_snapshot(snap);
        let res = g.analyze_common_transit(&CommonTransitRequest {
            flows: vec![
                FlowSpec {
                    src: "A1".to_string(),
                    dst: "DST1".to_string(),
                    vrf: None,
                },
                FlowSpec {
                    src: "A2".to_string(),
                    dst: "DST2".to_string(),
                    vrf: None,
                },
            ],
            targets: Vec::new(),
            anchor_src: None,
            include_stale: false,
        });
        assert_eq!(res.result.total_flows, 2);
        assert_eq!(res.result.dominators.len(), 1);
        assert_eq!(res.result.dominators[0].device, "CORE");
        assert!((res.result.dominators[0].ratio - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn uc5_vlan_continuity_detects_missing_trunk_vlan_and_islands() {
        let mut snap = NetworkGraphSnapshot::default();
        for name in ["SW1", "SW2", "SW3"] {
            snap.devices.push(dev(name, true));
            snap.vlans.push(VlanDefinition {
                device: name.to_string(),
                vlan_id: 20,
                name: Some("SERVERS".to_string()),
                status: LinkStatus::Up,
                observation_id: None,
                observed_at: None,
                fresh: true,
            });
        }

        let mut sw1_p = iface("SW1", "Gi0/24", LinkStatus::Up);
        sw1_p.switchport = Some(SwitchportConfig {
            mode: SwitchportMode::Trunk,
            access_vlan: None,
            native_vlan: Some(1),
            trunk_allowed_vlans: Some(VlanSet::parse_spec("1,10,20")),
        });
        let mut sw2_p1 = iface("SW2", "Gi0/1", LinkStatus::Up);
        sw2_p1.switchport = Some(SwitchportConfig {
            mode: SwitchportMode::Trunk,
            access_vlan: None,
            native_vlan: Some(1),
            trunk_allowed_vlans: Some(VlanSet::parse_spec("1,10,20")),
        });
        let mut sw2_p2 = iface("SW2", "Gi0/2", LinkStatus::Up);
        sw2_p2.switchport = Some(SwitchportConfig {
            mode: SwitchportMode::Trunk,
            access_vlan: None,
            native_vlan: Some(1),
            // Missing VLAN 20!
            trunk_allowed_vlans: Some(VlanSet::parse_spec("1,10")),
        });
        let mut sw3_p = iface("SW3", "Gi0/1", LinkStatus::Up);
        sw3_p.switchport = Some(SwitchportConfig {
            mode: SwitchportMode::Trunk,
            access_vlan: None,
            native_vlan: Some(1),
            trunk_allowed_vlans: Some(VlanSet::parse_spec("1,10,20")),
        });
        snap.interfaces.extend([sw1_p, sw2_p1, sw2_p2, sw3_p]);
        snap.edges.push(lldp_edge("SW1", "Gi0/24", "SW2", "Gi0/1"));
        snap.edges.push(lldp_edge("SW2", "Gi0/2", "SW3", "Gi0/1"));

        let g = NetworkGraph::from_snapshot(snap);
        let res = g.analyze_vlan_continuity(&VlanContinuityRequest {
            vlan_id: 20,
            devices: Vec::new(),
            src_device: Some("SW1".to_string()),
            dst_device: Some("SW3".to_string()),
            include_stale: false,
        });
        assert!(!res.result.is_continuous);
        assert_eq!(res.result.src_dst_reachable, Some(false));
        assert_eq!(res.result.islands.len(), 2);
        assert_eq!(res.result.breaks.len(), 1);
        assert_eq!(
            res.result.breaks[0].reason,
            VlanBreakReason::TrunkVlanNotAllowed
        );
    }

    #[test]
    fn uc1_single_gateway_lan_shutdown_reports_subnets_routes_and_missing_layers() {
        let mut snap = NetworkGraphSnapshot::default();
        snap.devices.push(dev("GW1", true));
        let mut lan1 = iface("GW1", "LAN1", LinkStatus::Up);
        lan1.ipv4_addrs
            .push(IpPrefix::parse_cidr("192.0.2.1/24").unwrap());
        snap.interfaces.push(lan1);
        // Route without explicit out_interface (e.g. Yamaha/Fitelnet style connected route).
        snap.routes.push(RouteEntry {
            device: "GW1".to_string(),
            vrf: "default".to_string(),
            prefix: IpPrefix::parse_cidr("192.0.2.0/24").unwrap(),
            next_hop_ip: None,
            out_interface: None,
            protocol: "connected".to_string(),
            metric: None,
            admin_distance: None,
            active: true,
            is_blackhole: false,
            observation_id: None,
            observed_at: None,
            fresh: true,
        });

        // Default route must NOT be treated as a valid fallback for a downed connected LAN subnet.
        snap.routes.push(RouteEntry {
            device: "GW1".to_string(),
            vrf: "default".to_string(),
            prefix: IpPrefix::parse_cidr("0.0.0.0/0").unwrap(),
            next_hop_ip: Some("198.51.100.1".parse().unwrap()),
            out_interface: Some("WAN1".to_string()),
            protocol: "static".to_string(),
            metric: None,
            admin_distance: None,
            active: true,
            is_blackhole: false,
            observation_id: None,
            observed_at: None,
            fresh: true,
        });

        let g = NetworkGraph::from_snapshot(snap);
        let res = g.analyze_impact(&ImpactRequest {
            device: "GW1".to_string(),
            interface: Some("lan1".to_string()), // case-insensitive match
            include_stale: true,
        });
        assert!(res.result.found);
        assert_eq!(res.result.severity, ImpactSeverity::Outage);
        assert_eq!(res.result.affected_subnets, vec!["192.0.2.0/24"]);
        assert_eq!(res.result.invalidated_routes.len(), 1);
        assert!(res.result.invalidated_routes[0].blackholed);
        assert_eq!(res.result.invalidated_routes[0].fallback_prefix, None);
        assert_eq!(res.certainty, Certainty::Unknown);
        assert!(res.missing_resources.iter().any(|m| m.resource == "arp"));
        assert!(res
            .missing_resources
            .iter()
            .any(|m| m.resource == "mac_entry"));
        assert!(res.missing_resources.iter().any(|m| m.resource == "lldp"));
    }
}
