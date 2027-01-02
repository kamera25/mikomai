//! Direct projection from `mikomai_core::network::graph::NetworkGraph` into
//! `TopologyGraph` for deterministic SVG rendering without intermediate `nwdiag` DSL scraping.

use crate::{
    NetworkMembership, PeerLink, TopologyGraph, TopologyNetwork, TopologyNode,
};
use mikomai_core::error::CoreResult;
use mikomai_core::network::graph::{EdgeKind, NetworkGraph};
use std::collections::{BTreeMap, BTreeSet};

/// Project a typed multi-layer `NetworkGraph` directly into a `TopologyGraph`.
///
/// - Devices become nodes (preserving vendor hints for node icons).
/// - Connected IPv4/IPv6 subnets become `TopologyNetwork` segments with member IPs.
/// - L2/L3 peer edges become `PeerLink` connections (deduplicated symmetrically).
/// - Non-uplink MAC/ARP endpoints are optionally surfaced as client leaf nodes on the
///   matching subnet or edge switchport.
pub fn topology_from_network_graph(net: &NetworkGraph, title: Option<String>) -> TopologyGraph {
    let mut graph = TopologyGraph {
        title,
        ..Default::default()
    };

    for dev in net.devices() {
        let shape = dev.vendor.as_deref().map(|v| {
            let l = v.to_ascii_lowercase();
            if l.contains("switch") || l.contains("swx") || l.contains("alaxala") {
                "switch".to_owned()
            } else if l.contains("forti") || l.contains("palo") || l.contains("firewall") {
                "firewall".to_owned()
            } else {
                "router".to_owned()
            }
        });
        graph.nodes.insert(
            dev.name.clone(),
            TopologyNode {
                id: dev.name.clone(),
                label: Some(dev.name.clone()),
                address: None,
                shape,
                color: None,
            },
        );
    }

    // Group connected interfaces by subnet CIDR.
    let mut subnet_members: BTreeMap<String, Vec<NetworkMembership>> = BTreeMap::new();
    let mut seen_member: BTreeSet<(String, String)> = BTreeSet::new();
    for iface in net.interfaces() {
        for pfx in iface.ipv4_addrs.iter().chain(iface.ipv6_addrs.iter()) {
            // Skip exact host loopbacks /32 or /128 from shared broadcast segments.
            if (pfx.is_v4() && pfx.prefix_len() >= 32) || (pfx.is_v6() && pfx.prefix_len() >= 128)
            {
                continue;
            }
            let net_id = pfx.to_string();
            let member_key = (net_id.clone(), iface.device.clone());
            let ip_label = format!("{} ({})", iface.name, pfx);
            if seen_member.insert(member_key) {
                graph.ensure_node(&iface.device);
                subnet_members
                    .entry(net_id)
                    .or_default()
                    .push(NetworkMembership {
                        node_id: iface.device.clone(),
                        address: Some(ip_label),
                        description: None,
                    });
            }
        }
    }

    for (subnet, members) in subnet_members {
        graph.networks.push(TopologyNetwork {
            id: subnet.clone(),
            label: Some(subnet.clone()),
            address: Some(subnet),
            color: None,
            members,
        });
    }

    // Project inter-device peer edges symmetrically (avoid duplicate A--B / B--A lines).
    let mut seen_edges: BTreeSet<(String, String, &'static str)> = BTreeSet::new();
    for edge in net.edges() {
        if edge.from.device == edge.to.device {
            continue;
        }
        let kind_label: &'static str = match edge.kind {
            EdgeKind::LldpLink => "LLDP",
            EdgeKind::LagMember => "LAG",
            EdgeKind::L3Adjacent => "L3",
            EdgeKind::BgpPeer => "BGP",
            EdgeKind::OspfNeighbor => "OSPF",
            EdgeKind::BfdSession => "BFD",
            EdgeKind::TunnelPeer => "Tunnel",
            EdgeKind::IpsecPeer => "IPsec",
        };
        let (a, b) = if edge.from.device <= edge.to.device {
            (edge.from.device.clone(), edge.to.device.clone())
        } else {
            (edge.to.device.clone(), edge.from.device.clone())
        };
        if seen_edges.insert((a.clone(), b.clone(), kind_label)) {
            graph.ensure_node(&a);
            graph.ensure_node(&b);
            graph.peers.push(PeerLink {
                from: a,
                to: b,
                label: Some(kind_label.to_owned()),
            });
        }
    }

    // Attach observed non-uplink MAC/ARP endpoints (bounded to keep diagrams legible).
    const MAX_ENDPOINT_NODES: usize = 24;
    let mut added_endpoints = 0usize;
    let mut seen_macs: BTreeSet<String> = BTreeSet::new();
    for mac in net.mac_entries() {
        if added_endpoints >= MAX_ENDPOINT_NODES {
            break;
        }
        if !mac.fresh || net.is_uplink_port(&mac.device, &mac.interface) {
            continue;
        }
        if !seen_macs.insert(mac.mac.clone()) {
            continue;
        }
        let ip_hint = net
            .arp_ndp()
            .iter()
            .find(|a| a.fresh && a.mac == mac.mac)
            .map(|a| a.ip.to_string());
        let node_id = ip_hint.clone().unwrap_or_else(|| mac.mac.clone());
        let label = match ip_hint {
            Some(ip) => format!("{ip}\n{}", mac.mac),
            None => mac.mac.clone(),
        };
        graph.nodes.entry(node_id.clone()).or_insert_with(|| TopologyNode {
            id: node_id.clone(),
            label: Some(label),
            address: Some(mac.mac.clone()),
            shape: Some("client".to_owned()),
            color: None,
        });
        graph.peers.push(PeerLink {
            from: mac.device.clone(),
            to: node_id,
            label: Some(mac.interface.clone()),
        });
        added_endpoints += 1;
    }

    graph
}

