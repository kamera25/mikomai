//! Cross-device identity resolution and persisted peer-edge generation.

use super::{query::normalize_mac, PortableGraph};
use crate::error::AdapterResult;
use chrono::Utc;
use mikomai_core::graph_identity::record_key;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

const RESOLVER_EDGE_KINDS: &[&str] = &[
    "peer_lldp",
    "l3_adjacent",
    "peer_bgp",
    "peer_ospf",
    "peer_bfd",
    "peer_tunnel",
    "peer_ipsec",
    "endpoint_seen_on",
];

#[derive(Default)]
struct AliasIndex {
    by_name: HashMap<String, String>,
    by_ip: HashMap<String, String>,
    by_mac: HashMap<String, String>,
}

impl AliasIndex {
    fn insert_name(&mut self, value: &str, device: &str) {
        let trimmed = value.trim().to_ascii_lowercase();
        if !trimmed.is_empty() {
            self.by_name
                .entry(trimmed.clone())
                .or_insert_with(|| device.to_owned());
            if let Some((short, _)) = trimmed.split_once('.') {
                if !short.is_empty() {
                    self.by_name
                        .entry(short.to_owned())
                        .or_insert_with(|| device.to_owned());
                }
            }
        }
    }

    fn insert_ip(&mut self, raw: &str, device: &str) {
        let addr_part = raw.split_once('/').map_or(raw, |(a, _)| a).trim();
        if let Ok(ip) = addr_part.parse::<IpAddr>() {
            self.by_ip
                .entry(ip.to_string())
                .or_insert_with(|| device.to_owned());
        }
    }

    fn insert_mac(&mut self, raw: &str, device: &str) {
        if let Some(mac) = normalize_mac(raw) {
            self.by_mac.entry(mac).or_insert_with(|| device.to_owned());
        }
    }

    fn resolve_peer(
        &self,
        name: Option<&str>,
        ip: Option<&str>,
        mac: Option<&str>,
    ) -> Option<String> {
        if let Some(ip_str) = ip {
            let addr_part = ip_str.split_once('/').map_or(ip_str, |(a, _)| a).trim();
            if let Ok(parsed) = addr_part.parse::<IpAddr>() {
                if let Some(dev) = self.by_ip.get(&parsed.to_string()) {
                    return Some(dev.clone());
                }
            }
        }
        if let Some(mac_str) = mac {
            if let Some(norm) = normalize_mac(mac_str) {
                if let Some(dev) = self.by_mac.get(&norm) {
                    return Some(dev.clone());
                }
            }
        }
        if let Some(n) = name {
            let key = n.trim().to_ascii_lowercase();
            if let Some(dev) = self.by_name.get(&key) {
                return Some(dev.clone());
            }
            if let Some((short, _)) = key.split_once('.') {
                if let Some(dev) = self.by_name.get(short) {
                    return Some(dev.clone());
                }
            }
        }
        None
    }
}

#[derive(Clone, Debug)]
struct SubnetMember {
    device: String,
    interface: String,
    ip: String,
    subnet: String,
    observation_id: Option<String>,
}

fn parse_ipv4_subnet(raw: &str, default_prefix: Option<u32>) -> Option<(String, String)> {
    let (base, inline) = raw
        .split_once('/')
        .map_or((raw.trim(), None), |(a, b)| (a.trim(), Some(b.trim())));
    let ip = base.parse::<Ipv4Addr>().ok()?;
    let bits = inline
        .and_then(|s| s.parse::<u32>().ok())
        .or(default_prefix)?;
    if bits == 0 || bits > 32 {
        return None;
    }
    let mask = if bits == 32 {
        u32::MAX
    } else {
        u32::MAX << (32 - bits)
    };
    let net = Ipv4Addr::from(u32::from(ip) & mask);
    Some((ip.to_string(), format!("{net}/{bits}")))
}

