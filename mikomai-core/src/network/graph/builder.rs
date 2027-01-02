//! Deterministic indexed `NetworkGraph` builder and shared lookup helpers.

use super::model::*;
use super::prefix::{normalize_mac, IpPrefix};
use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

/// Indexed, immutable, I/O-free multi-layer network graph.
#[derive(Debug, Clone)]
pub struct NetworkGraph {
    pub(crate) devices: BTreeMap<String, DeviceNode>,
    pub(crate) device_by_id: BTreeMap<String, String>,
    pub(crate) device_by_lower: BTreeMap<String, String>,
    pub(crate) ip_to_device: BTreeMap<IpAddr, String>,
    pub(crate) interfaces: BTreeMap<(String, String), InterfaceNode>,
    pub(crate) interfaces_by_device: BTreeMap<String, Vec<String>>,
    pub(crate) lags: BTreeMap<(String, String), LagGroup>,
    pub(crate) member_to_lag: BTreeMap<(String, String), String>,
    pub(crate) vlans: BTreeMap<(String, u16), VlanDefinition>,
    pub(crate) routes: Vec<RouteEntry>,
    pub(crate) routes_by_device_vrf: BTreeMap<(String, String), Vec<usize>>,
    pub(crate) vrrp_groups: Vec<VrrpGroup>,
    pub(crate) vrrp_by_vrid: BTreeMap<(String, u8), Vec<usize>>,
    pub(crate) arp_ndp: Vec<ArpNdpEntry>,
    pub(crate) arp_by_ip: BTreeMap<IpAddr, Vec<usize>>,
    pub(crate) arp_by_mac: BTreeMap<String, Vec<usize>>,
    pub(crate) mac_entries: Vec<MacSighting>,
    pub(crate) mac_by_addr: BTreeMap<String, Vec<usize>>,
    pub(crate) unresolved_peers: BTreeMap<String, UnresolvedPeer>,
    pub(crate) edges: Vec<GraphEdge>,
    /// Adjacent edge indices per device name.
    pub(crate) adj_by_device: BTreeMap<String, Vec<usize>>,
    /// Ports identified as inter-device uplinks via LLDP (or LAG parent/member carrying LLDP).
    pub(crate) uplink_ports: BTreeSet<(String, String)>,
}