/// Convenience helper projecting a `NetworkGraph` and rendering it straight to SVG.
pub fn render_network_graph_svg(net: &NetworkGraph, title: Option<String>) -> CoreResult<String> {
    let topology = topology_from_network_graph(net, title);
    crate::render_graph_svg(&topology)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mikomai_core::network::graph::{
        ArpNdpEntry, DeviceNode, EdgeConfidence, EdgeKind, GraphEdge, InterfaceKind, InterfaceNode,
        IpPrefix, LinkStatus, MacSighting, NetworkGraphSnapshot, PortRef,
    };

    #[test]
    fn projects_network_graph_with_uplink_exclusion_to_valid_svg() {
        let mut snap = NetworkGraphSnapshot::default();
        for (id, vendor) in [("gw01", "Yamaha"), ("sw01", "Cisco Switch")] {
            snap.devices.push(DeviceNode {
                id: id.into(),
                name: id.into(),
                vendor: Some(vendor.into()),
                observation_id: Some("obs-1".into()),
                observed_at: Some("2027-01-01T00:00:00Z".into()),
                fresh: true,
                age_minutes: Some(0),
            });
        }
        snap.interfaces.push(InterfaceNode {
            device: "gw01".into(),
            name: "lan1".into(),
            kind: InterfaceKind::Physical,
            status: LinkStatus::Up,
            vrf: "default".into(),
            ipv4_addrs: vec![IpPrefix::parse_loose("192.0.2.1/24").unwrap()],
            ipv6_addrs: vec![IpPrefix::parse_loose("2001:db8::1/64").unwrap()],
            vlan_id: None,
            switchport: None,
            lag_parent: None,
            observation_id: Some("obs-1".into()),
            observed_at: Some("2027-01-01T00:00:00Z".into()),
            fresh: true,
        });
        snap.edges.push(GraphEdge {
            key: "gw01:lan1--sw01:Gi1/0/1".into(),
            kind: EdgeKind::LldpLink,
            from: PortRef::with_interface("gw01", "lan1"),
            to: PortRef::with_interface("sw01", "Gi1/0/1"),
            confidence: EdgeConfidence::ObservedLldp,
            subnet: None,
            observation_id: Some("obs-1".into()),
            observed_at: Some("2027-01-01T00:00:00Z".into()),
            fresh: true,
        });
        // Uplink sighting must be excluded; access sighting must be attached as client.
        snap.mac_entries.push(MacSighting {
            device: "sw01".into(),
            vrf: "default".into(),
            interface: "Gi1/0/1".into(),
            mac: "00:00:5e:00:53:01".into(),
            vlan_id: Some(10),
            entry_type: Some("dynamic".into()),
            observation_id: Some("obs-1".into()),
            observed_at: Some("2027-01-01T00:00:00Z".into()),
            fresh: true,
            age_minutes: Some(0),
        });
        snap.mac_entries.push(MacSighting {
            device: "sw01".into(),
            vrf: "default".into(),
            interface: "Gi1/0/10".into(),
            mac: "00:00:5e:00:53:02".into(),
            vlan_id: Some(10),
            entry_type: Some("dynamic".into()),
            observation_id: Some("obs-1".into()),
            observed_at: Some("2027-01-01T00:00:00Z".into()),
            fresh: true,
            age_minutes: Some(0),
        });
        snap.arp_ndp.push(ArpNdpEntry {
            device: "gw01".into(),
            vrf: "default".into(),
            ip: "192.0.2.50".parse().unwrap(),
            mac: "00:00:5e:00:53:02".into(),
            interface: Some("lan1".into()),
            source_kind: "arp".into(),
            observation_id: Some("obs-1".into()),
            observed_at: Some("2027-01-01T00:00:00Z".into()),
            fresh: true,
            age_minutes: Some(0),
        });

        let net = NetworkGraph::from_snapshot(snap);
        let topo = topology_from_network_graph(&net, Some("Office Twin".into()));
        assert!(topo.nodes.contains_key("gw01"));
        assert!(topo.nodes.contains_key("sw01"));
        assert!(topo.nodes.contains_key("192.0.2.50"));
        assert!(!topo.nodes.contains_key("00:00:5e:00:53:01"));
        assert_eq!(topo.networks.len(), 2); // 192.0.2.0/24 and 2001:db8::/64
        let svg = render_network_graph_svg(&net, Some("Office Twin".into())).unwrap();
        assert!(svg.starts_with("<svg ") && svg.ends_with("</svg>"));
        assert!(svg.contains("192.0.2.50"));
    }
}