fn parse_ipv6_subnet(raw: &str, default_prefix: Option<u32>) -> Option<(String, String)> {
    let (base, inline) = raw
        .split_once('/')
        .map_or((raw.trim(), None), |(a, b)| (a.trim(), Some(b.trim())));
    let ip = base.parse::<Ipv6Addr>().ok()?;
    let bits = inline
        .and_then(|s| s.parse::<u32>().ok())
        .or(default_prefix)?;
    if bits == 0 || bits > 128 || ip.is_loopback() || ip.is_unicast_link_local() {
        return None;
    }
    let raw_u128 = u128::from(ip);
    let mask = if bits == 128 {
        u128::MAX
    } else {
        u128::MAX << (128 - bits)
    };
    let net = Ipv6Addr::from(raw_u128 & mask);
    Some((ip.to_string(), format!("{net}/{bits}")))
}

fn extract_subnet_members(
    interfaces: &[(String, String, Option<String>, Value)],
) -> Vec<SubnetMember> {
    let mut out = Vec::new();
    for (_id, _key, device_opt, record) in interfaces {
        let Some(device) = device_opt.as_deref() else {
            continue;
        };
        let iface_name = record
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        let obs_id = record
            .get("observation_id")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let data = record.get("data").unwrap_or(record);
        let prefix_len = data
            .get("prefix_len")
            .and_then(Value::as_u64)
            .map(|p| p as u32);
        for addr in data
            .get("ipv4_addresses")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if let Some((ip, subnet)) = parse_ipv4_subnet(addr, prefix_len) {
                out.push(SubnetMember {
                    device: device.to_owned(),
                    interface: iface_name.to_owned(),
                    ip,
                    subnet,
                    observation_id: obs_id.clone(),
                });
            }
        }
        if let Some(ip_str) = data.get("ip_address").and_then(Value::as_str) {
            if let Some((ip, subnet)) = parse_ipv4_subnet(ip_str, prefix_len) {
                out.push(SubnetMember {
                    device: device.to_owned(),
                    interface: iface_name.to_owned(),
                    ip,
                    subnet,
                    observation_id: obs_id.clone(),
                });
            }
        }
        for addr in data
            .get("ipv6_addresses")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if let Some((ip, subnet)) = parse_ipv6_subnet(addr, None) {
                out.push(SubnetMember {
                    device: device.to_owned(),
                    interface: iface_name.to_owned(),
                    ip,
                    subnet,
                    observation_id: obs_id.clone(),
                });
            }
        }
    }
    out
}

impl PortableGraph {
    fn active_entity_ids(&self, table: &str) -> AdapterResult<HashSet<String>> {
        let kind = if table == "interface" {
            "has_interface".to_owned()
        } else {
            format!("device_has_{table}")
        };
        Ok(self
            .store
            .all_edges_of_kinds(&[kind], false)?
            .into_iter()
            .map(|e| e.to_id)
            .collect())
    }

    fn active_entities(&self, table: &str) -> AdapterResult<Vec<mikomai_store::graph::EntityRow>> {
        let active = self.active_entity_ids(table)?;
        Ok(self
            .store
            .all_entities_by_table(table)?
            .into_iter()
            .filter(|(id, _, _, _)| active.contains(id))
            .collect())
    }

