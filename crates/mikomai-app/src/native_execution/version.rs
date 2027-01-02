//! `show version` parser, graph DB ingestion, and latest-system-info lookup
//! for connecting saved device observations into port accommodation diagrams.

use super::commands::sanitize_terminal_output;
use crate::error::{AppError, AppResult};
use crate::graph_port::{GraphDataKind, GraphIngestInput};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedSystemInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serial: Option<String>,
}

impl ParsedSystemInfo {
    pub fn to_canonical_json(&self) -> Value {
        json!({
            "hostname": self.hostname,
            "vendor": self.vendor,
            "model": self.model,
            "version": self.version,
            "serial": self.serial,
        })
    }

    pub fn from_canonical_json(value: &Value) -> Self {
        let non_empty = |obj: &Value, key: &str| {
            obj.get(key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        };
        let sys0 = value
            .get("system")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .unwrap_or(&Value::Null);
        let meta = value.get("metadata").unwrap_or(&Value::Null);
        Self {
            hostname: non_empty(value, "hostname").or_else(|| non_empty(sys0, "name")),
            vendor: non_empty(value, "vendor").or_else(|| non_empty(meta, "os_type")),
            model: non_empty(value, "model").or_else(|| non_empty(sys0, "model")),
            version: non_empty(value, "version").or_else(|| non_empty(sys0, "software_version")),
            serial: non_empty(value, "serial").or_else(|| non_empty(sys0, "serial")),
        }
    }
}

fn capture_first(text: &str, patterns: &[&str]) -> Option<String> {
    for pattern in patterns {
        let Ok(re) = regex::Regex::new(pattern) else {
            continue;
        };
        if let Some(m) = re.captures(text).and_then(|c| c.get(1)) {
            let value = m.as_str().trim().trim_matches('"');
            if !value.is_empty() {
                return Some(value.to_owned());
            }
        }
    }
    None
}

fn infer_vendor(text: &str, device_type: Option<&str>, model: Option<&str>) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let dt = device_type.unwrap_or("").to_ascii_lowercase();
    let m = model.unwrap_or("").to_ascii_lowercase();
    if dt.contains("yamaha")
        || m.starts_with("rtx")
        || m.starts_with("nvr")
        || m.starts_with("swx")
        || lower.contains("yamaha")
    {
        Some("Yamaha".into())
    } else if dt.contains("fujitsu")
        || m.starts_with("si-r")
        || m.starts_with("f220")
        || lower.contains("fujitsu")
        || lower.contains("si-r")
    {
        Some("Fujitsu".into())
    } else if dt.contains("nec")
        || m.starts_with("ix")
        || lower.contains("nec portable internetwork")
    {
        Some("NEC".into())
    } else if dt.contains("allied") || m.starts_with("at-") || lower.contains("allied telesis") {
        Some("Allied Telesis".into())
    } else if dt.contains("alaxala") || m.starts_with("ax") || lower.contains("alaxala") {
        Some("Alaxala".into())
    } else if dt.contains("apresia") || m.starts_with("apresia") || lower.contains("apresia") {
        Some("Apresia".into())
    } else if dt.contains("buffalo") || m.starts_with("vr-u") || m.starts_with("bs-gs") {
        Some("Buffalo".into())
    } else if dt.contains("cisco") || lower.contains("cisco ios") || lower.contains("cisco nexus") {
        Some("Cisco".into())
    } else {
        None
    }
}