impl NetworkGraph {
    pub fn from_snapshot(mut snapshot: NetworkGraphSnapshot) -> Self {
        let mut devices = BTreeMap::new();
        let mut device_by_id = BTreeMap::new();
        let mut device_by_lower = BTreeMap::new();
        for d in snapshot.devices.drain(..) {
            device_by_id.insert(d.id.clone(), d.name.clone());
            device_by_lower.insert(d.name.to_ascii_lowercase(), d.name.clone());
            if let Some((short, _)) = d.name.split_once('.') {
                device_by_lower
                    .entry(short.to_ascii_lowercase())
                    .or_insert_with(|| d.name.clone());
            }
            devices.insert(d.name.clone(), d);
        }

        let mut lags = BTreeMap::new();
        let mut member_to_lag = BTreeMap::new();
        for lag in snapshot.lags.drain(..) {
            for m in &lag.members {
                member_to_lag.insert(
                    (lag.device.clone(), m.member_interface.clone()),
                    lag.aggregate_interface.clone(),
                );
            }
            lags.insert((lag.device.clone(), lag.aggregate_interface.clone()), lag);
        }

        let mut interfaces = BTreeMap::new();
        let mut interfaces_by_device: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut ip_to_device = BTreeMap::new();
        for mut iface in snapshot.interfaces.drain(..) {
            if iface.vrf.is_empty() {
                iface.vrf = "default".to_string();
            }
            if iface.lag_parent.is_none() {
                iface.lag_parent = member_to_lag
                    .get(&(iface.device.clone(), iface.name.clone()))
                    .cloned();
            }
            for pfx in iface.ipv4_addrs.iter().chain(iface.ipv6_addrs.iter()) {
                ip_to_device
                    .entry(pfx.network())
                    .or_insert_with(|| iface.device.clone());
                // Also register host address if caller stored non-masked prefix via other fields.
            }
            interfaces_by_device
                .entry(iface.device.clone())
                .or_default()
                .push(iface.name.clone());
            interfaces.insert((iface.device.clone(), iface.name.clone()), iface);
        }
        for list in interfaces_by_device.values_mut() {
            list.sort();
            list.dedup();
        }

        let mut vlans = BTreeMap::new();
        for v in snapshot.vlans.drain(..) {
            vlans.insert((v.device.clone(), v.vlan_id), v);
        }

        let mut routes = Vec::new();
        let mut routes_by_device_vrf: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
        for mut r in snapshot.routes.drain(..) {
            if r.vrf.is_empty() {
                r.vrf = "default".to_string();
            }
            let idx = routes.len();
            routes_by_device_vrf
                .entry((r.device.clone(), r.vrf.clone()))
                .or_default()
                .push(idx);
            routes.push(r);
        }

        let mut vrrp_groups = Vec::new();
        let mut vrrp_by_vrid: BTreeMap<(String, u8), Vec<usize>> = BTreeMap::new();
        for mut vg in snapshot.vrrp_groups.drain(..) {
            if vg.vrf.is_empty() {
                vg.vrf = "default".to_string();
            }
            for vip in &vg.virtual_ips {
                ip_to_device
                    .entry(*vip)
                    .or_insert_with(|| vg.device.clone());
            }
            let idx = vrrp_groups.len();
            vrrp_by_vrid
                .entry((vg.vrf.clone(), vg.vrid))
                .or_default()
                .push(idx);
            vrrp_groups.push(vg);
        }

        let mut arp_ndp = Vec::new();
        let mut arp_by_ip: BTreeMap<IpAddr, Vec<usize>> = BTreeMap::new();
        let mut arp_by_mac: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for mut entry in snapshot.arp_ndp.drain(..) {
            if entry.vrf.is_empty() {
                entry.vrf = "default".to_string();
            }
            if let Some(norm) = normalize_mac(&entry.mac) {
                entry.mac = norm;
            }
            let idx = arp_ndp.len();
            arp_by_ip.entry(entry.ip).or_default().push(idx);
            arp_by_mac.entry(entry.mac.clone()).or_default().push(idx);
            arp_ndp.push(entry);
        }

        let mut mac_entries = Vec::new();
        let mut mac_by_addr: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for mut entry in snapshot.mac_entries.drain(..) {
            if entry.vrf.is_empty() {
                entry.vrf = "default".to_string();
            }
            if let Some(norm) = normalize_mac(&entry.mac) {
                entry.mac = norm;
            }
            let idx = mac_entries.len();
            mac_by_addr.entry(entry.mac.clone()).or_default().push(idx);
            mac_entries.push(entry);
        }

        let mut unresolved_peers = BTreeMap::new();
        for u in snapshot.unresolved_peers.drain(..) {
            unresolved_peers.insert(u.id.clone(), u);
        }

        let mut edges = Vec::new();
        let mut adj_by_device: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut uplink_ports = BTreeSet::new();
        for edge in snapshot.edges.drain(..) {
            let idx = edges.len();
            adj_by_device
                .entry(edge.from.device.clone())
                .or_default()
                .push(idx);
            if edge.to.device != edge.from.device {
                adj_by_device
                    .entry(edge.to.device.clone())
                    .or_default()
                    .push(idx);
            }
            if edge.kind == EdgeKind::LldpLink {
                for port in [&edge.from, &edge.to] {
                    if let Some(intf) = &port.interface {
                        uplink_ports.insert((port.device.clone(), intf.clone()));
                        if let Some(agg) = member_to_lag.get(&(port.device.clone(), intf.clone())) {
                            uplink_ports.insert((port.device.clone(), agg.clone()));
                        }
                        if let Some(lag) = lags.get(&(port.device.clone(), intf.clone())) {
                            for m in &lag.members {
                                uplink_ports
                                    .insert((port.device.clone(), m.member_interface.clone()));
                            }
                        }
                    }
                }
            }
            edges.push(edge);
        }

        Self {
            devices,
            device_by_id,
            device_by_lower,
            ip_to_device,
            interfaces,
            interfaces_by_device,
            lags,
            member_to_lag,
            vlans,
            routes,
            routes_by_device_vrf,
            vrrp_groups,
            vrrp_by_vrid,
            arp_ndp,
            arp_by_ip,
            arp_by_mac,
            mac_entries,
            mac_by_addr,
            unresolved_peers,
            edges,
            adj_by_device,
            uplink_ports,
        }
    }

