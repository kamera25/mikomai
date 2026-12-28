//! Lightweight Rust port of Cisco IOS config parsing and mock conversion
//! targeting OpenConfig (primary) plus legacy Arista / Juniper text rendering.
//!
//! This replaces the removed Python/Jinja2 `convert_cisco_config` helper so
//! OpenConfig-based conversion can evolve purely in Rust without Jinja2.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Target format for Cisco IOS configuration conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetFormat {
    /// OpenConfig-aligned intermediate JSON representation (primary target).
    #[default]
    OpenConfig,
    /// Arista EOS CLI text mock rendering (ported from `arista.j2`).
    Arista,
    /// Juniper Junos set-command mock rendering (ported from `juniper.j2`).
    Juniper,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ParsedInterface {
    pub name: String,
    pub description: Option<String>,
    pub ip_address: Option<String>,
    pub netmask: Option<String>,
    pub cidr: u8,
    pub shutdown: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedStaticRoute {
    pub prefix: String,
    pub mask: String,
    pub cidr: u8,
    pub next_hop: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ParsedCiscoConfig {
    pub hostname: Option<String>,
    pub dns_servers: Vec<String>,
    pub ntp_servers: Vec<String>,
    pub interfaces: Vec<ParsedInterface>,
    pub routes: Vec<ParsedStaticRoute>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversionResult {
    pub success: bool,
    pub target_format: TargetFormat,
    pub converted_config: String,
    pub openconfig: Value,
    pub error: Option<String>,
}

/// Convert a dotted-decimal subnet mask to a CIDR prefix length (defaults to 24).
pub fn ip_mask_to_cidr(mask: &str) -> u8 {
    let mut parts = mask.split('.');
    let mut total = 0u32;
    let mut count = 0usize;
    for part in parts.by_ref() {
        let Ok(octet) = part.parse::<u8>() else {
            return 24;
        };
        total += octet.count_ones();
        count += 1;
    }
    if count == 4 {
        total as u8
    } else {
        24
    }
}

/// Parse the subset of Cisco IOS configuration previously extracted by
/// `config_helper.py::parse_cisco_config`.
pub fn parse_cisco_config(config_text: &str) -> ParsedCiscoConfig {
    let mut parsed = ParsedCiscoConfig::default();
    let mut current: Option<ParsedInterface> = None;

    for raw_line in config_text.lines() {
        let trimmed = raw_line.trim();
        let is_indented = raw_line.starts_with(' ') || raw_line.starts_with('\t');

        if !is_indented {
            if let Some(intf) = current.take() {
                parsed.interfaces.push(intf);
            }

            if let Some(rest) = raw_line.strip_prefix("hostname ") {
                if let Some(name) = rest.split_whitespace().next() {
                    parsed.hostname = Some(name.to_owned());
                }
            } else if let Some(rest) = raw_line.strip_prefix("ip name-server ") {
                parsed
                    .dns_servers
                    .extend(rest.split_whitespace().map(str::to_owned));
            } else if let Some(rest) = raw_line.strip_prefix("ntp server ") {
                if let Some(server) = rest.split_whitespace().next() {
                    parsed.ntp_servers.push(server.to_owned());
                }
            } else if let Some(rest) = raw_line.strip_prefix("interface ") {
                if let Some(name) = rest.split_whitespace().next() {
                    current = Some(ParsedInterface {
                        name: name.to_owned(),
                        description: None,
                        ip_address: None,
                        netmask: None,
                        cidr: 24,
                        shutdown: false,
                    });
                }
            } else if let Some(rest) = raw_line.strip_prefix("ip route ") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if parts.len() >= 3 {
                    let prefix = parts[0].to_owned();
                    let mask = parts[1].to_owned();
                    let next_hop = parts[2].to_owned();
                    let cidr = ip_mask_to_cidr(&mask);
                    parsed.routes.push(ParsedStaticRoute {
                        prefix,
                        mask,
                        cidr,
                        next_hop,
                    });
                }
            }
            continue;
        }

        if let Some(intf) = current.as_mut() {
            if let Some(desc) = trimmed.strip_prefix("description ") {
                intf.description = Some(desc.to_owned());
            } else if let Some(rest) = trimmed.strip_prefix("ip address ") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if parts.len() >= 2 {
                    intf.ip_address = Some(parts[0].to_owned());
                    intf.netmask = Some(parts[1].to_owned());
                    intf.cidr = ip_mask_to_cidr(parts[1]);
                }
            } else if trimmed == "shutdown" {
                intf.shutdown = true;
            } else if trimmed == "no shutdown" {
                intf.shutdown = false;
            }
        }
    }

    if let Some(intf) = current {
        parsed.interfaces.push(intf);
    }

    parsed
}

/// Build a mock OpenConfig-aligned JSON payload from a parsed Cisco config.
pub fn to_openconfig_mock(parsed: &ParsedCiscoConfig) -> Value {
    let mut system = serde_json::Map::new();
    if let Some(hostname) = &parsed.hostname {
        system.insert("config".into(), json!({ "hostname": hostname }));
    }
    if !parsed.dns_servers.is_empty() {
        let servers: Vec<Value> = parsed
            .dns_servers
            .iter()
            .map(|address| json!({ "address": address }))
            .collect();
        system.insert("dns".into(), json!({ "servers": { "server": servers } }));
    }
    if !parsed.ntp_servers.is_empty() {
        let servers: Vec<Value> = parsed
            .ntp_servers
            .iter()
            .map(|address| json!({ "address": address }))
            .collect();
        system.insert("ntp".into(), json!({ "servers": { "server": servers } }));
    }

    let interfaces: Vec<Value> = parsed
        .interfaces
        .iter()
        .map(|intf| {
            let mut config = serde_json::Map::new();
            config.insert("name".into(), json!(intf.name));
            config.insert("enabled".into(), json!(!intf.shutdown));
            if let Some(description) = &intf.description {
                config.insert("description".into(), json!(description));
            }
            let mut entry = json!({
                "name": intf.name,
                "config": config,
            });
            if let Some(ip) = &intf.ip_address {
                entry["subinterfaces"] = json!({
                    "subinterface": [{
                        "index": 0,
                        "openconfig-if-ip:ipv4": {
                            "addresses": {
                                "address": [{
                                    "ip": ip,
                                    "config": {
                                        "ip": ip,
                                        "prefix-length": intf.cidr,
                                    }
                                }]
                            }
                        }
                    }]
                });
            }
            entry
        })
        .collect();

    let static_routes: Vec<Value> = parsed
        .routes
        .iter()
        .map(|route| {
            json!({
                "prefix": format!("{}/{}", route.prefix, route.cidr),
                "next-hops": {
                    "next-hop": [{
                        "index": "0",
                        "config": {
                            "next-hop": route.next_hop,
                        }
                    }]
                }
            })
        })
        .collect();

    json!({
        "openconfig-system:system": system,
        "openconfig-interfaces:interfaces": {
            "interface": interfaces,
        },
        "openconfig-network-instance:network-instances": {
            "network-instance": [{
                "name": "DEFAULT",
                "protocols": {
                    "protocol": [{
                        "identifier": "STATIC",
                        "name": "DEFAULT",
                        "static-routes": {
                            "static": static_routes,
                        }
                    }]
                }
            }]
        }
    })
}

fn render_arista(parsed: &ParsedCiscoConfig) -> String {
    let mut out = String::new();
    if let Some(hostname) = &parsed.hostname {
        out.push_str(&format!("hostname {hostname}\n"));
    }
    for dns in &parsed.dns_servers {
        out.push_str(&format!("ip name-server {dns}\n"));
    }
    for ntp in &parsed.ntp_servers {
        out.push_str(&format!("ntp server {ntp}\n"));
    }
    for intf in &parsed.interfaces {
        out.push_str(&format!("interface {}\n", intf.name));
        if let Some(description) = &intf.description {
            out.push_str(&format!("   description {description}\n"));
        }
        if let Some(ip) = &intf.ip_address {
            out.push_str(&format!("   ip address {ip}/{}\n", intf.cidr));
        }
        if intf.shutdown {
            out.push_str("   shutdown\n");
        } else {
            out.push_str("   no shutdown\n");
        }
        out.push_str("!\n");
    }
    for route in &parsed.routes {
        out.push_str(&format!(
            "ip route {}/{} {}\n",
            route.prefix, route.cidr, route.next_hop
        ));
    }
    out
}

fn render_juniper(parsed: &ParsedCiscoConfig) -> String {
    let mut out = String::new();
    if let Some(hostname) = &parsed.hostname {
        out.push_str(&format!("set system host-name {hostname}\n"));
    }
    for dns in &parsed.dns_servers {
        out.push_str(&format!("set system name-server {dns}\n"));
    }
    for ntp in &parsed.ntp_servers {
        out.push_str(&format!("set system ntp server {ntp}\n"));
    }
    for intf in &parsed.interfaces {
        if let Some(ip) = &intf.ip_address {
            out.push_str(&format!(
                "set interfaces {} unit 0 family inet address {}/{}\n",
                intf.name, ip, intf.cidr
            ));
        }
        if let Some(description) = &intf.description {
            out.push_str(&format!(
                "set interfaces {} description \"{description}\"\n",
                intf.name
            ));
        }
        if intf.shutdown {
            out.push_str(&format!("set interfaces {} disable\n", intf.name));
        } else {
            out.push_str(&format!("delete interfaces {} disable\n", intf.name));
        }
    }
    for route in &parsed.routes {
        out.push_str(&format!(
            "set routing-options static route {}/{} next-hop {}\n",
            route.prefix, route.cidr, route.next_hop
        ));
    }
    out
}

/// Parse Cisco IOS configuration and render it as OpenConfig JSON (default) or
/// a legacy vendor text mock.
pub fn convert_cisco_config_mock(config_text: &str, target: TargetFormat) -> ConversionResult {
    let parsed = parse_cisco_config(config_text);
    let openconfig = to_openconfig_mock(&parsed);
    let converted_config = match target {
        TargetFormat::OpenConfig => {
            serde_json::to_string_pretty(&openconfig).unwrap_or_else(|_| "{}".to_owned())
        }
        TargetFormat::Arista => render_arista(&parsed),
        TargetFormat::Juniper => render_juniper(&parsed),
    };
    ConversionResult {
        success: true,
        target_format: target,
        converted_config,
        openconfig,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
hostname RouterA
ip name-server 8.8.8.8 1.1.1.1
ntp server 192.0.2.10
interface GigabitEthernet0/0
 description Uplink
 ip address 192.168.1.1 255.255.255.0
 no shutdown
interface GigabitEthernet0/1
 description Unused
 shutdown
ip route 0.0.0.0 0.0.0.0 192.168.1.254
";

    #[test]
    fn converts_cisco_to_openconfig_mock() {
        let res = convert_cisco_config_mock(SAMPLE, TargetFormat::OpenConfig);
        assert!(res.success);
        assert_eq!(
            res.openconfig["openconfig-system:system"]["config"]["hostname"],
            "RouterA"
        );
        assert_eq!(
            res.openconfig["openconfig-interfaces:interfaces"]["interface"][0]["subinterfaces"]
                ["subinterface"][0]["openconfig-if-ip:ipv4"]["addresses"]["address"][0]["config"]
                ["prefix-length"],
            24
        );
        assert_eq!(
            res.openconfig["openconfig-network-instance:network-instances"]["network-instance"][0]
                ["protocols"]["protocol"][0]["static-routes"]["static"][0]["prefix"],
            "0.0.0.0/0"
        );
    }

    #[test]
    fn converts_cisco_to_arista_and_juniper_without_none_ip() {
        let arista = convert_cisco_config_mock(SAMPLE, TargetFormat::Arista);
        assert!(arista.converted_config.contains("hostname RouterA"));
        assert!(arista
            .converted_config
            .contains("ip address 192.168.1.1/24"));
        assert!(arista
            .converted_config
            .contains("ip route 0.0.0.0/0 192.168.1.254"));

        let juniper = convert_cisco_config_mock(SAMPLE, TargetFormat::Juniper);
        assert!(juniper
            .converted_config
            .contains("set system host-name RouterA"));
        assert!(juniper.converted_config.contains(
            "set interfaces GigabitEthernet0/0 unit 0 family inet address 192.168.1.1/24"
        ));
        assert!(!juniper.converted_config.contains("None"));
        assert!(juniper
            .converted_config
            .contains("set interfaces GigabitEthernet0/1 disable"));
    }
}