/// Extract structured system metadata (hostname, vendor, model, version, serial)
/// from raw `show version` output across common Japanese enterprise vendors and Cisco.
pub fn parse_show_version(raw: &str, device_type: Option<&str>) -> ParsedSystemInfo {
    let clean = sanitize_terminal_output(raw);

    let hostname = capture_first(
        &clean,
        &[
            r"(?im)^\s*([A-Za-z0-9._-]+)\s+uptime\s+is\b",
            r"(?im)^\s*(?:hostname|device\s*name|system\s*name)\s*[:=]\s*([A-Za-z0-9._-]+)",
        ],
    );

    let mut model = capture_first(
        &clean,
        &[
            // Yamaha: "RTX1210 Rev.14.01.42 ..." / "NVR510 Rev.15.01.20 ..." / "SWX2310-28GT Rev.2.04.14"
            r"(?im)^\s*((?:RTX|NVR|SWX|WLX|FWX|YSL)[A-Za-z0-9-]+)\s+Rev\.?\s*\S+",
            // Fujitsu Si-R / F220
            r"(?im)\b(Si-R\s*[A-Za-z0-9-]+|F220)\b",
            // NEC IX
            r"(?im)\b(IX\d{4}[A-Za-z0-9-]*)\b",
            // Allied Telesis / Alaxala / Apresia / Buffalo
            r"(?im)\b(AT-(?:x|GS)[A-Za-z0-9-]+|AX\d{4}[A-Za-z0-9-]*|ApresiaNP[A-Za-z0-9-]+|VR-U\d+[A-Za-z0-9-]*|BS-GS\d+[A-Za-z0-9-]*)\b",
            // Cisco IOS / Catalyst / ISR
            r"(?im)^\s*cisco\s+([A-Za-z0-9][A-Za-z0-9._/-]+)\s+\([^)]+\)\s+processor",
            r"(?im)^\s*Model\s+[Nn]umber\s*:\s*([A-Za-z0-9._/-]+)",
            r"(?im)^\s*Hardware\s*:\s*([A-Za-z0-9._/-]+)",
            // Generic key-value
            r"(?im)^\s*(?:Model|Product(?:\s+Name)?|Chassis)\s*[:=]\s*([A-Za-z0-9][A-Za-z0-9._ -]{1,48})$",
        ],
    );

    // Fall back to matching any known model name from the port catalog.
    if model.is_none() {
        let catalog = mikomai_topology::port_diagram::PortCatalog::builtin();
        if let Some(entry) = catalog.find_model(&clean) {
            model = Some(entry.model.clone());
        }
    }

    let version = capture_first(
        &clean,
        &[
            r"(?im)\bRev\.?\s*([0-9]+\.[0-9]+[^\s,)]*)",
            r"(?im)\bVersion\s+([0-9][A-Za-z0-9.()_-]*)",
            r"(?im)^\s*(?:Software|Firmware|OS)\s+Version\s*[:=]\s*([^\s,]+)",
        ],
    );

    let serial = capture_first(
        &clean,
        &[
            r"(?im)Processor\s+board\s+ID\s+([A-Za-z0-9-]+)",
            r"(?im)System\s+Serial\s+Number\s*:\s*([A-Za-z0-9-]+)",
            r"(?im)Serial\s+(?:Number|No\.?)\s*[:=]\s*([A-Za-z0-9-]+)",
        ],
    );

    let vendor = infer_vendor(&clean, device_type, model.as_deref());

    ParsedSystemInfo {
        hostname,
        vendor,
        model,
        version,
        serial,
    }
}

/// Persist a `show version` observation into the SQLite graph DB under `kind = "system"`.
pub fn ingest_show_version_for(
    service: &crate::MikomaiService,
    connection: &Value,
    raw_output: &str,
    source: &str,
) -> AppResult<ParsedSystemInfo> {
    let sanitized = sanitize_terminal_output(raw_output);
    let redacted = mikomai_core::redaction::redact_network_secrets(&sanitized);
    let device_type = connection["deviceType"].as_str();
    let parsed = parse_show_version(&redacted, device_type);
    if parsed.model.is_none()
        && parsed.version.is_none()
        && parsed.serial.is_none()
        && parsed.hostname.is_none()
    {
        return Ok(parsed);
    }
    let device_name = connection["name"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| connection["host"].as_str().filter(|s| !s.trim().is_empty()))
        .or_else(|| connection["id"].as_str().filter(|s| !s.trim().is_empty()))
        .ok_or_else(|| AppError::invalid_input("device name missing for graph ingestion"))?
        .to_owned();

    let graph = crate::runtime_support::portable_graph_for(service)?;
    let canonical = parsed.to_canonical_json();
    let device_name_for_fact = device_name.clone();
    let input = GraphIngestInput {
        source_id: format!("{source}:{}", uuid::Uuid::new_v4()),
        collected_at: chrono::Utc::now(),
        device_name,
        kind: GraphDataKind::System,
        raw: redacted,
        normalized: None,
        canonical: Some(canonical.clone()),
        evidence: Some(json!({
            "command": "show version",
            "source": source,
            "device_type": device_type,
        })),
        normalizer_version: "show-version-v1".into(),
    };
    service
        .run(graph.ingest(input))
        .map_err(AppError::internal)?
        .map_err(AppError::internal)?;
    let _ = crate::agent_executor::record_fact_observation_best_effort(
        graph.as_ref(),
        "system",
        Some(&device_name_for_fact),
        Some("show version"),
        &canonical.to_string(),
    );
    Ok(parsed)
}

