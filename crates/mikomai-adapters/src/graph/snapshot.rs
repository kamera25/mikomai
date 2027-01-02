//! Builds a typed `mikomai_core::network::graph::NetworkGraph` snapshot from SQLite.

use super::{query::normalize_mac, types::GRAPH_TTL_MINUTES, PortableGraph};
use crate::error::AdapterResult;
use chrono::{DateTime, Duration, Utc};
use mikomai_core::network::graph::{
    ArpNdpEntry, DeviceNode, EdgeConfidence, EdgeKind, GraphEdge, InterfaceKind, InterfaceNode,
    IpPrefix, LagGroup, LagMember, LinkStatus, MacSighting, NetworkGraph, NetworkGraphSnapshot,
    PortRef, RouteEntry, SwitchportConfig, SwitchportMode, UnresolvedPeer, VlanDefinition, VlanSet,
    VrrpGroup, VrrpState,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::IpAddr;

const PEER_EDGE_KINDS: &[&str] = &[
    "peer_lldp",
    "lag_member",
    "l3_adjacent",
    "peer_bgp",
    "peer_ospf",
    "peer_bfd",
    "peer_tunnel",
    "peer_ipsec",
];

fn is_fresh(observed_at: Option<&str>) -> bool {
    let Some(ts) = observed_at.and_then(|s| DateTime::parse_from_rfc3339(s).ok()) else {
        return false;
    };
    let age = Utc::now() - ts.with_timezone(&Utc);
    age >= Duration::zero() && age <= Duration::minutes(GRAPH_TTL_MINUTES)
}

fn age_minutes(observed_at: Option<&str>) -> Option<i64> {
    let ts = observed_at.and_then(|s| DateTime::parse_from_rfc3339(s).ok())?;
    Some((Utc::now() - ts.with_timezone(&Utc)).num_minutes().max(0))
}

fn parse_switchport(data: &Value) -> Option<SwitchportConfig> {
    let sp = data.get("switchport").unwrap_or(data);
    let mode_raw = sp
        .get("mode")
        .or_else(|| sp.get("switchport_mode"))
        .and_then(Value::as_str);
    let access_vlan = sp
        .get("access_vlan")
        .and_then(Value::as_u64)
        .and_then(|v| u16::try_from(v).ok());
    let native_vlan = sp
        .get("native_vlan")
        .and_then(Value::as_u64)
        .and_then(|v| u16::try_from(v).ok());
    let trunk_allowed_vlans = sp.get("trunk_allowed_vlans").and_then(|v| match v {
        Value::String(s) => Some(VlanSet::parse_spec(s)),
        Value::Array(arr) => Some(VlanSet::from_iter(
            arr.iter()
                .filter_map(Value::as_u64)
                .filter_map(|n| u16::try_from(n).ok()),
        )),
        _ => None,
    });

    if mode_raw.is_none()
        && access_vlan.is_none()
        && native_vlan.is_none()
        && trunk_allowed_vlans.is_none()
    {
        return None;
    }

    let mode = match mode_raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("access") | Some("static access") => SwitchportMode::Access,
        Some("trunk") => SwitchportMode::Trunk,
        Some("routed") | Some("l3") => SwitchportMode::Routed,
        _ if trunk_allowed_vlans.is_some() => SwitchportMode::Trunk,
        _ if access_vlan.is_some() => SwitchportMode::Access,
        _ => SwitchportMode::Unknown,
    };

    Some(SwitchportConfig {
        mode,
        access_vlan,
        native_vlan,
        trunk_allowed_vlans,
    })
}