    /// Incrementally resolve cross-device aliases and peer edges after an observation ingest.
    pub async fn resolve_device_edges(&self, changed_device: &str) -> AdapterResult<()> {
        let now_rfc3339 = Utc::now().to_rfc3339();
        let devices = self.store.all_devices()?;
        let interfaces = self.active_entities("interface")?;
        let lldp_rows = self.active_entities("lldp")?;
        let bgp_rows = self.active_entities("bgp")?;
        let ospf_rows = self.active_entities("ospf_neighbor")?;
        let bfd_rows = self.active_entities("bfd")?;
        let tunnel_rows = self.active_entities("tunnel")?;
        let ipsec_rows = self.active_entities("ipsec_connection")?;
        let mac_rows = self.active_entities("mac_entry")?;
        let arp_obs = self.store.observations_by_kind("arp", 200)?;

        let mut aliases = AliasIndex::default();
        for (_id, name, obs_id, observed_at) in &devices {
            aliases.insert_name(name, name);
            self.record_alias(
                name,
                "hostname",
                name,
                obs_id.as_deref(),
                observed_at.as_deref(),
            )?;
        }
        for (_id, _key, device_opt, record) in &interfaces {
            let Some(device) = device_opt.as_deref() else {
                continue;
            };
            let obs_id = record.get("observation_id").and_then(Value::as_str);
            let observed_at = record.get("observed_at").and_then(Value::as_str);
            let data = record.get("data").unwrap_or(record);
            for field in ["ipv4_addresses", "ipv6_addresses"] {
                for addr in data
                    .get(field)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    let clean = addr.split_once('/').map_or(addr, |(a, _)| a);
                    aliases.insert_ip(clean, device);
                    self.record_alias(device, "ip", clean, obs_id, observed_at)?;
                }
            }
            if let Some(ip) = data.get("ip_address").and_then(Value::as_str) {
                let clean = ip.split_once('/').map_or(ip, |(a, _)| a);
                aliases.insert_ip(clean, device);
                self.record_alias(device, "ip", clean, obs_id, observed_at)?;
            }
            if let Some(mac) = data.get("mac_address").and_then(Value::as_str) {
                aliases.insert_mac(mac, device);
                if let Some(norm) = normalize_mac(mac) {
                    self.record_alias(device, "mac", &norm, obs_id, observed_at)?;
                }
            }
        }
        for (_id, _key, device_opt, record) in &bgp_rows {
            if let (Some(device), Some(rid)) = (
                device_opt.as_deref(),
                record.get("router_id").and_then(Value::as_str),
            ) {
                aliases.insert_ip(rid, device);
                self.record_alias(
                    device,
                    "router_id",
                    rid,
                    record.get("observation_id").and_then(Value::as_str),
                    record.get("observed_at").and_then(Value::as_str),
                )?;
            }
        }

        let subnet_members = extract_subnet_members(&interfaces);
        let mut by_subnet: BTreeMap<String, Vec<SubnetMember>> = BTreeMap::new();
        for m in subnet_members {
            by_subnet.entry(m.subnet.clone()).or_default().push(m);
        }

        // Precompute L3 adjacency pairs for confidence elevation.
        let mut l3_pairs: HashSet<(String, String)> = HashSet::new();
        for members in by_subnet.values() {
            for a in members {
                for b in members {
                    if a.device != b.device {
                        l3_pairs.insert((a.device.clone(), b.device.clone()));
                    }
                }
            }
        }

        // Precompute reverse LLDP pairs to detect bidirectional confirmation.
        let mut lldp_pairs: HashSet<(String, String)> = HashSet::new();
        for (_id, _key, dev_opt, record) in &lldp_rows {
            let Some(src) = dev_opt.as_deref() else {
                continue;
            };
            if let Some(dst) = aliases.resolve_peer(
                record
                    .get("system_name")
                    .and_then(Value::as_str)
                    .or_else(|| record.get("neighbor_id").and_then(Value::as_str)),
                record.get("management_address").and_then(Value::as_str),
                record.get("chassis_id").and_then(Value::as_str),
            ) {
                if dst != src {
                    lldp_pairs.insert((src.to_owned(), dst));
                }
            }
        }

        let changed_key = record_key(changed_device);