/// Look up the most recent `system` (`show version`) observation from the graph DB
/// for any of the given candidate device names, IDs, or hosts.
pub fn latest_system_info_for(
    service: &crate::MikomaiService,
    candidates: &[&str],
) -> Option<(String, ParsedSystemInfo)> {
    let graph = crate::runtime_support::portable_graph_for(service).ok()?;

    // Expand candidates using saved connections so an ID or host resolves to `name`.
    let mut expanded = Vec::<String>::new();
    for raw in candidates {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !expanded.iter().any(|s| s.eq_ignore_ascii_case(trimmed)) {
            expanded.push(trimmed.to_owned());
        }
        if let Ok(conn) = super::connection_for(service, trimmed) {
            for key in ["name", "host", "id"] {
                if let Some(val) = conn[key].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    if !expanded.iter().any(|s| s.eq_ignore_ascii_case(val)) {
                        expanded.push(val.to_owned());
                    }
                }
            }
        }
    }

    for name in &expanded {
        let Ok(rows) = graph.latest_observations(name, "system", 1) else {
            continue;
        };
        let Some(row) = rows.into_iter().next() else {
            continue;
        };
        let mut info = row
            .canonical
            .as_ref()
            .map(ParsedSystemInfo::from_canonical_json)
            .unwrap_or_default();
        if info.model.is_none() || info.hostname.is_none() {
            let reparsed = parse_show_version(&row.raw, None);
            if info.model.is_none() {
                info.model = reparsed.model;
            }
            if info.hostname.is_none() {
                info.hostname = reparsed.hostname;
            }
            if info.vendor.is_none() {
                info.vendor = reparsed.vendor;
            }
            if info.version.is_none() {
                info.version = reparsed.version;
            }
            if info.serial.is_none() {
                info.serial = reparsed.serial;
            }
        }
        return Some((row.device_name, info));
    }
    None
}

/// Look up the most recent raw `interfaces` observation from the graph DB
/// for any of the given candidate device names, IDs, or hosts.
pub fn latest_interfaces_raw_for(
    service: &crate::MikomaiService,
    candidates: &[&str],
) -> Option<String> {
    let graph = crate::runtime_support::portable_graph_for(service).ok()?;
    let mut expanded = Vec::<String>::new();
    for raw in candidates {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !expanded.iter().any(|s| s.eq_ignore_ascii_case(trimmed)) {
            expanded.push(trimmed.to_owned());
        }
        if let Ok(conn) = super::connection_for(service, trimmed) {
            for key in ["name", "host", "id"] {
                if let Some(val) = conn[key].as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    if !expanded.iter().any(|s| s.eq_ignore_ascii_case(val)) {
                        expanded.push(val.to_owned());
                    }
                }
            }
        }
    }
    for name in &expanded {
        let Ok(rows) = graph.latest_observations(name, "interfaces", 20) else {
            continue;
        };
        if let Some(row) = rows.into_iter().find(|r| !r.raw.trim().is_empty()) {
            return Some(row.raw);
        }
    }
    None
}

#[derive(Debug, Clone, Default)]
pub struct ParsedYamahaPorts {
    pub ports: Vec<mikomai_topology::port_diagram::PortAssignment>,
    pub notes: Vec<String>,
}