    pub fn devices(&self) -> impl Iterator<Item = &DeviceNode> {
        self.devices.values()
    }

    pub fn interfaces(&self) -> impl Iterator<Item = &InterfaceNode> {
        self.interfaces.values()
    }

    pub fn edges(&self) -> &[GraphEdge] {
        &self.edges
    }

    pub fn arp_ndp(&self) -> &[ArpNdpEntry] {
        &self.arp_ndp
    }

    pub fn mac_entries(&self) -> &[MacSighting] {
        &self.mac_entries
    }

    pub fn get_device(&self, name_or_id: &str) -> Option<&DeviceNode> {
        if let Some(d) = self.devices.get(name_or_id) {
            return Some(d);
        }
        if let Some(name) = self.device_by_id.get(name_or_id) {
            return self.devices.get(name);
        }
        let lower = name_or_id.trim().to_ascii_lowercase();
        if let Some(name) = self.device_by_lower.get(&lower) {
            return self.devices.get(name);
        }
        if let Some((short, _)) = lower.split_once('.') {
            if let Some(name) = self.device_by_lower.get(short) {
                return self.devices.get(name);
            }
        }
        None
    }

    /// Return `(device, interface, matching_prefix, observed_at)` for every connected
    /// IPv4/IPv6 interface subnet covering `ip` (deduplicated per device).
    pub fn devices_for_ip(&self, ip: IpAddr) -> Vec<(&str, &str, IpPrefix, Option<&str>)> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for iface in self.interfaces.values() {
            for pfx in iface.ipv4_addrs.iter().chain(iface.ipv6_addrs.iter()) {
                if pfx.contains_ip(ip) && seen.insert(iface.device.as_str()) {
                    out.push((
                        iface.device.as_str(),
                        iface.name.as_str(),
                        *pfx,
                        iface.observed_at.as_deref(),
                    ));
                    break;
                }
            }
        }
        out
    }

    /// Return fresh `mac_entry` sightings matching normalized `mac` (optionally scoped to `device`).
    pub fn mac_sightings_for(&self, mac: &str, device: Option<&str>) -> Vec<&MacSighting> {
        let Some(norm) = normalize_mac(mac) else {
            return Vec::new();
        };
        let Some(idxs) = self.mac_by_addr.get(&norm) else {
            return Vec::new();
        };
        idxs.iter()
            .filter_map(|&i| self.mac_entries.get(i))
            .filter(|s| s.fresh && device.is_none_or(|d| d.eq_ignore_ascii_case(&s.device)))
            .collect()
    }

    /// Return fresh ARP/NDP entries matching `ip` (optionally scoped to `device`).
    pub fn arp_ndp_for_ip(&self, ip: IpAddr, device: Option<&str>) -> Vec<&ArpNdpEntry> {
        let Some(idxs) = self.arp_by_ip.get(&ip) else {
            return Vec::new();
        };
        idxs.iter()
            .filter_map(|&i| self.arp_ndp.get(i))
            .filter(|e| e.fresh && device.is_none_or(|d| d.eq_ignore_ascii_case(&e.device)))
            .collect()
    }

    /// Return fresh ARP/NDP entries matching normalized `mac` (optionally scoped to `device`).
    pub fn arp_ndp_for_mac(&self, mac: &str, device: Option<&str>) -> Vec<&ArpNdpEntry> {
        let Some(norm) = normalize_mac(mac) else {
            return Vec::new();
        };
        let Some(idxs) = self.arp_by_mac.get(&norm) else {
            return Vec::new();
        };
        idxs.iter()
            .filter_map(|&i| self.arp_ndp.get(i))
            .filter(|e| e.fresh && device.is_none_or(|d| d.eq_ignore_ascii_case(&e.device)))
            .collect()
    }

    pub fn device_for_ip(&self, ip: IpAddr) -> Option<&str> {
        if let Some(dev) = self.ip_to_device.get(&ip) {
            return Some(dev.as_str());
        }
        // Fallback: check connected interface prefixes (only exact /32 or /128).
        for iface in self.interfaces.values() {
            for pfx in iface.ipv4_addrs.iter().chain(iface.ipv6_addrs.iter()) {
                if ((pfx.is_v4() && pfx.prefix_len() == 32)
                    || (pfx.is_v6() && pfx.prefix_len() == 128))
                    && pfx.network() == ip
                {
                    return Some(iface.device.as_str());
                }
            }
        }
        None
    }

    pub fn is_uplink_port(&self, device: &str, interface: &str) -> bool {
        self.uplink_ports
            .contains(&(device.to_string(), interface.to_string()))
    }

    /// Resolve the canonical device name from an unresolved peer ID if known.
    pub fn label_for_endpoint(&self, id_or_name: &str) -> String {
        if let Some(d) = self.get_device(id_or_name) {
            return d.name.clone();
        }
        if let Some(u) = self.unresolved_peers.get(id_or_name) {
            return u.name.clone();
        }
        id_or_name.to_string()
    }

    /// Return all active LPM-matching routes (supports ECMP ties) on `(device, vrf)` for `dst`.
    /// Entries whose indices appear in `excluded_routes` are skipped.
    pub fn lpm_routes(
        &self,
        device: &str,
        vrf: &str,
        dst: IpAddr,
        excluded_routes: &BTreeSet<usize>,
        include_stale: bool,
    ) -> Vec<(usize, &RouteEntry)> {
        let Some(indices) = self
            .routes_by_device_vrf
            .get(&(device.to_string(), vrf.to_string()))
        else {
            return Vec::new();
        };
        let mut best_len: Option<u8> = None;
        let mut best_ad: Option<u16> = None;
        let mut best_metric: Option<u32> = None;
        let mut winners = Vec::new();

        for &idx in indices {
            if excluded_routes.contains(&idx) {
                continue;
            }
            let r = &self.routes[idx];
            if !r.active || (!include_stale && !r.fresh) {
                continue;
            }
            if !r.prefix.contains_ip(dst) {
                continue;
            }
            let len = r.prefix.prefix_len();
            let ad = r.admin_distance.unwrap_or(u16::MAX);
            let metric = r.metric.unwrap_or(u32::MAX);
            match best_len {
                None => {
                    best_len = Some(len);
                    best_ad = Some(ad);
                    best_metric = Some(metric);
                    winners.push((idx, r));
                }
                Some(bl) if len > bl => {
                    best_len = Some(len);
                    best_ad = Some(ad);
                    best_metric = Some(metric);
                    winners.clear();
                    winners.push((idx, r));
                }
                Some(bl) if len == bl => {
                    let bad = best_ad.unwrap_or(u16::MAX);
                    let bm = best_metric.unwrap_or(u32::MAX);
                    if ad < bad || (ad == bad && metric < bm) {
                        best_ad = Some(ad);
                        best_metric = Some(metric);
                        winners.clear();
                        winners.push((idx, r));
                    } else if ad == bad && metric == bm {
                        winners.push((idx, r));
                    }
                }
                _ => {}
            }
        }
        winners
    }

    pub(crate) fn citation_for_device(&self, dev: &DeviceNode) -> Citation {
        Citation {
            device_name: dev.name.clone(),
            kind: "device".to_string(),
            observation_id: dev.observation_id.clone(),
            collected_at: dev.observed_at.clone(),
            age_minutes: dev.age_minutes,
        }
    }

    /// Return the other endpoint of an edge relative to `device`.
    pub(crate) fn peer_of<'a>(&self, edge: &'a GraphEdge, device: &str) -> Option<&'a PortRef> {
        if edge.from.device == device {
            Some(&edge.to)
        } else if edge.to.device == device {
            Some(&edge.from)
        } else {
            None
        }
    }

    /// Return the local port of an edge on `device`.
    pub(crate) fn local_of<'a>(&self, edge: &'a GraphEdge, device: &str) -> Option<&'a PortRef> {
        if edge.from.device == device {
            Some(&edge.from)
        } else if edge.to.device == device {
            Some(&edge.to)
        } else {
            None
        }
    }
}