        // 1. l3_adjacent edges involving changed_device (incident).
        let mut keep_l3 = Vec::new();
        for (subnet, members) in &by_subnet {
            if !members.iter().any(|m| m.device == changed_device) {
                continue;
            }
            for i in 0..members.len() {
                for j in (i + 1)..members.len() {
                    let a = &members[i];
                    let b = &members[j];
                    if a.device == b.device {
                        continue;
                    }
                    if a.device != changed_device && b.device != changed_device {
                        continue;
                    }
                    let (left, right) = if a.device <= b.device { (a, b) } else { (b, a) };
                    let from_id = record_key(&left.device);
                    let to_id = record_key(&right.device);
                    let has_lldp = lldp_pairs
                        .contains(&(left.device.clone(), right.device.clone()))
                        || lldp_pairs.contains(&(right.device.clone(), left.device.clone()));
                    let confidence = if has_lldp {
                        "confirmed_lldp_and_l3"
                    } else {
                        "inferred_subnet"
                    };
                    let edge_key = self.edge_with_data(
                        "l3_adjacent",
                        &from_id,
                        &to_id,
                        left.observation_id
                            .as_deref()
                            .or(right.observation_id.as_deref()),
                        json!({
                            "subnet": subnet,
                            "from_device": left.device,
                            "from_interface": left.interface,
                            "from_ip": left.ip,
                            "to_device": right.device,
                            "to_interface": right.interface,
                            "to_ip": right.ip,
                            "confidence": confidence,
                            "direction": "bidirectional",
                        }),
                    )?;
                    keep_l3.push(edge_key);
                }
            }
        }
        self.store.invalidate_incident_edges_not_in(
            "l3_adjacent",
            &changed_key,
            &keep_l3,
            &now_rfc3339,
        )?;

        // 2. peer_lldp edges originating from changed_device (plus unresolved_peer nodes).
        let mut keep_lldp = Vec::new();
        for (_id, _key, dev_opt, record) in &lldp_rows {
            if dev_opt.as_deref() != Some(changed_device) {
                continue;
            }
            let local_if = record
                .get("interface")
                .and_then(Value::as_str)
                .unwrap_or("unknown");
            let sys_name = record
                .get("system_name")
                .and_then(Value::as_str)
                .or_else(|| record.get("neighbor_id").and_then(Value::as_str));
            let mgmt_ip = record.get("management_address").and_then(Value::as_str);
            let chassis = record.get("chassis_id").and_then(Value::as_str);
            let remote_port = record.get("port_id").and_then(Value::as_str);
            let obs_id = record.get("observation_id").and_then(Value::as_str);
            let observed_at = record.get("observed_at").and_then(Value::as_str);

            if let Some(target_dev) = aliases.resolve_peer(sys_name, mgmt_ip, chassis) {
                if target_dev == changed_device {
                    continue;
                }
                let to_id = record_key(&target_dev);
                let bidirectional =
                    lldp_pairs.contains(&(target_dev.clone(), changed_device.to_owned()));
                let has_l3 = l3_pairs.contains(&(changed_device.to_owned(), target_dev.clone()));
                let confidence = match (bidirectional, has_l3) {
                    (true, true) => "confirmed_lldp_and_l3",
                    (true, false) => "confirmed_bidirectional",
                    (false, true) => "observed_lldp_and_l3",
                    (false, false) => "observed_lldp",
                };
                let edge_key = self.edge_with_data(
                    "peer_lldp",
                    &changed_key,
                    &to_id,
                    obs_id,
                    json!({
                        "from_device": changed_device,
                        "from_interface": local_if,
                        "to_device": target_dev,
                        "to_interface": remote_port,
                        "confidence": confidence,
                        "direction": if bidirectional { "bidirectional" } else { "unidirectional" },
                        "unresolved": false,
                    }),
                )?;
                keep_lldp.push(edge_key);
            } else {
                let label = sys_name.or(mgmt_ip).or(chassis).unwrap_or("unknown_peer");
                let unresolved_id = record_key(&format!("unresolved:{label}"));
                let unresolved_data = json!({
                    "key": format!("unresolved:{label}"),
                    "name": label,
                    "system_name": sys_name,
                    "management_address": mgmt_ip,
                    "chassis_id": chassis,
                    "port_id": remote_port,
                    "reported_by": changed_device,
                    "reported_interface": local_if,
                    "observation_id": obs_id,
                    "observed_at": observed_at,
                    "unresolved": true,
                    "schema_version": 1,
                });
                self.store.upsert_entity(
                    "unresolved_peer",
                    &unresolved_id,
                    &format!("unresolved:{label}"),
                    None,
                    mgmt_ip,
                    Some(label),
                    obs_id,
                    observed_at,
                    &unresolved_data,
                )?;
                let edge_key = self.edge_with_data(
                    "peer_lldp",
                    &changed_key,
                    &unresolved_id,
                    obs_id,
                    json!({
                        "from_device": changed_device,
                        "from_interface": local_if,
                        "to_device": label,
                        "to_interface": remote_port,
                        "confidence": "observed_lldp_unresolved",
                        "direction": "unidirectional",
                        "unresolved": true,
                    }),
                )?;
                keep_lldp.push(edge_key);
            }
        }
        self.store
            .invalidate_edges_not_in("peer_lldp", &changed_key, &keep_lldp, &now_rfc3339)?;