impl PortableGraph {
    /// Materialize the current SQLite graph state into a pure `mikomai_core` `NetworkGraph`.
    pub fn build_network_graph(&self) -> AdapterResult<NetworkGraph> {
        let mut snap = NetworkGraphSnapshot::default();
        let mut id_to_name: HashMap<String, String> = HashMap::new();

        let mut device_switchports: HashMap<String, BTreeMap<String, SwitchportConfig>> =
            HashMap::new();

        for (id, name, obs_id, observed_at) in self.store.all_devices()? {
            id_to_name.insert(id.clone(), name.clone());
            let mut vendor = None;
            if let Ok(sys_rows) = self
                .store
                .latest_observations(&name, "system", None, None, 1)
            {
                if let Some(sys) = sys_rows.first() {
                    vendor = sys
                        .canonical
                        .as_ref()
                        .and_then(|c| {
                            c.get("vendor")
                                .and_then(Value::as_str)
                                .or_else(|| {
                                    c.get("metadata")
                                        .and_then(|m| m.get("os_type"))
                                        .and_then(Value::as_str)
                                })
                        })
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned);
                }
            }
            // Populate switchport VLAN configs from latest config observation for UC5.
            if let Ok(cfg_rows) = self
                .store
                .latest_observations(&name, "config", None, None, 1)
            {
                if let Some(cfg) = cfg_rows.first() {
                    let mut parsed =
                        mikomai_core::network::switchport::parse_switchport_config(&cfg.raw);
                    for (k, v) in mikomai_core::network::switchport::parse_cisco_switchport(&cfg.raw)
                    {
                        parsed.entry(k).or_insert(v);
                    }
                    for (k, v) in mikomai_core::network::switchport::parse_cisco_trunk(&cfg.raw) {
                        parsed.entry(k).or_insert(v);
                    }
                    if !parsed.is_empty() {
                        device_switchports.insert(name.clone(), parsed);
                    }
                }
            }
            let fresh = is_fresh(observed_at.as_deref());
            snap.devices.push(DeviceNode {
                id,
                name,
                vendor,
                observation_id: obs_id,
                observed_at: observed_at.clone(),
                fresh,
                age_minutes: age_minutes(observed_at.as_deref()),
            });
        }

