//! License-safe built-in standard MIB registry and SMIv1/SMIv2 parser.
//!
//! Built-in entries contain standard IETF/IANA OID hierarchy names and metadata derived
//! from public RFC registries (MIB-2 / SNMPv2 / IF-MIB / IP-MIB / TCP-MIB / UDP-MIB /
//! HOST-RESOURCES-MIB / ENTITY-MIB / BRIDGE-MIB / LLDP-MIB / EtherLike-MIB).
//! Custom vendor MIB files dropped by users (`.mib`, `.my`, `.txt`) are parsed into
//! `MibModuleRecord` + `MibObjectRecord` and persisted inside Mikomai's SQLite DB.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MibModuleRecord {
    pub name: String,
    pub vendor: String,
    pub source: String, // "built-in" | "user"
    pub license: String,
    pub object_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MibObjectRecord {
    pub module: String,
    pub symbol: String,
    pub oid: String,
    pub syntax: String,
    pub access: String,
    pub description: String,
    pub vendor: String,
}

/// Built-in standard MIB definitions (OID, symbol, module, syntax, description).
/// Derived strictly from public IETF RFC / IANA standard assignments (no proprietary vendor text).
type RawMibObject<'a> = (&'a str, &'a str, &'a str, &'a str);
type RawMibModule<'a> = (&'a str, &'a str, &'a [RawMibObject<'a>]);

pub fn builtin_mib_modules() -> Vec<(MibModuleRecord, Vec<MibObjectRecord>)> {
    let raw: &[RawMibModule<'_>] = &[
        (
            "SNMPv2-SMI",
            "IETF RFC 2578 (Standard / Permissive)",
            &[
                (
                    "1.3.6.1",
                    "internet",
                    "OBJECT IDENTIFIER",
                    "IETF Internet root",
                ),
                (
                    "1.3.6.1.1",
                    "directory",
                    "OBJECT IDENTIFIER",
                    "OSI directory",
                ),
                (
                    "1.3.6.1.2",
                    "mgmt",
                    "OBJECT IDENTIFIER",
                    "Management subtree",
                ),
                ("1.3.6.1.2.1", "mib-2", "OBJECT IDENTIFIER", "MIB-2 root"),
                (
                    "1.3.6.1.3",
                    "experimental",
                    "OBJECT IDENTIFIER",
                    "Experimental subtree",
                ),
                (
                    "1.3.6.1.4",
                    "private",
                    "OBJECT IDENTIFIER",
                    "Private subtree",
                ),
                (
                    "1.3.6.1.4.1",
                    "enterprises",
                    "OBJECT IDENTIFIER",
                    "IANA enterprise numbers",
                ),
                ("1.3.6.1.6", "snmpV2", "OBJECT IDENTIFIER", "SNMPv2 subtree"),
                (
                    "1.3.6.1.6.3",
                    "snmpModules",
                    "OBJECT IDENTIFIER",
                    "SNMPv2 modules",
                ),
            ],
        ),
        (
            "SNMPv2-MIB",
            "IETF RFC 3418 (Standard / Permissive)",
            &[
                (
                    "1.3.6.1.2.1.1",
                    "system",
                    "OBJECT IDENTIFIER",
                    "System group",
                ),
                (
                    "1.3.6.1.2.1.1.1",
                    "sysDescr",
                    "DisplayString",
                    "System textual description",
                ),
                (
                    "1.3.6.1.2.1.1.2",
                    "sysObjectID",
                    "OBJECT IDENTIFIER",
                    "Vendor authoritative identification",
                ),
                (
                    "1.3.6.1.2.1.1.3",
                    "sysUpTime",
                    "TimeTicks",
                    "Time since management re-init",
                ),
                (
                    "1.3.6.1.2.1.1.4",
                    "sysContact",
                    "DisplayString",
                    "Contact person for managed node",
                ),
                (
                    "1.3.6.1.2.1.1.5",
                    "sysName",
                    "DisplayString",
                    "Administratively assigned node name",
                ),
                (
                    "1.3.6.1.2.1.1.6",
                    "sysLocation",
                    "DisplayString",
                    "Physical location of node",
                ),
                (
                    "1.3.6.1.2.1.1.7",
                    "sysServices",
                    "Integer32",
                    "Services offered by node",
                ),
                (
                    "1.3.6.1.2.1.11",
                    "snmp",
                    "OBJECT IDENTIFIER",
                    "SNMP statistics group",
                ),
                (
                    "1.3.6.1.6.3.15.1.1.4",
                    "usmStatsUnknownEngineIDs",
                    "Counter32",
                    "USM unknown engineID counter",
                ),
            ],
        ),
        (
            "IF-MIB",
            "IETF RFC 2863 (Standard / Permissive)",
            &[
                (
                    "1.3.6.1.2.1.2",
                    "interfaces",
                    "OBJECT IDENTIFIER",
                    "Interfaces group",
                ),
                (
                    "1.3.6.1.2.1.2.1",
                    "ifNumber",
                    "Integer32",
                    "Number of network interfaces",
                ),
                (
                    "1.3.6.1.2.1.2.2",
                    "ifTable",
                    "SEQUENCE OF IfEntry",
                    "Interface table",
                ),
                (
                    "1.3.6.1.2.1.2.2.1.1",
                    "ifIndex",
                    "InterfaceIndex",
                    "Unique interface index",
                ),
                (
                    "1.3.6.1.2.1.2.2.1.2",
                    "ifDescr",
                    "DisplayString",
                    "Interface description",
                ),
                (
                    "1.3.6.1.2.1.2.2.1.3",
                    "ifType",
                    "IANAifType",
                    "Interface type",
                ),
                ("1.3.6.1.2.1.2.2.1.4", "ifMtu", "Integer32", "Interface MTU"),
                (
                    "1.3.6.1.2.1.2.2.1.5",
                    "ifSpeed",
                    "Gauge32",
                    "Estimated bandwidth (bps)",
                ),
                (
                    "1.3.6.1.2.1.2.2.1.6",
                    "ifPhysAddress",
                    "PhysAddress",
                    "Interface MAC/physical address",
                ),
                (
                    "1.3.6.1.2.1.2.2.1.7",
                    "ifAdminStatus",
                    "INTEGER",
                    "Desired state (1=up,2=down,3=testing)",
                ),
                (
                    "1.3.6.1.2.1.2.2.1.8",
                    "ifOperStatus",
                    "INTEGER",
                    "Operational state (1=up,2=down)",
                ),
                (
                    "1.3.6.1.2.1.2.2.1.10",
                    "ifInOctets",
                    "Counter32",
                    "Inbound octets",
                ),
                (
                    "1.3.6.1.2.1.2.2.1.14",
                    "ifInErrors",
                    "Counter32",
                    "Inbound errors",
                ),
                (
                    "1.3.6.1.2.1.2.2.1.16",
                    "ifOutOctets",
                    "Counter32",
                    "Outbound octets",
                ),
                (
                    "1.3.6.1.2.1.2.2.1.20",
                    "ifOutErrors",
                    "Counter32",
                    "Outbound errors",
                ),
                (
                    "1.3.6.1.2.1.31.1.1.1.1",
                    "ifName",
                    "DisplayString",
                    "Interface textual name",
                ),
                (
                    "1.3.6.1.2.1.31.1.1.1.6",
                    "ifHCInOctets",
                    "Counter64",
                    "64-bit inbound octets",
                ),
                (
                    "1.3.6.1.2.1.31.1.1.1.10",
                    "ifHCOutOctets",
                    "Counter64",
                    "64-bit outbound octets",
                ),
                (
                    "1.3.6.1.2.1.31.1.1.1.15",
                    "ifHighSpeed",
                    "Gauge32",
                    "Interface speed (Mbps)",
                ),
                (
                    "1.3.6.1.2.1.31.1.1.1.18",
                    "ifAlias",
                    "DisplayString",
                    "Interface alias/description",
                ),
            ],
        ),
        (
            "IP-MIB",
            "IETF RFC 4293 (Standard / Permissive)",
            &[
                ("1.3.6.1.2.1.4", "ip", "OBJECT IDENTIFIER", "IP group"),
                (
                    "1.3.6.1.2.1.4.1",
                    "ipForwarding",
                    "INTEGER",
                    "IP forwarding enabled",
                ),
                (
                    "1.3.6.1.2.1.4.20",
                    "ipAddrTable",
                    "SEQUENCE OF IpAddrEntry",
                    "IPv4 address table",
                ),
                (
                    "1.3.6.1.2.1.4.20.1.1",
                    "ipAdEntAddr",
                    "IpAddress",
                    "IPv4 address",
                ),
                (
                    "1.3.6.1.2.1.4.20.1.2",
                    "ipAdEntIfIndex",
                    "INTEGER",
                    "Interface index for IPv4 address",
                ),
                (
                    "1.3.6.1.2.1.4.20.1.3",
                    "ipAdEntNetMask",
                    "IpAddress",
                    "Subnet mask",
                ),
                (
                    "1.3.6.1.2.1.4.22",
                    "ipNetToMediaTable",
                    "SEQUENCE OF IpNetToMediaEntry",
                    "ARP table",
                ),
                (
                    "1.3.6.1.2.1.4.22.1.2",
                    "ipNetToMediaPhysAddress",
                    "PhysAddress",
                    "ARP MAC address",
                ),
                (
                    "1.3.6.1.2.1.4.22.1.3",
                    "ipNetToMediaNetAddress",
                    "IpAddress",
                    "ARP IP address",
                ),
                (
                    "1.3.6.1.2.1.4.22.1.4",
                    "ipNetToMediaType",
                    "INTEGER",
                    "ARP entry type",
                ),
            ],
        ),
        (
            "IP-FORWARD-MIB",
            "IETF RFC 4292 (Standard / Permissive)",
            &[
                (
                    "1.3.6.1.2.1.4.24.4",
                    "ipCidrRouteTable",
                    "SEQUENCE OF IpCidrRouteEntry",
                    "IPv4 CIDR route table",
                ),
                (
                    "1.3.6.1.2.1.4.24.4.1.1",
                    "ipCidrRouteDest",
                    "IpAddress",
                    "Route destination",
                ),
                (
                    "1.3.6.1.2.1.4.24.4.1.2",
                    "ipCidrRouteMask",
                    "IpAddress",
                    "Route mask",
                ),
                (
                    "1.3.6.1.2.1.4.24.4.1.4",
                    "ipCidrRouteNextHop",
                    "IpAddress",
                    "Route next hop",
                ),
                (
                    "1.3.6.1.2.1.4.24.4.1.5",
                    "ipCidrRouteIfIndex",
                    "Integer32",
                    "Route outgoing interface index",
                ),
                (
                    "1.3.6.1.2.1.4.24.4.1.7",
                    "ipCidrRouteProto",
                    "INTEGER",
                    "Routing protocol",
                ),
                (
                    "1.3.6.1.2.1.4.24.7",
                    "inetCidrRouteTable",
                    "SEQUENCE OF InetCidrRouteEntry",
                    "IPv4/IPv6 CIDR route table",
                ),
            ],
        ),
        (
            "TCP-MIB",
            "IETF RFC 4022 (Standard / Permissive)",
            &[
                ("1.3.6.1.2.1.6", "tcp", "OBJECT IDENTIFIER", "TCP group"),
                (
                    "1.3.6.1.2.1.6.9",
                    "tcpCurrEstab",
                    "Gauge32",
                    "Established TCP connections",
                ),
            ],
        ),
        (
            "UDP-MIB",
            "IETF RFC 4113 (Standard / Permissive)",
            &[
                ("1.3.6.1.2.1.7", "udp", "OBJECT IDENTIFIER", "UDP group"),
                (
                    "1.3.6.1.2.1.7.1",
                    "udpInDatagrams",
                    "Counter32",
                    "Inbound UDP datagrams",
                ),
                (
                    "1.3.6.1.2.1.7.4",
                    "udpOutDatagrams",
                    "Counter32",
                    "Outbound UDP datagrams",
                ),
            ],
        ),
        (
            "HOST-RESOURCES-MIB",
            "IETF RFC 2790 (Standard / Permissive)",
            &[
                (
                    "1.3.6.1.2.1.25.1.1",
                    "hrSystemUptime",
                    "TimeTicks",
                    "Host OS uptime",
                ),
                (
                    "1.3.6.1.2.1.25.3.3.1.2",
                    "hrProcessorLoad",
                    "Integer32",
                    "CPU load percentage",
                ),
                (
                    "1.3.6.1.2.1.25.2.3.1.5",
                    "hrStorageSize",
                    "Integer32",
                    "Storage/memory size",
                ),
                (
                    "1.3.6.1.2.1.25.2.3.1.6",
                    "hrStorageUsed",
                    "Integer32",
                    "Storage/memory used",
                ),
            ],
        ),
        (
            "ENTITY-MIB",
            "IETF RFC 6933 (Standard / Permissive)",
            &[
                (
                    "1.3.6.1.2.1.47.1.1.1.1.2",
                    "entPhysicalDescr",
                    "SnmpAdminString",
                    "Physical entity description",
                ),
                (
                    "1.3.6.1.2.1.47.1.1.1.1.7",
                    "entPhysicalName",
                    "SnmpAdminString",
                    "Physical entity name",
                ),
                (
                    "1.3.6.1.2.1.47.1.1.1.1.11",
                    "entPhysicalSerialNum",
                    "SnmpAdminString",
                    "Serial number",
                ),
                (
                    "1.3.6.1.2.1.47.1.1.1.1.13",
                    "entPhysicalModelName",
                    "SnmpAdminString",
                    "Model name",
                ),
            ],
        ),
        (
            "BRIDGE-MIB",
            "IETF RFC 4188 (Standard / Permissive)",
            &[
                (
                    "1.3.6.1.2.1.17.4.3.1.1",
                    "dot1dTpFdbAddress",
                    "MacAddress",
                    "Learned MAC address",
                ),
                (
                    "1.3.6.1.2.1.17.4.3.1.2",
                    "dot1dTpFdbPort",
                    "Integer32",
                    "Bridge port number",
                ),
                (
                    "1.3.6.1.2.1.17.4.3.1.3",
                    "dot1dTpFdbStatus",
                    "INTEGER",
                    "FDB entry status",
                ),
            ],
        ),
        (
            "LLDP-MIB",
            "IEEE 802.1AB (Standard / Permissive)",
            &[
                (
                    "1.0.8802.1.1.2.1.4.1.1.5",
                    "lldpRemChassisId",
                    "LldpChassisId",
                    "Remote chassis ID",
                ),
                (
                    "1.0.8802.1.1.2.1.4.1.1.7",
                    "lldpRemPortId",
                    "LldpPortId",
                    "Remote port ID",
                ),
                (
                    "1.0.8802.1.1.2.1.4.1.1.8",
                    "lldpRemPortDesc",
                    "SnmpAdminString",
                    "Remote port description",
                ),
                (
                    "1.0.8802.1.1.2.1.4.1.1.9",
                    "lldpRemSysName",
                    "SnmpAdminString",
                    "Remote system name",
                ),
                (
                    "1.0.8802.1.1.2.1.4.1.1.10",
                    "lldpRemSysDesc",
                    "SnmpAdminString",
                    "Remote system description",
                ),
            ],
        ),
        (
            "EtherLike-MIB",
            "IETF RFC 3635 (Standard / Permissive)",
            &[
                (
                    "1.3.6.1.2.1.10.7.2.1.19",
                    "dot3StatsDuplexStatus",
                    "INTEGER",
                    "Ethernet duplex status",
                ),
                (
                    "1.3.6.1.2.1.10.7.2.1.3",
                    "dot3StatsFCSErrors",
                    "Counter32",
                    "FCS error count",
                ),
            ],
        ),
    ];

    let mut out = Vec::new();
    for (name, license, objs) in raw {
        let objects: Vec<MibObjectRecord> = objs
            .iter()
            .map(|(oid, symbol, syntax, desc)| MibObjectRecord {
                module: (*name).into(),
                symbol: (*symbol).into(),
                oid: (*oid).into(),
                syntax: (*syntax).into(),
                access: "read-only".into(),
                description: (*desc).into(),
                vendor: "standard".into(),
            })
            .collect();
        let module = MibModuleRecord {
            name: (*name).into(),
            vendor: "standard".into(),
            source: "built-in".into(),
            license: (*license).into(),
            object_count: objects.len(),
        };
        out.push((module, objects));
    }
    out
}

/// Resolve an OID symbol name (e.g. `"sysDescr"` or `"IF-MIB::ifName"`) using built-in + extra records.
pub fn resolve_symbol_to_oid(input: &str, objects: &[MibObjectRecord]) -> Option<String> {
    let trimmed = input.trim().trim_start_matches('.');
    if trimmed
        .split('.')
        .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
        && trimmed.contains('.')
    {
        return Some(trimmed.to_string());
    }
    if let Some((module, sym)) = trimmed.split_once("::") {
        let sym_base = sym.split('.').next().unwrap_or(sym);
        let suffix = sym.strip_prefix(sym_base).unwrap_or("");
        if let Some(obj) = objects.iter().find(|o| {
            o.module.eq_ignore_ascii_case(module) && o.symbol.eq_ignore_ascii_case(sym_base)
        }) {
            return Some(format!("{}{}", obj.oid, suffix));
        }
    }
    let sym_base = trimmed.split('.').next().unwrap_or(trimmed);
    let suffix = trimmed.strip_prefix(sym_base).unwrap_or("");
    if let Some(obj) = objects
        .iter()
        .find(|o| o.symbol.eq_ignore_ascii_case(sym_base))
    {
        return Some(format!("{}{}", obj.oid, suffix));
    }
    None
}

/// Translate a numeric OID into `MODULE::symbol.index` using longest-prefix match.
pub fn translate_oid(oid: &str, objects: &[MibObjectRecord]) -> Option<String> {
    let clean = oid.trim().trim_start_matches('.');
    let best = objects
        .iter()
        .filter(|o| clean == o.oid || clean.starts_with(&format!("{}.", o.oid)))
        .max_by_key(|o| o.oid.len())?;
    let suffix = clean.strip_prefix(&best.oid).unwrap_or("");
    Some(format!("{}::{}{}", best.module, best.symbol, suffix))
}

/// Parse an SMIv1/SMIv2 MIB text file (`.mib`, `.my`, `.txt`) into a `MibModuleRecord` and `MibObjectRecord` list.
/// Resolves symbolic parent OIDs transitively against built-in standard roots and intra-module definitions.
pub fn parse_mib_text(
    text: &str,
    fallback_name: &str,
    vendor: &str,
) -> Result<(MibModuleRecord, Vec<MibObjectRecord>), String> {
    let mod_re = Regex::new(r"(?m)^\s*([A-Za-z][A-Za-z0-9_-]*)\s+DEFINITIONS\s*::=\s*BEGIN")
        .map_err(|e| e.to_string())?;
    let module_name = mod_re
        .captures(text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .unwrap_or_else(|| fallback_name.to_string());

    // Strip `-- ...` line comments
    let cleaned: String = text
        .lines()
        .map(|line| {
            if let Some(idx) = line.find("--") {
                &line[..idx]
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");

    let mut symbols: HashMap<String, String> = HashMap::new();
    symbols.insert("iso".into(), "1".into());
    symbols.insert("org".into(), "1.3".into());
    symbols.insert("dod".into(), "1.3.6".into());
    symbols.insert("internet".into(), "1.3.6.1".into());
    symbols.insert("mgmt".into(), "1.3.6.1.2".into());
    symbols.insert("mib-2".into(), "1.3.6.1.2.1".into());
    symbols.insert("experimental".into(), "1.3.6.1.3".into());
    symbols.insert("private".into(), "1.3.6.1.4".into());
    symbols.insert("enterprises".into(), "1.3.6.1.4.1".into());
    symbols.insert("snmpV2".into(), "1.3.6.1.6".into());
    symbols.insert("snmpModules".into(), "1.3.6.1.6.3".into());
    for (_, objs) in builtin_mib_modules() {
        for obj in objs {
            symbols.entry(obj.symbol).or_insert(obj.oid);
        }
    }

    // Collect OBJECT IDENTIFIER, OBJECT-IDENTITY, MODULE-IDENTITY, OBJECT-TYPE assignments.
    let obj_type_re = Regex::new(
        r"(?s)\b([a-zA-Z][a-zA-Z0-9_-]*)\s+(?:OBJECT-TYPE|OBJECT-IDENTITY|MODULE-IDENTITY|NOTIFICATION-TYPE)(.*?)::=\s*\{\s*([^}]+?)\s*\}",
    )
    .map_err(|e| e.to_string())?;
    let oid_re = Regex::new(
        r"(?m)^\s*([a-zA-Z][a-zA-Z0-9_-]*)\s+OBJECT\s+IDENTIFIER\s*::=\s*\{\s*([^}]+?)\s*\}",
    )
    .map_err(|e| e.to_string())?;
    let syntax_re = Regex::new(r"(?m)\bSYNTAX\s+([^\n]+)").map_err(|e| e.to_string())?;
    let access_re =
        Regex::new(r"(?m)\b(?:MAX-ACCESS|ACCESS)\s+([a-zA-Z0-9_-]+)").map_err(|e| e.to_string())?;
    let desc_re = Regex::new(r#"(?s)\bDESCRIPTION\s*"([^"]*)""#).map_err(|e| e.to_string())?;

    struct Pending {
        symbol: String,
        parent: String,
        sub_ids: Vec<String>,
        syntax: String,
        access: String,
        description: String,
    }
    let mut pending: Vec<Pending> = Vec::new();
    let parse_assign = |rhs: &str| -> Option<(String, Vec<String>)> {
        let tokens: Vec<&str> = rhs.split_whitespace().collect();
        if tokens.len() < 2 {
            return None;
        }
        let parent = tokens[0].to_string();
        let sub_ids: Vec<String> = tokens[1..]
            .iter()
            .filter_map(|t| {
                if t.chars().all(|c| c.is_ascii_digit()) {
                    Some((*t).to_string())
                } else if let (Some(a), Some(b)) = (t.find('('), t.find(')')) {
                    let num = &t[a + 1..b];
                    if num.chars().all(|c| c.is_ascii_digit()) && !num.is_empty() {
                        Some(num.to_string())
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .collect();
        if sub_ids.is_empty() {
            return None;
        }
        Some((parent, sub_ids))
    };

    for cap in oid_re.captures_iter(&cleaned) {
        let sym = cap[1].to_string();
        if let Some((parent, sub_ids)) = parse_assign(&cap[2]) {
            pending.push(Pending {
                symbol: sym,
                parent,
                sub_ids,
                syntax: "OBJECT IDENTIFIER".into(),
                access: "not-accessible".into(),
                description: String::new(),
            });
        }
    }
    for cap in obj_type_re.captures_iter(&cleaned) {
        let sym = cap[1].to_string();
        let body = &cap[2];
        if let Some((parent, sub_ids)) = parse_assign(&cap[3]) {
            let syntax = syntax_re
                .captures(body)
                .map(|c| c[1].trim().to_string())
                .unwrap_or_default();
            let access = access_re
                .captures(body)
                .map(|c| c[1].trim().to_string())
                .unwrap_or_else(|| "read-only".into());
            let description = desc_re
                .captures(body)
                .map(|c| c[1].split_whitespace().collect::<Vec<_>>().join(" "))
                .unwrap_or_default();
            pending.push(Pending {
                symbol: sym,
                parent,
                sub_ids,
                syntax,
                access,
                description,
            });
        }
    }

    // Resolve OIDs iteratively (handles forward references within the same MIB file).
    let mut resolved: Vec<MibObjectRecord> = Vec::new();
    let mut remaining = pending;
    for _ in 0..8 {
        if remaining.is_empty() {
            break;
        }
        let mut next_round = Vec::new();
        let mut progressed = false;
        for item in remaining {
            if let Some(parent_oid) = symbols.get(&item.parent).cloned() {
                let full_oid = format!("{}.{}", parent_oid, item.sub_ids.join("."));
                symbols.insert(item.symbol.clone(), full_oid.clone());
                resolved.push(MibObjectRecord {
                    module: module_name.clone(),
                    symbol: item.symbol,
                    oid: full_oid,
                    syntax: item.syntax,
                    access: item.access,
                    description: item.description,
                    vendor: vendor.to_string(),
                });
                progressed = true;
            } else {
                next_round.push(item);
            }
        }
        remaining = next_round;
        if !progressed {
            break;
        }
    }

    if resolved.is_empty() {
        return Err(format!(
            "MIB ファイルから有効な OID 定義を抽出できませんでした: {module_name}"
        ));
    }

    let module = MibModuleRecord {
        name: module_name,
        vendor: vendor.to_string(),
        source: "user".into(),
        license: "user-provided".into(),
        object_count: resolved.len(),
    };
    Ok((module, resolved))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_mibs_include_core_ietf_modules() {
        let mods = builtin_mib_modules();
        let names: Vec<&str> = mods.iter().map(|(m, _)| m.name.as_str()).collect();
        for required in ["SNMPv2-SMI", "SNMPv2-MIB", "IF-MIB", "IP-MIB", "LLDP-MIB"] {
            assert!(names.contains(&required), "missing {required}");
        }
        let all_objs: Vec<MibObjectRecord> = mods.into_iter().flat_map(|(_, o)| o).collect();
        assert_eq!(
            resolve_symbol_to_oid("sysDescr.0", &all_objs).as_deref(),
            Some("1.3.6.1.2.1.1.1.0")
        );
        assert_eq!(
            translate_oid("1.3.6.1.2.1.1.1.0", &all_objs).as_deref(),
            Some("SNMPv2-MIB::sysDescr.0")
        );
    }

    #[test]
    fn parses_vendor_mib_file_with_chained_oids() {
        let sample = r#"
        EXAMPLE-VENDOR-MIB DEFINITIONS ::= BEGIN
        exampleVendor OBJECT IDENTIFIER ::= { enterprises 99999 }
        exampleSystem OBJECT IDENTIFIER ::= { exampleVendor 1 }

        exampleCpuTemp OBJECT-TYPE
            SYNTAX Integer32
            MAX-ACCESS read-only
            STATUS current
            DESCRIPTION "Current chassis temperature in Celsius."
            ::= { exampleSystem 2 }
        END
        "#;
        let (module, objects) = parse_mib_text(sample, "fallback", "example").unwrap();
        assert_eq!(module.name, "EXAMPLE-VENDOR-MIB");
        assert_eq!(module.source, "user");
        let temp = objects
            .iter()
            .find(|o| o.symbol == "exampleCpuTemp")
            .unwrap();
        assert_eq!(temp.oid, "1.3.6.1.4.1.99999.1.2");
        assert_eq!(temp.syntax, "Integer32");
    }
}