        // 3. peer_ospf, peer_bfd, peer_bgp, peer_tunnel, peer_ipsec
        let mut keep_ospf = Vec::new();
        for (_id, _key, dev_opt, record) in &ospf_rows {
            if dev_opt.as_deref() != Some(changed_device) {
                continue;
            }
            let addr = record.get("address").and_then(Value::as_str);
            let rid = record.get("router_id").and_then(Value::as_str);
            if let Some(target) = aliases.resolve_peer(None, addr.or(rid), None) {
                if target != changed_device {
                    let edge_key = self.edge_with_data(
                        "peer_ospf",
                        &changed_key,
                        &record_key(&target),
                        record.get("observation_id").and_then(Value::as_str),
                        json!({
                            "from_device": changed_device,
                            "from_interface": record.get("interface"),
                            "to_device": target,
                            "router_id": rid,
                            "address": addr,
                            "confidence": "observed_ospf",
                            "direction": "unidirectional",
                        }),
                    )?;
                    keep_ospf.push(edge_key);
                }
            }
        }
        self.store
            .invalidate_edges_not_in("peer_ospf", &changed_key, &keep_ospf, &now_rfc3339)?;

        let mut keep_bfd = Vec::new();
        for (_id, _key, dev_opt, record) in &bfd_rows {
            if dev_opt.as_deref() != Some(changed_device) {
                continue;
            }
            let remote = record.get("remote_address").and_then(Value::as_str);
            if let Some(target) = aliases.resolve_peer(None, remote, None) {
                if target != changed_device {
                    let edge_key = self.edge_with_data(
                        "peer_bfd",
                        &changed_key,
                        &record_key(&target),
                        record.get("observation_id").and_then(Value::as_str),
                        json!({
                            "from_device": changed_device,
                            "from_interface": record.get("interface"),
                            "to_device": target,
                            "remote_address": remote,
                            "confidence": "observed_bfd",
                            "direction": "unidirectional",
                        }),
                    )?;
                    keep_bfd.push(edge_key);
                }
            }
        }
        self.store
            .invalidate_edges_not_in("peer_bfd", &changed_key, &keep_bfd, &now_rfc3339)?;