        // Interfaces (including optional switchport VLAN metadata).
        for (_id, _key, dev_opt, record) in self.store.all_entities_by_table("interface")? {
            let Some(device) = dev_opt else { continue };
            let name = record
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if name.is_empty() {
                continue;
            }
            let data = record.get("data").unwrap_or(&record);
            let observed_at = record
                .get("observed_at")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let obs_id = record
                .get("observation_id")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let default_prefix = data
                .get("prefix_len")
                .and_then(Value::as_u64)
                .and_then(|p| u8::try_from(p).ok());

            let mut ipv4_addrs = Vec::new();
            for raw in data
                .get("ipv4_addresses")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if let Some(pfx) = parse_addr_with_default(raw, default_prefix) {
                    ipv4_addrs.push(pfx);
                }
            }
            if let Some(ip_s) = data.get("ip_address").and_then(Value::as_str) {
                if let Some(pfx) = parse_addr_with_default(ip_s, default_prefix) {
                    ipv4_addrs.push(pfx);
                }
            }
            let mut ipv6_addrs = Vec::new();
            for raw in data
                .get("ipv6_addresses")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if let Some(pfx) = IpPrefix::parse_loose(raw) {
                    ipv6_addrs.push(pfx);
                }
            }
            let vlan_id = data
                .get("vlan")
                .or_else(|| data.get("vlan_id"))
                .and_then(Value::as_u64)
                .and_then(|v| u16::try_from(v).ok());
            let vrf = data
                .get("vrf")
                .and_then(Value::as_str)
                .unwrap_or("default")
                .to_owned();
            let status = LinkStatus::from_label(data.get("status").and_then(Value::as_str));
            let switchport = parse_switchport(data).or_else(|| {
                device_switchports
                    .get(&device)
                    .and_then(|map| {
                        map.get(name).or_else(|| {
                            let target = name.to_ascii_lowercase();
                            map.iter()
                                .find(|(k, _)| k.to_ascii_lowercase() == target)
                                .map(|(_, v)| v)
                        })
                    })
                    .cloned()
            });
            let fresh = is_fresh(observed_at.as_deref());

            snap.interfaces.push(InterfaceNode {
                device,
                name: name.to_owned(),
                kind: InterfaceKind::infer_from_name(name),
                status,
                vrf,
                ipv4_addrs,
                ipv6_addrs,
                vlan_id,
                switchport,
                lag_parent: data
                    .get("lag_parent")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                observation_id: obs_id,
                observed_at,
                fresh,
            });
        }

        // LACP / LAG groups.
        let mut lag_map: BTreeMap<(String, String), LagGroup> = BTreeMap::new();
        for (_id, _key, dev_opt, record) in self.store.all_entities_by_table("lacp")? {
            let Some(device) = dev_opt else { continue };
            let Some(agg) = record.get("aggregate_interface").and_then(Value::as_str) else {
                continue;
            };
            let Some(member) = record.get("member_interface").and_then(Value::as_str) else {
                continue;
            };
            let observed_at = record
                .get("observed_at")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let obs_id = record
                .get("observation_id")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let fresh = is_fresh(observed_at.as_deref());
            let collecting = record.get("collecting").and_then(Value::as_bool);
            let distributing = record.get("distributing").and_then(Value::as_bool);
            let sync = record
                .get("synchronization")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let active = collecting.unwrap_or(true) && distributing.unwrap_or(true);

            let group = lag_map
                .entry((device.clone(), agg.to_owned()))
                .or_insert_with(|| LagGroup {
                    device,
                    aggregate_interface: agg.to_owned(),
                    members: Vec::new(),
                    min_links: Some(1),
                    observation_id: obs_id,
                    observed_at,
                    fresh,
                });
            group.members.push(LagMember {
                member_interface: member.to_owned(),
                active,
                synchronization: sync,
                collecting,
                distributing,
            });
        }
        snap.lags = lag_map.into_values().collect();

        // VLAN definitions.
        for (_id, _key, dev_opt, record) in self.store.all_entities_by_table("vlan")? {
            let Some(device) = dev_opt else { continue };
            let data = record.get("data").unwrap_or(&record);
            let vlan_id = record
                .get("key")
                .and_then(Value::as_u64)
                .or_else(|| {
                    record
                        .get("key")
                        .and_then(Value::as_str)
                        .and_then(|s| s.parse().ok())
                })
                .or_else(|| data.get("id").and_then(Value::as_u64))
                .or_else(|| data.get("vlan_id").and_then(Value::as_u64))
                .and_then(|v| u16::try_from(v).ok());
            let Some(vlan_id) = vlan_id else { continue };
            let observed_at = record
                .get("observed_at")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let obs_id = record
                .get("observation_id")
                .and_then(Value::as_str)
                .map(str::to_owned);
            snap.vlans.push(VlanDefinition {
                device,
                vlan_id,
                name: data.get("name").and_then(Value::as_str).map(str::to_owned),
                status: LinkStatus::from_label(data.get("status").and_then(Value::as_str)),
                observation_id: obs_id,
                observed_at: observed_at.clone(),
                fresh: is_fresh(observed_at.as_deref()),
            });
        }

        // RIB routes.
        for (_id, _key, dev_opt, record) in self.store.all_entities_by_table("route")? {
            let Some(device) = dev_opt else { continue };
            let data = record.get("data").unwrap_or(&record);
            let dest = data
                .get("destination")
                .or_else(|| data.get("prefix"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let Some(prefix) = IpPrefix::parse_loose(dest) else {
                continue;
            };
            let next_hop_ip = data
                .get("gateway")
                .or_else(|| data.get("next_hop"))
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<IpAddr>().ok());
            let out_interface = data
                .get("interface")
                .or_else(|| data.get("out_interface"))
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned);
            let gw_lower = data
                .get("gateway")
                .and_then(Value::as_str)
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            let is_blackhole = gw_lower.contains("null")
                || gw_lower.contains("discard")
                || gw_lower.contains("blackhole")
                || out_interface
                    .as_deref()
                    .is_some_and(|i| i.to_ascii_lowercase().starts_with("null"));
            let observed_at = record
                .get("observed_at")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let obs_id = record
                .get("observation_id")
                .and_then(Value::as_str)
                .map(str::to_owned);
            snap.routes.push(RouteEntry {
                device,
                vrf: data
                    .get("vrf")
                    .and_then(Value::as_str)
                    .unwrap_or("default")
                    .to_owned(),
                prefix,
                next_hop_ip,
                out_interface,
                protocol: data
                    .get("protocol")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_owned(),
                metric: data
                    .get("metric")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok()),
                admin_distance: data
                    .get("admin_distance")
                    .and_then(Value::as_u64)
                    .and_then(|v| u16::try_from(v).ok()),
                active: true,
                is_blackhole,
                observation_id: obs_id,
                observed_at: observed_at.clone(),
                fresh: is_fresh(observed_at.as_deref()),
            });
        }

        // VRRP groups.
        for (_id, _key, dev_opt, record) in self.store.all_entities_by_table("vrrp")? {
            let Some(device) = dev_opt else { continue };
            let Some(vrid) = record
                .get("virtual_router_id")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok())
            else {
                continue;
            };
            let interface = record
                .get("interface")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let virtual_ips: Vec<IpAddr> = record
                .get("virtual_addresses")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter_map(|s| s.parse().ok())
                .collect();
            let master_address = record
                .get("master_address")
                .and_then(Value::as_str)
                .and_then(|s| s.parse().ok());
            let priority = record
                .get("priority")
                .and_then(Value::as_u64)
                .and_then(|v| u8::try_from(v).ok());
            let state = match record
                .get("state")
                .and_then(Value::as_str)
                .map(|s| s.to_ascii_lowercase())
                .as_deref()
            {
                Some("master") => VrrpState::Master,
                Some("backup") => VrrpState::Backup,
                Some("init") => VrrpState::Init,
                _ => VrrpState::Unknown,
            };
            let observed_at = record
                .get("observed_at")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let obs_id = record
                .get("observation_id")
                .and_then(Value::as_str)
                .map(str::to_owned);
            snap.vrrp_groups.push(VrrpGroup {
                device,
                vrf: record
                    .get("vrf")
                    .and_then(Value::as_str)
                    .unwrap_or("default")
                    .to_owned(),
                interface,
                vrid,
                virtual_ips,
                state,
                priority,
                master_address,
                observation_id: obs_id,
                observed_at: observed_at.clone(),
                fresh: is_fresh(observed_at.as_deref()),
            });
        }

        // Latest ARP observations per device.
        let mut seen_arp = BTreeSet::new();
        for row in self.store.observations_by_kind("arp", 200)? {
            if !seen_arp.insert(row.device_name.clone()) {
                continue;
            }
            let fresh = is_fresh(Some(row.collected_at.as_str()));
            let age = age_minutes(Some(row.collected_at.as_str()));
            if let Some(entries) = row
                .canonical
                .as_ref()
                .and_then(|v| v.get("arp_table"))
                .and_then(Value::as_array)
            {
                for entry in entries {
                    let Some(ip) = entry
                        .get("ip_address")
                        .and_then(Value::as_str)
                        .and_then(|s| s.parse::<IpAddr>().ok())
                    else {
                        continue;
                    };
                    let Some(mac) = entry
                        .get("mac_address")
                        .and_then(Value::as_str)
                        .and_then(normalize_mac)
                    else {
                        continue;
                    };
                    snap.arp_ndp.push(ArpNdpEntry {
                        device: row.device_name.clone(),
                        vrf: entry
                            .get("vrf")
                            .and_then(Value::as_str)
                            .unwrap_or("default")
                            .to_owned(),
                        ip,
                        mac,
                        interface: entry
                            .get("interface")
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        source_kind: "arp".to_owned(),
                        observation_id: Some(row.id.clone()),
                        observed_at: Some(row.collected_at.clone()),
                        fresh,
                        age_minutes: age,
                    });
                }
            }
        }

        // NDP entities (IPv6 neighbors).
        for (_id, _key, dev_opt, record) in self.store.all_entities_by_table("ndp")? {
            let Some(device) = dev_opt else { continue };
            let Some(ip) = record
                .get("ip_address")
                .and_then(Value::as_str)
                .and_then(|s| s.parse::<IpAddr>().ok())
            else {
                continue;
            };
            let Some(mac) = record
                .get("link_layer_address")
                .and_then(Value::as_str)
                .and_then(normalize_mac)
            else {
                continue;
            };
            let observed_at = record
                .get("observed_at")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let obs_id = record
                .get("observation_id")
                .and_then(Value::as_str)
                .map(str::to_owned);
            snap.arp_ndp.push(ArpNdpEntry {
                device,
                vrf: record
                    .get("vrf")
                    .and_then(Value::as_str)
                    .unwrap_or("default")
                    .to_owned(),
                ip,
                mac,
                interface: record
                    .get("interface")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                source_kind: "ndp".to_owned(),
                observation_id: obs_id,
                observed_at: observed_at.clone(),
                fresh: is_fresh(observed_at.as_deref()),
                age_minutes: age_minutes(observed_at.as_deref()),
            });
        }

        // MAC/FDB entries.
        for (_id, _key, dev_opt, record) in self.store.all_entities_by_table("mac_entry")? {
            let Some(device) = dev_opt else { continue };
            let Some(mac) = record
                .get("mac_address")
                .and_then(Value::as_str)
                .and_then(normalize_mac)
            else {
                continue;
            };
            let intf = record
                .get("interface")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned();
            let observed_at = record
                .get("observed_at")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let obs_id = record
                .get("observation_id")
                .and_then(Value::as_str)
                .map(str::to_owned);
            snap.mac_entries.push(MacSighting {
                device,
                vrf: record
                    .get("vrf")
                    .and_then(Value::as_str)
                    .unwrap_or("default")
                    .to_owned(),
                mac,
                vlan_id: record
                    .get("vlan")
                    .and_then(Value::as_u64)
                    .and_then(|v| u16::try_from(v).ok()),
                interface: intf,
                entry_type: record
                    .get("entry_type")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                observation_id: obs_id,
                observed_at: observed_at.clone(),
                fresh: is_fresh(observed_at.as_deref()),
                age_minutes: age_minutes(observed_at.as_deref()),
            });
        }

        // Unresolved peers.
        for (id, _key, _dev, data) in self.store.all_entities_by_table("unresolved_peer")? {
            let name = data
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_owned();
            let seen_from = match (
                data.get("seen_from_device").and_then(Value::as_str),
                data.get("seen_from_interface").and_then(Value::as_str),
            ) {
                (Some(d), Some(i)) => vec![PortRef::with_interface(d, i)],
                (Some(d), None) => vec![PortRef::device_only(d)],
                _ => Vec::new(),
            };
            snap.unresolved_peers.push(UnresolvedPeer {
                id,
                name,
                chassis_id: data
                    .get("chassis_id")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                mgmt_ip: data
                    .get("management_address")
                    .or_else(|| data.get("mgmt_ip"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                seen_from,
            });
        }

        // Cross-device peer edges.
        let kinds: Vec<String> = PEER_EDGE_KINDS.iter().map(|s| (*s).to_owned()).collect();
        for edge in self.store.all_edges_of_kinds(&kinds, false)? {
            let Some(kind) = EdgeKind::from_db_kind(&edge.kind) else {
                continue;
            };
            let data = edge.data.as_ref();
            let from_dev = id_to_name
                .get(&edge.from_id)
                .cloned()
                .unwrap_or_else(|| edge.from_id.clone());
            let to_dev = id_to_name
                .get(&edge.to_id)
                .cloned()
                .unwrap_or_else(|| edge.to_id.clone());
            let from_if = data
                .and_then(|d| d.get("from_interface"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let to_if = data
                .and_then(|d| d.get("to_interface"))
                .and_then(Value::as_str)
                .map(str::to_owned);
            let confidence = EdgeConfidence::from_label(
                data.and_then(|d| d.get("confidence"))
                    .and_then(Value::as_str),
                kind,
            );
            snap.edges.push(GraphEdge {
                key: edge.key,
                kind,
                from: PortRef {
                    device: from_dev,
                    interface: from_if,
                },
                to: PortRef {
                    device: to_dev,
                    interface: to_if,
                },
                confidence,
                subnet: data
                    .and_then(|d| d.get("subnet"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                observation_id: edge.observation_id,
                observed_at: Some(edge.updated_at.clone()),
                fresh: is_fresh(Some(edge.updated_at.as_str())),
            });
        }

        Ok(NetworkGraph::from_snapshot(snap))
    }
}

fn parse_addr_with_default(raw: &str, default_prefix: Option<u8>) -> Option<IpPrefix> {
    if raw.contains('/') {
        return IpPrefix::parse_cidr(raw);
    }
    let ip = raw.trim().parse::<IpAddr>().ok()?;
    let len = default_prefix.unwrap_or(if ip.is_ipv4() { 32 } else { 128 });
    IpPrefix::new(ip, len)
}
