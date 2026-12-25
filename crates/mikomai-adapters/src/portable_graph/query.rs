use super::{types::*, PortableGraph};
use crate::router_schema::{self, ROUTER_RESOURCES};
use chrono::{DateTime, Duration, Utc};
use mikomai_core::graph_identity::record_key;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashSet};
use std::net::Ipv4Addr;

pub(super) fn normalize_mac(value: &str) -> Option<String> {
    let digits: String = value.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if digits.len() != 12
        || !value
            .chars()
            .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '-' | '.'))
    {
        return None;
    }
    let digits = digits.to_ascii_lowercase();
    Some(
        (0..6)
            .map(|i| &digits[i * 2..i * 2 + 2])
            .collect::<Vec<_>>()
            .join(":"),
    )
}
pub(super) fn mac_table_ports(raw: &str, mac: &str) -> Vec<String> {
    let mut ports = vec![];
    for line in raw.lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() < 2
            || !fields
                .iter()
                .any(|f| normalize_mac(f).as_deref() == Some(mac))
        {
            continue;
        }
        if let Some(port) = fields.last() {
            if normalize_mac(port).is_none() && !ports.iter().any(|p| p == port) {
                ports.push((*port).to_owned());
            }
        }
    }
    ports
}

impl PortableGraph {
    pub async fn query_network(&self, query: GraphQuery) -> Result<GraphQueryResult, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket.call("query_network", json!({"query":query})).await;
        }

        let citations = if let Some(device) = &query.device_name {
            let mut res = self.db.query("SELECT * FROM observation WHERE device_name = $device ORDER BY collected_at DESC LIMIT 10;")
                .bind(("device", device.clone())).await.map_err(|e| e.to_string())?;
            res.take(0).map_err(|e| e.to_string())?
        } else {
            vec![]
        };
        let latest = citations
            .first()
            .and_then(|v: &Value| v.get("collected_at"))
            .and_then(Value::as_str)
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&Utc));
        let mut fresh = latest
            .map(|t| Utc::now() - t <= Duration::minutes(GRAPH_TTL_MINUTES))
            .unwrap_or(false);
        let mut facts = Vec::new();
        if let Some(device) = &query.device_name {
            facts.extend(
                self.select("SELECT * FROM device WHERE name = $value;", device)
                    .await?,
            );
            if router_schema::resource_schema(query.query.trim()).is_ok() {
                let resources = self.router_facts(query.query.trim(), device).await?;
                fresh = !resources.is_empty()
                    && resources.iter().all(|row| {
                        row["observed_at"]
                            .as_str()
                            .and_then(|t| DateTime::parse_from_rfc3339(t).ok())
                            .is_some_and(|t| {
                                let age = Utc::now() - t.with_timezone(&Utc);
                                age >= Duration::zero()
                                    && age <= Duration::minutes(GRAPH_TTL_MINUTES)
                            })
                    });
                facts.extend(resources);
            }
        }
        if let Some(ip) = &query.ip_address {
            facts.extend(
                self.select("SELECT * FROM ip_address WHERE address = $value;", ip)
                    .await?,
            );
        }
        if let Some(vlan) = query.vlan {
            facts.extend(
                self.select("SELECT * FROM vlan WHERE key = $value;", &vlan.to_string())
                    .await?,
            );
        }
        if let Some(acl) = &query.acl {
            facts.extend(
                self.select("SELECT * FROM acl WHERE name = $value;", acl)
                    .await?,
            );
        }
        if facts.is_empty() && !query.query.trim().is_empty() {
            facts.extend(self.select("SELECT * FROM device WHERE string::lowercase(name) CONTAINS string::lowercase($value);", &query.query).await?);
        }
        let relationships = if let Some(device) = &query.device_name {
            self.select(
                "SELECT * FROM graph_edge WHERE from = $value;",
                &record_key(device),
            )
            .await?
        } else {
            vec![]
        };
        let canonical = citations
            .iter()
            .filter_map(|item| item.get("canonical").filter(|v| !v.is_null()).cloned())
            .collect();
        let candidate_devices = if let Some(ip) = &query.ip_address {
            self.devices_for_ip(ip).await?
        } else {
            vec![]
        };
        Ok(GraphQueryResult {
            fresh,
            requires_refresh: !fresh && query.device_name.is_some(),
            facts,
            relationships,
            citations,
            canonical,
            candidate_devices,
        })
    }

    async fn devices_for_ip(&self, ip: &str) -> Result<Vec<Value>, String> {
        let Ok(target) = ip.parse::<Ipv4Addr>() else {
            return Ok(vec![]);
        };
        let mut response = self.db.query("SELECT device_name, canonical, collected_at FROM observation WHERE kind = 'interfaces' ORDER BY collected_at DESC LIMIT 200;")
            .await.map_err(|e| e.to_string())?;
        let records: Vec<Value> = response.take(0).map_err(|e| e.to_string())?;
        let (mut seen, mut candidates) = (HashSet::new(), vec![]);
        for record in records {
            let Some(device) = record.get("device_name").and_then(Value::as_str) else {
                continue;
            };
            let Some(interfaces) = record
                .get("canonical")
                .and_then(|v| v.get("interfaces"))
                .and_then(Value::as_array)
            else {
                continue;
            };
            if !seen.insert(device.to_owned()) {
                continue;
            }
            for intf in interfaces {
                let prefix = intf.get("prefix_len").and_then(Value::as_u64);
                for address in intf
                    .get("ipv4_addresses")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let Some(text) = address.as_str() else {
                        continue;
                    };
                    let (base, inline) = text
                        .split_once('/')
                        .map_or((text, None), |(a, b)| (a, Some(b)));
                    let Some(bits) = inline
                        .and_then(|v| v.parse::<u32>().ok())
                        .or(prefix.map(|p| p as u32))
                        .filter(|p| *p <= 32)
                    else {
                        continue;
                    };
                    let Ok(base_ip) = base.parse::<Ipv4Addr>() else {
                        continue;
                    };
                    let mask = if bits == 0 {
                        0
                    } else {
                        u32::MAX << (32 - bits)
                    };
                    if u32::from(target) & mask == u32::from(base_ip) & mask {
                        candidates.push(json!({"device_name":device,"interface":intf.get("name"),"subnet":format!("{base}/{bits}"),"collected_at":record.get("collected_at")}));
                    }
                }
            }
        }
        Ok(candidates)
    }

    /// Resolve IP/MAC/port matches only from recent committed observations.
    pub async fn find_endpoint(
        &self,
        lookup: EndpointLookup,
        value: &str,
        device: Option<&str>,
    ) -> Result<Value, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call(
                    "find_endpoint",
                    json!({"lookup":lookup,"value":value,"device":device}),
                )
                .await;
        }

        let needle = match lookup {
            EndpointLookup::MacByIp => value
                .parse::<std::net::IpAddr>()
                .map_err(|_| "A valid IP address is required")?
                .to_string(),
            _ => normalize_mac(value).ok_or("A valid MAC address is required")?,
        };
        let kind = if lookup == EndpointLookup::InterfaceByMac {
            "mac_table"
        } else {
            "arp"
        };
        let mut response = self.db.query("SELECT device_name, kind, canonical, raw, collected_at, source_id FROM observation WHERE kind = $kind ORDER BY collected_at DESC LIMIT 200;")
            .bind(("kind",kind)).await.map_err(|e| e.to_string())?;
        let observations: Vec<Value> = response.take(0).map_err(|e| e.to_string())?;
        let (mut seen, mut matches) = (HashSet::new(), vec![]);
        for row in observations {
            let Some(name) = row.get("device_name").and_then(Value::as_str) else {
                continue;
            };
            if device.is_some_and(|d| !d.eq_ignore_ascii_case(name)) {
                continue;
            }
            if lookup != EndpointLookup::InterfaceByMac
                && row
                    .get("canonical")
                    .and_then(|v| v.get("arp_table"))
                    .is_none()
            {
                continue;
            }
            if !seen.insert(name.to_owned()) {
                continue;
            }
            let Some(timestamp) = row.get("collected_at").and_then(Value::as_str) else {
                continue;
            };
            let Ok(timestamp_parsed) = DateTime::parse_from_rfc3339(timestamp) else {
                continue;
            };
            if Utc::now() - timestamp_parsed.with_timezone(&Utc)
                > Duration::minutes(GRAPH_TTL_MINUTES)
            {
                continue;
            }
            if lookup == EndpointLookup::InterfaceByMac {
                if let Some(raw) = row.get("raw").and_then(Value::as_str) {
                    for port in mac_table_ports(raw, &needle) {
                        matches.push(json!({"device_name":name,"mac_address":needle,"interface":port,"collected_at":timestamp,"source_id":row.get("source_id")}));
                    }
                }
            } else if let Some(entries) = row
                .get("canonical")
                .and_then(|v| v.get("arp_table"))
                .and_then(Value::as_array)
            {
                for entry in entries {
                    let ip = entry.get("ip_address").and_then(Value::as_str);
                    let mac = entry
                        .get("mac_address")
                        .and_then(Value::as_str)
                        .and_then(normalize_mac);
                    let matched = match lookup {
                        EndpointLookup::MacByIp => ip == Some(&needle) && mac.is_some(),
                        EndpointLookup::IpByMac => mac.as_deref() == Some(&needle),
                        EndpointLookup::InterfaceByMac => false,
                    };
                    if matched {
                        matches.push(json!({"device_name":name,"ip_address":ip,"mac_address":mac,"interface":entry.get("interface"),"collected_at":timestamp,"source_id":row.get("source_id")}));
                    }
                }
            }
        }
        Ok(
            json!({"query":value,"matches":matches,"found":!matches.is_empty(),"resource":kind,"requires_refresh":matches.is_empty()}),
        )
    }

    pub async fn get_subgraph(&self, request: SubgraphRequest) -> Result<SubgraphResult, String> {
        #[cfg(unix)]
        if let Some(socket) = &self.remote {
            return socket
                .call("get_subgraph", json!({"request":request}))
                .await;
        }

        request.validate()?;
        let mut result = SubgraphResult {
            nodes: vec![],
            edges: vec![],
            missing_roots: vec![],
        };
        let mut visited = BTreeSet::new();
        for root in request.roots.iter().collect::<BTreeSet<_>>() {
            if self
                .select("SELECT * FROM device WHERE name = $value;", root)
                .await?
                .is_empty()
            {
                result.missing_roots.push(root.clone());
            } else {
                visited.insert(record_key(root));
            }
        }
        let kinds: Vec<String> = request
            .relations
            .iter()
            .flat_map(|r| r.kinds())
            .map(|kind| kind.to_owned())
            .collect();
        let mut frontier = visited.clone();
        let mut edge_keys = BTreeSet::new();
        for _ in 0..request.depth {
            if frontier.is_empty() {
                break;
            }
            let mut response = self.db.query("SELECT * FROM graph_edge WHERE kind IN $kinds AND (from IN $frontier OR to IN $frontier) ORDER BY key LIMIT 2001;")
                .bind(("kinds",kinds.clone())).bind(("frontier",frontier.into_iter().collect::<Vec<_>>())).await.map_err(|e|e.to_string())?;
            let edges: Vec<Value> = response.take(0).map_err(|e| e.to_string())?;
            if edges.len() > 2000 {
                return Err("Subgraph exceeds 2000 edges; reduce roots or depth".into());
            }
            frontier = BTreeSet::new();
            for edge in edges {
                for endpoint in ["from", "to"] {
                    if let Some(id) = edge[endpoint].as_str() {
                        if visited.insert(id.to_owned()) {
                            frontier.insert(id.to_owned());
                        }
                    }
                }
                if let Some(key) = edge["key"].as_str() {
                    if edge_keys.insert(key.to_owned()) {
                        result.edges.push(edge);
                    }
                }
            }
            if visited.len() > 1000 || result.edges.len() > 2000 {
                return Err(
                    "Subgraph exceeds 1000 nodes or 2000 edges; reduce roots or depth".into(),
                );
            }
        }
        for table in ["device", "interface", "bgp", "vrf", "route"]
            .into_iter()
            .chain(
                ROUTER_RESOURCES
                    .iter()
                    .map(|resource| resource.table.as_str()),
            )
        {
            let sql=format!("SELECT *, record::id(id) AS traversal_id FROM {table} WHERE record::id(id) IN $ids ORDER BY key;");
            let mut response = self
                .db
                .query(sql)
                .bind(("ids", visited.iter().cloned().collect::<Vec<_>>()))
                .await
                .map_err(|e| e.to_string())?;
            let nodes: Vec<Value> = response.take(0).map_err(|e| e.to_string())?;
            for mut node in nodes {
                let id = node
                    .as_object_mut()
                    .and_then(|n| n.remove("traversal_id"))
                    .unwrap_or(Value::Null);
                result
                    .nodes
                    .push(json!({"node_id":id,"type":table,"record":node}));
            }
        }
        Ok(result)
    }
}