        let mut keep_bgp = Vec::new();
        for (_id, _key, dev_opt, record) in &bgp_rows {
            if dev_opt.as_deref() != Some(changed_device) {
                continue;
            }
            let obs_id = record.get("observation_id").and_then(Value::as_str);
            let mut peer_ips = Vec::new();
            if let Some(p) = record.get("neighbor_address").and_then(Value::as_str) {
                peer_ips.push(p.to_owned());
            }
            if let Some(list) = record.get("neighbors").and_then(Value::as_array) {
                for item in list {
                    if let Some(ip) = item
                        .as_str()
                        .or_else(|| item.get("neighbor_address").and_then(Value::as_str))
                        .or_else(|| item.get("address").and_then(Value::as_str))
                    {
                        peer_ips.push(ip.to_owned());
                    }
                }
            }
            for peer_ip in peer_ips {
                if let Some(target) = aliases.resolve_peer(None, Some(&peer_ip), None) {
                    if target != changed_device {
                        let edge_key = self.edge_with_data(
                            "peer_bgp",
                            &changed_key,
                            &record_key(&target),
                            obs_id,
                            json!({
                                "from_device": changed_device,
                                "to_device": target,
                                "neighbor_address": peer_ip,
                                "confidence": "observed_bgp",
                                "direction": "unidirectional",
                            }),
                        )?;
                        keep_bgp.push(edge_key);
                    }
                }
            }
        }
        self.store
            .invalidate_edges_not_in("peer_bgp", &changed_key, &keep_bgp, &now_rfc3339)?;

        let mut keep_tunnel = Vec::new();
        for (_id, _key, dev_opt, record) in &tunnel_rows {
            if dev_opt.as_deref() != Some(changed_device) {
                continue;
            }
            let dst = record.get("dst").and_then(Value::as_str);
            if let Some(target) = aliases.resolve_peer(None, dst, None) {
                if target != changed_device {
                    let edge_key = self.edge_with_data(
                        "peer_tunnel",
                        &changed_key,
                        &record_key(&target),
                        record.get("observation_id").and_then(Value::as_str),
                        json!({
                            "from_device": changed_device,
                            "tunnel": record.get("name"),
                            "to_device": target,
                            "dst": dst,
                            "confidence": "observed_tunnel",
                            "direction": "unidirectional",
                        }),
                    )?;
                    keep_tunnel.push(edge_key);
                }
            }
        }
        self.store.invalidate_edges_not_in(
            "peer_tunnel",
            &changed_key,
            &keep_tunnel,
            &now_rfc3339,
        )?;

        let mut keep_ipsec = Vec::new();
        for (_id, _key, dev_opt, record) in &ipsec_rows {
            if dev_opt.as_deref() != Some(changed_device) {
                continue;
            }
            let remote = record.get("remote_address").and_then(Value::as_str);
            if let Some(target) = aliases.resolve_peer(None, remote, None) {
                if target != changed_device {
                    let edge_key = self.edge_with_data(
                        "peer_ipsec",
                        &changed_key,
                        &record_key(&target),
                        record.get("observation_id").and_then(Value::as_str),
                        json!({
                            "from_device": changed_device,
                            "connection": record.get("name"),
                            "to_device": target,
                            "remote_address": remote,
                            "confidence": "observed_ipsec",
                            "direction": "unidirectional",
                        }),
                    )?;
                    keep_ipsec.push(edge_key);
                }
            }
        }
        self.store.invalidate_edges_not_in(
            "peer_ipsec",
            &changed_key,
            &keep_ipsec,
            &now_rfc3339,
        )?;

        // 4. endpoint_seen_on edges combining mac_entry + ARP table.
        let mut mac_to_ip: HashMap<String, BTreeSet<String>> = HashMap::new();
        let mut seen_arp_devices = HashSet::new();
        for row in &arp_obs {
            if !seen_arp_devices.insert(row.device_name.clone()) {
                continue;
            }
            if let Some(entries) = row
                .canonical
                .as_ref()
                .and_then(|v| v.get("arp_table"))
                .and_then(Value::as_array)
            {
                for entry in entries {
                    if let (Some(ip), Some(mac)) = (
                        entry.get("ip_address").and_then(Value::as_str),
                        entry
                            .get("mac_address")
                            .and_then(Value::as_str)
                            .and_then(normalize_mac),
                    ) {
                        mac_to_ip.entry(mac).or_default().insert(ip.to_owned());
                    }
                }
            }
        }