/// Parse physical switch/WAN port link states, IP addresses, and interface
/// descriptions from Yamaha `show status lan*` / `show interfaces` output.
pub fn parse_yamaha_interfaces_for_diagram(raw: &str) -> ParsedYamahaPorts {
    use mikomai_topology::port_diagram::{PortAssignment, PortStatus};

    let section_re = regex::Regex::new(r"(?i)^(LAN\d+|WAN\d*):?$").ok();
    let subport_re = regex::Regex::new(r"(?i)^PORT(\d+)\s*:\s*(.+)$").ok();
    let link_re = regex::Regex::new(r"(?i)^動作モード設定\s*:\s*(.+)$").ok();
    let desc_re = regex::Regex::new(r"(?i)^(?:説明|Description)\s*:\s*(.+)$").ok();
    let ip_re = regex::Regex::new(r"(?i)^(?:IPアドレス|IP\s+Address)\s*:\s*(.+)$").ok();

    let mut ports = Vec::<PortAssignment>::new();
    let mut notes = Vec::<String>::new();
    let mut current_iface: Option<String> = None;
    let mut current_iface_has_subports = false;
    let mut current_iface_single_status: Option<PortStatus> = None;
    let mut current_desc: Option<String> = None;
    let mut current_ip: Option<String> = None;

    let flush_section = |iface: &Option<String>,
                         has_sub: bool,
                         single: Option<PortStatus>,
                         desc: &Option<String>,
                         ip: &Option<String>,
                         out_ports: &mut Vec<PortAssignment>,
                         out_notes: &mut Vec<String>| {
        let Some(name) = iface.as_ref() else {
            return;
        };
        if has_sub {
            match (ip.as_deref(), desc.as_deref()) {
                (Some(ip), Some(desc)) => out_notes.push(format!("{name}: {ip} ({desc})")),
                (Some(ip), None) => out_notes.push(format!("{name}: {ip}")),
                (None, Some(desc)) => out_notes.push(format!("{name}: {desc}")),
                (None, None) => {}
            }
        } else if single.is_some() || ip.is_some() || desc.is_some() {
            out_ports.push(PortAssignment {
                port: name.clone(),
                label: None,
                status: single,
                connected_to: None,
                color: None,
                kind: None,
                ip: ip.clone(),
                note: desc.clone(),
            });
        }
    };

    let status_from_text = |text: &str| -> Option<PortStatus> {
        let lower = text.to_ascii_lowercase();
        if lower.contains("link down") || lower.contains("down") {
            Some(PortStatus::Shutdown)
        } else if lower.contains("base-t")
            || lower.contains("base-tx")
            || lower.contains("duplex")
            || lower.contains("link up")
            || lower.contains("1000m")
            || lower.contains("100m")
            || lower.contains("10m")
        {
            Some(PortStatus::Up)
        } else {
            None
        }
    };

    let subport_link_note = |text: &str| -> Option<String> {
        let inner = text
            .split_once('(')
            .and_then(|(_, rest)| rest.rsplit_once(')').map(|(inside, _)| inside.trim()))
            .unwrap_or_else(|| text.trim());
        let lower = inner.to_ascii_lowercase();
        if inner.is_empty() || lower == "link status" || lower.contains("link down") {
            return None;
        }
        if lower.contains("base-t")
            || lower.contains("base-tx")
            || lower.contains("duplex")
            || lower.contains("1000m")
            || lower.contains("100m")
            || lower.contains("10m")
        {
            Some(inner.to_string())
        } else {
            None
        }
    };

    for line in sanitize_terminal_output(raw).lines() {
        let trimmed = line.trim();
        if let Some(re) = &section_re {
            if let Some(caps) = re.captures(trimmed) {
                flush_section(
                    &current_iface,
                    current_iface_has_subports,
                    current_iface_single_status,
                    &current_desc,
                    &current_ip,
                    &mut ports,
                    &mut notes,
                );
                current_iface = Some(caps[1].to_ascii_uppercase());
                current_iface_has_subports = false;
                current_iface_single_status = None;
                current_desc = None;
                current_ip = None;
                continue;
            }
        }
        let Some(iface) = current_iface.as_deref() else {
            continue;
        };
        if let Some(re) = &desc_re {
            if let Some(caps) = re.captures(trimmed) {
                let val = caps[1].trim();
                if !val.is_empty() {
                    current_desc = Some(val.to_string());
                }
                continue;
            }
        }
        if let Some(re) = &ip_re {
            if let Some(caps) = re.captures(trimmed) {
                let val = caps[1].trim();
                if !val.is_empty() {
                    current_ip = Some(val.to_string());
                }
                continue;
            }
        }
        if let Some(re) = &subport_re {
            if let Some(caps) = re.captures(trimmed) {
                let port_num = &caps[1];
                let status_text = &caps[2];
                if let Some(status) = status_from_text(status_text) {
                    current_iface_has_subports = true;
                    let note = (status == PortStatus::Up)
                        .then(|| subport_link_note(status_text))
                        .flatten();
                    ports.push(PortAssignment {
                        port: format!("{iface}-{port_num}"),
                        label: None,
                        status: Some(status),
                        connected_to: None,
                        color: None,
                        kind: None,
                        ip: None,
                        note,
                    });
                }
                continue;
            }
        }
        if let Some(re) = &link_re {
            if let Some(caps) = re.captures(trimmed) {
                if let Some(status) = status_from_text(&caps[1]) {
                    current_iface_single_status = Some(status);
                }
            }
        }
    }
    flush_section(
        &current_iface,
        current_iface_has_subports,
        current_iface_single_status,
        &current_desc,
        &current_ip,
        &mut ports,
        &mut notes,
    );
    ParsedYamahaPorts { ports, notes }
}