        let mut keep_endpoints = Vec::new();
        for (_id, _key, dev_opt, record) in &mac_rows {
            if dev_opt.as_deref() != Some(changed_device) {
                continue;
            }
            let Some(mac) = record
                .get("mac_address")
                .and_then(Value::as_str)
                .and_then(normalize_mac)
            else {
                continue;
            };
            let Some(intf) = record.get("interface").and_then(Value::as_str) else {
                continue;
            };
            let obs_id = record.get("observation_id").and_then(Value::as_str);
            let observed_at = record.get("observed_at").and_then(Value::as_str);
            let ips: Vec<String> = mac_to_ip
                .get(&mac)
                .map(|s| s.iter().cloned().collect())
                .unwrap_or_default();
            let ep_id = record_key(&format!("endpoint:{mac}"));
            let ep_data = json!({
                "key": format!("endpoint:{mac}"),
                "mac_address": mac,
                "ip_addresses": ips,
                "observation_id": obs_id,
                "observed_at": observed_at,
                "schema_version": 1,
            });
            self.store.upsert_entity(
                "endpoint",
                &ep_id,
                &format!("endpoint:{mac}"),
                None,
                ips.first().map(String::as_str),
                Some(&mac),
                obs_id,
                observed_at,
                &ep_data,
            )?;
            let iface_id = record_key(&format!("{changed_device}:{intf}"));
            let edge_key = self.edge_with_data(
                "endpoint_seen_on",
                &ep_id,
                &iface_id,
                obs_id,
                json!({
                    "mac_address": mac,
                    "ip_addresses": ips,
                    "device_name": changed_device,
                    "interface": intf,
                    "vlan": record.get("vlan"),
                    "confidence": if ips.is_empty() { "observed_mac" } else { "observed_arp_and_mac" },
                    "direction": "directed",
                }),
            )?;
            keep_endpoints.push(edge_key);
        }
        // Only invalidate endpoint_seen_on edges tied to interfaces on changed_device.
        let keep_set: HashSet<String> = keep_endpoints.into_iter().collect();
        let existing_ep_edges = self
            .store
            .all_edges_of_kinds(&["endpoint_seen_on".into()], false)?;
        for edge in existing_ep_edges {
            let on_changed = edge
                .data
                .as_ref()
                .and_then(|d| d.get("device_name"))
                .and_then(Value::as_str)
                == Some(changed_device);
            if on_changed && !keep_set.contains(&edge.key) {
                let mut disabled = edge.clone();
                disabled.valid = false;
                disabled.updated_at = now_rfc3339.clone();
                self.store.upsert_edge(&disabled)?;
            }
        }

        Ok(())
    }

    /// Re-run resolution for every known device in the store.
    pub async fn resolve_all_edges(&self) -> AdapterResult<()> {
        let devices = self.store.all_devices()?;
        for (_id, name, _obs, _ts) in devices {
            self.resolve_device_edges(&name).await?;
        }
        Ok(())
    }

    fn record_alias(
        &self,
        device: &str,
        alias_kind: &str,
        value: &str,
        observation_id: Option<&str>,
        observed_at: Option<&str>,
    ) -> AdapterResult<()> {
        let norm = value.trim().to_ascii_lowercase();
        if norm.is_empty() {
            return Ok(());
        }
        let key = format!("alias:{device}:{alias_kind}:{norm}");
        let id = record_key(&key);
        let address = if alias_kind == "ip" || alias_kind == "router_id" {
            Some(norm.as_str())
        } else {
            None
        };
        let data = json!({
            "key": key,
            "device_name": device,
            "kind": alias_kind,
            "value": norm,
            "observation_id": observation_id,
            "observed_at": observed_at,
            "schema_version": 1,
        });
        self.store.upsert_entity(
            "device_alias",
            &id,
            &key,
            Some(device),
            address,
            Some(&norm),
            observation_id,
            observed_at,
            &data,
        )?;
        Ok(())
    }

    pub fn resolver_edge_kinds() -> &'static [&'static str] {
        RESOLVER_EDGE_KINDS
    }
}