/// Hydrate or enrich a `PortDiagramSpec` from raw Yamaha `interfaces` output.
/// Preserves explicit Plotter metadata (`connected_to`, `color`, `label`, `note`, `ip`, `status`)
/// on matching ports while replacing mismatched placeholder ports (e.g. `LAN0-0`) or
/// logical-only ports (`LAN1`, `LAN2`) with parsed physical ports and remarks.
pub fn hydrate_yamaha_port_spec(
    spec: &mut mikomai_topology::port_diagram::PortDiagramSpec,
    raw: &str,
) {
    use mikomai_topology::port_diagram::PortStatus;
    let parsed = parse_yamaha_interfaces_for_diagram(raw);
    if !parsed.ports.iter().any(|p| p.port.contains('-')) {
        return;
    }
    let port_matches = |a: &str, b: &str| {
        a.eq_ignore_ascii_case(b)
            || (a.eq_ignore_ascii_case("WAN") && b.eq_ignore_ascii_case("LAN2"))
            || (a.eq_ignore_ascii_case("LAN2") && b.eq_ignore_ascii_case("WAN"))
    };
    let has_matching_subport = spec.ports.iter().any(|sp| {
        sp.port.contains('-')
            && parsed
                .ports
                .iter()
                .any(|pp| pp.port.eq_ignore_ascii_case(&sp.port))
    });
    if !has_matching_subport {
        let mut hydrated = parsed.ports;
        for pp in &mut hydrated {
            if let Some(existing) = spec
                .ports
                .iter()
                .find(|sp| port_matches(&sp.port, &pp.port))
            {
                if existing.label.is_some() {
                    pp.label = existing.label.clone();
                }
                if existing.connected_to.is_some() {
                    pp.connected_to = existing.connected_to.clone();
                }
                if existing.color.is_some() {
                    pp.color = existing.color.clone();
                }
                if existing.kind.is_some() {
                    pp.kind = existing.kind;
                }
                if existing.ip.is_some() {
                    pp.ip = existing.ip.clone();
                }
                if existing.note.is_some() {
                    pp.note = existing.note.clone();
                }
                if existing.status.is_some() {
                    pp.status = existing.status;
                }
            }
        }
        spec.ports = hydrated;
    } else {
        for sp in &mut spec.ports {
            if let Some(pp) = parsed
                .ports
                .iter()
                .find(|pp| port_matches(&sp.port, &pp.port))
            {
                if sp.status.is_none()
                    || (sp.connected_to.is_none()
                        && sp.color.is_none()
                        && pp.status.is_some()
                        && (matches!(sp.status, Some(PortStatus::Unused))
                            || matches!(pp.status, Some(PortStatus::Shutdown))))
                {
                    sp.status = pp.status;
                }
                if sp.ip.is_none() {
                    sp.ip = pp.ip.clone();
                }
                if sp.note.is_none() {
                    sp.note = pp.note.clone();
                }
            }
        }
        for pp in parsed.ports {
            if !spec.ports.iter().any(|sp| port_matches(&sp.port, &pp.port)) {
                spec.ports.push(pp);
            }
        }
    }
    for note in parsed.notes {
        if let Some(pos) = spec.notes.iter().position(|existing| {
            let trimmed = existing.trim();
            !trimmed.is_empty() && note != trimmed && note.contains(trimmed)
        }) {
            spec.notes[pos] = note;
        } else if !spec
            .notes
            .iter()
            .any(|existing| existing == &note || existing.contains(&note))
        {
            spec.notes.push(note);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_yamaha_rtx_show_version() {
        let raw = "RTX1210 Rev.14.01.42 (Tue Jul 20 12:34:56 2021)\nSerial Number: S31234567\n";
        let info = parse_show_version(raw, Some("yamaha"));
        assert_eq!(info.vendor.as_deref(), Some("Yamaha"));
        assert_eq!(info.model.as_deref(), Some("RTX1210"));
        assert_eq!(info.version.as_deref(), Some("14.01.42"));
        assert_eq!(info.serial.as_deref(), Some("S31234567"));
    }

    #[test]
    fn parses_cisco_ios_show_version() {
        let raw = "Cisco IOS Software, Version 15.6(3)M2, RELEASE SOFTWARE\n\
                   branch-rt01 uptime is 3 days, 4 hours\n\
                   cisco ISR4331/K9 (1RU) processor with 1795999K/6147K bytes of memory.\n\
                   Processor board ID FDO2145A0BC\n";
        let info = parse_show_version(raw, Some("cisco_ios"));
        assert_eq!(info.vendor.as_deref(), Some("Cisco"));
        assert_eq!(info.hostname.as_deref(), Some("branch-rt01"));
        assert_eq!(info.model.as_deref(), Some("ISR4331/K9"));
        assert_eq!(info.version.as_deref(), Some("15.6(3)M2"));
        assert_eq!(info.serial.as_deref(), Some("FDO2145A0BC"));
    }

    #[test]
    fn parses_fujitsu_f220_show_version() {
        let raw = "Fujitsu IP Access Router F220\nVersion 1.2.3\n";
        let info = parse_show_version(raw, Some("fujitsu"));
        assert_eq!(info.vendor.as_deref(), Some("Fujitsu"));
        assert_eq!(info.model.as_deref(), Some("F220"));
        assert_eq!(info.version.as_deref(), Some("1.2.3"));
    }

    #[test]
    fn ingests_show_version_and_enriches_port_diagram_svg() {
        let dir =
            std::env::temp_dir().join(format!("mikomai-version-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create tempdir");
        let service = crate::MikomaiService::default().with_data_dir(&dir);
        let connection = json!({
            "id": uuid::Uuid::new_v4().to_string(),
            "name": "branch-rtx",
            "host": "192.0.2.10",
            "deviceType": "yamaha",
        });
        service
            .save_document("connections", &json!([connection]))
            .expect("store connection");
        let raw = "RTX1210 Rev.14.01.42 (Tue Jul 20 12:34:56 2021)\nSerial Number: S31234567\n";
        let parsed =
            ingest_show_version_for(&service, &connection, raw, "connection_save").expect("ingest");
        assert_eq!(parsed.model.as_deref(), Some("RTX1210"));

        let (device_name, loaded) =
            latest_system_info_for(&service, &[connection["id"].as_str().unwrap()])
                .expect("system info should be stored");
        assert_eq!(device_name, "branch-rtx");
        assert_eq!(loaded.model.as_deref(), Some("RTX1210"));

        // Port diagram omits model and hostname — renderer must enrich from graph DB.
        let output = super::super::commands::execute_tool_for(
            &service,
            "self_network_port_diagram",
            &json!({"hostname": "branch-rtx"}),
            &json!({
                "ports": [{"port": "LAN1", "status": "up", "connected_to": "SW-01"}]
            }),
        )
        .expect("port diagram should render with graph DB model");
        assert!(
            output.starts_with("__PORTABLE_ARTIFACT__![ポート収容図](data:image/svg+xml;base64,")
        );
        let b64 = output
            .split("base64,")
            .nth(1)
            .and_then(|s| s.strip_suffix(')'))
            .expect("base64 svg");
        use base64::Engine;
        let svg = String::from_utf8(
            base64::engine::general_purpose::STANDARD
                .decode(b64)
                .expect("decode svg"),
        )
        .expect("utf8 svg");
        assert!(
            svg.contains("RTX1210"),
            "SVG should contain model from graph DB"
        );
        assert!(
            svg.contains("branch-rtx"),
            "SVG should contain device hostname"
        );

        // Error output must not pollute the graph DB with an empty system observation.
        let err_conn = json!({
            "id": uuid::Uuid::new_v4().to_string(),
            "name": "bad-yamaha",
            "host": "192.0.2.11",
            "deviceType": "yamaha",
        });
        service
            .save_document("connections", &json!([connection, err_conn]))
            .expect("store connections");
        let empty = ingest_show_version_for(
            &service,
            &err_conn,
            "エラー: コマンド名を確認してください",
            "read_device",
        )
        .expect("should return empty without error");
        assert!(empty.model.is_none());
        assert!(latest_system_info_for(&service, &["bad-yamaha"]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_yamaha_nvr510_physical_ports_and_renders_matching_svg() {
        let raw = "\
LAN1\n\
説明:                           Nakaoku Home Lan\n\
IPアドレス:                     192.168.50.1/24 \n\
動作モード設定:                 Type (Link status)\n\
               PORT1:           Auto Negotiation (1000BASE-T Full Duplex)\n\
               PORT2:           Auto Negotiation (Link Down)\n\
               PORT3:           Auto Negotiation (Link Down)\n\
               PORT4:           Auto Negotiation (Link Down)\n\
LAN2\n\
説明:                           So-net IPoE\n\
IPアドレス:                     124.245.62.138/30 (DHCP)\n\
動作モード設定:                 Auto Negotiation (1000BASE-T Full Duplex)\n\
WAN1:\n\
携帯端末は一度も継っていません\n";
        let parsed = parse_yamaha_interfaces_for_diagram(raw);
        let status_of = |name: &str| {
            parsed
                .ports
                .iter()
                .find(|p| p.port == name)
                .and_then(|p| p.status)
        };
        use mikomai_topology::port_diagram::PortStatus;
        assert_eq!(status_of("LAN1-1"), Some(PortStatus::Up));
        assert_eq!(status_of("LAN1-2"), Some(PortStatus::Shutdown));
        assert_eq!(status_of("LAN1-3"), Some(PortStatus::Shutdown));
        assert_eq!(status_of("LAN1-4"), Some(PortStatus::Shutdown));
        assert_eq!(status_of("LAN2"), Some(PortStatus::Up));
        assert_eq!(
            parsed.notes,
            vec!["LAN1: 192.168.50.1/24 (Nakaoku Home Lan)".to_string()]
        );

        let mut spec: mikomai_topology::port_diagram::PortDiagramSpec = serde_json::from_str(
            r#"{
                "hostname": "NakaokuGW",
                "model": "NVR510",
                "ports": [
                    {"port": "LAN0-0", "status": "unused"},
                    {"port": "LAN0-1", "status": "unused"}
                ],
                "notes": ["現地設置ルータ"]
            }"#,
        )
        .unwrap();
        hydrate_yamaha_port_spec(&mut spec, raw);
        let svg = mikomai_topology::port_diagram::render_port_diagram_svg(&spec)
            .expect("NVR510 svg should render");
        assert!(
            svg.contains("#3B82F6"),
            "UP ports (LAN1-1, WAN) must be blue"
        );
        assert!(svg.contains("#374151"), "Link Down ports must be dark gray");
        assert!(svg.contains("備考"), "SVG should include 備考 section");
        assert!(svg.contains("192.168.50.1/24"));
        assert!(svg.contains("124.245.62.138/30 (DHCP)"));
        assert!(svg.contains("So-net IPoE"));
        assert!(svg.contains("現地設置ルータ"));

        // Preserves explicit Plotter metadata on matching sub-ports while enriching missing state.
        let mut custom_spec: mikomai_topology::port_diagram::PortDiagramSpec =
            serde_json::from_str(
                r#"{
                    "hostname": "NakaokuGW",
                    "model": "NVR510",
                    "ports": [
                        {"port": "LAN1-1", "connected_to": "SW-01", "note": "基幹スイッチ"}
                    ]
                }"#,
            )
            .unwrap();
        hydrate_yamaha_port_spec(&mut custom_spec, raw);
        let custom_svg = mikomai_topology::port_diagram::render_port_diagram_svg(&custom_spec)
            .expect("custom enriched svg should render");
        assert!(custom_svg.contains("SW-01"));
        assert!(custom_svg.contains("基幹スイッチ"));
        assert!(custom_svg.contains("124.245.62.138/30 (DHCP) / So-net IPoE"));

        // When Plotter emits guessed "unused" status on sub-ports (e.g. from canonical
        // interface summaries without sub-port link state), live Yamaha raw status must
        // still light up active physical ports like LAN1-1.
        let mut guessed_unused_spec: mikomai_topology::port_diagram::PortDiagramSpec =
            serde_json::from_str(
                r#"{
                    "hostname": "NakaokuGW",
                    "model": "NVR510",
                    "ports": [
                        {"port": "LAN1-1", "status": "unused"},
                        {"port": "LAN1-2", "status": "unused"},
                        {"port": "LAN1-3", "status": "unused"},
                        {"port": "LAN1-4", "status": "unused"},
                        {"port": "WAN", "status": "up"}
                    ],
                    "notes": ["LAN1: 192.168.50.1/24"]
                }"#,
            )
            .unwrap();
        hydrate_yamaha_port_spec(&mut guessed_unused_spec, raw);
        assert_eq!(guessed_unused_spec.ports[0].status, Some(PortStatus::Up));
        assert_eq!(
            guessed_unused_spec.ports[1].status,
            Some(PortStatus::Shutdown)
        );
        assert_eq!(
            guessed_unused_spec.ports[4].ip.as_deref(),
            Some("124.245.62.138/30 (DHCP)")
        );
        assert_eq!(
            guessed_unused_spec.notes,
            vec!["LAN1: 192.168.50.1/24 (Nakaoku Home Lan)".to_string()]
        );

        // Extracts speed/duplex into note on UP physical ports and corrects guessed "up"
        // status when live raw observation reports Link Down.
        let mut guessed_up_spec: mikomai_topology::port_diagram::PortDiagramSpec =
            serde_json::from_str(
                r#"{
                    "hostname": "NakaokuGW",
                    "model": "NVR510",
                    "ports": [
                        {"port": "LAN1-1", "status": "up"},
                        {"port": "LAN1-2", "status": "up"}
                    ]
                }"#,
            )
            .unwrap();
        hydrate_yamaha_port_spec(&mut guessed_up_spec, raw);
        assert_eq!(guessed_up_spec.ports[0].status, Some(PortStatus::Up));
        assert_eq!(
            guessed_up_spec.ports[0].note.as_deref(),
            Some("1000BASE-T Full Duplex")
        );
        assert_eq!(guessed_up_spec.ports[1].status, Some(PortStatus::Shutdown));
    }

    #[test]
    fn latest_interfaces_raw_skips_empty_failed_observations() {
        let dir =
            std::env::temp_dir().join(format!("mikomai-if-raw-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create tempdir");
        let service = crate::MikomaiService::default().with_data_dir(&dir);
        let graph = crate::runtime_support::portable_graph_for(&service).expect("graph");
        let raw_if = "\
LAN1\n\
説明:                           Nakaoku Home Lan\n\
IPアドレス:                     192.168.50.1/24 \n\
動作モード設定:                 Type (Link status)\n\
               PORT1:           Auto Negotiation (1000BASE-T Full Duplex)\n\
               PORT2:           Auto Negotiation (Link Down)\n\
               PORT3:           Auto Negotiation (Link Down)\n\
               PORT4:           Auto Negotiation (Link Down)\n\
LAN2\n\
説明:                           So-net IPoE\n\
IPアドレス:                     124.245.62.138/30 (DHCP)\n\
動作モード設定:                 Auto Negotiation (1000BASE-T Full Duplex)\n";

        let t1 = chrono::Utc::now() - chrono::Duration::seconds(60);
        let t2 = chrono::Utc::now();
        service
            .run(graph.ingest(GraphIngestInput {
                source_id: "get_state.interfaces:all".into(),
                collected_at: t1,
                device_name: "NakaokuGW".into(),
                kind: GraphDataKind::Interfaces,
                raw: raw_if.into(),
                normalized: None,
                canonical: None,
                evidence: None,
                normalizer_version: "interface-constrained-index-v1".into(),
            }))
            .expect("run ingest t1")
            .expect("ingest t1");
        // Newer failed collection leaves an empty raw observation.
        service
            .run(graph.ingest(GraphIngestInput {
                source_id: "get_state.interfaces:all".into(),
                collected_at: t2,
                device_name: "NakaokuGW".into(),
                kind: GraphDataKind::Interfaces,
                raw: "".into(),
                normalized: None,
                canonical: None,
                evidence: None,
                normalizer_version: "interface-constrained-index-v1".into(),
            }))
            .expect("run ingest t2")
            .expect("ingest t2");

        let loaded = latest_interfaces_raw_for(&service, &["NakaokuGW"])
            .expect("should skip empty observation and return t1 raw");
        assert!(loaded.contains("PORT1:           Auto Negotiation (1000BASE-T Full Duplex)"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
