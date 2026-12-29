//! Yamaha router output parsers for canonical graph tables.
use super::VendorParsed;
use crate::error::{AdapterError, AdapterResult};
use serde_json::{json, Value};

pub(super) fn try_parse(
    table: &str,
    os_type: &str,
    raw: &str,
) -> AdapterResult<Option<VendorParsed>> {
    match table {
        "mac_entry" => parse_mac_table(os_type, raw),
        "ndp" => parse_ndp_table(os_type, raw),
        _ => Ok(None),
    }
}

/// Parses Yamaha `show status switching-hub macaddress` output into canonical
/// `mac_entry` records using default `vrf="global"` and `vlan=1` when absent.
fn parse_mac_table(os_type: &str, raw: &str) -> AdapterResult<Option<VendorParsed>> {
    let mut lines = raw.lines().map(str::trim).filter(|line| !line.is_empty());
    let Some(header) = lines.next() else {
        return Ok(None);
    };
    let header_lower = header.to_ascii_lowercase();
    let matches_header =
        header_lower.contains("switching-hub") && header_lower.contains("mac address cache");
    if !matches_header {
        return Ok(None);
    }
    // Preserve explicit os_type routing while still accepting Yamaha fixtures
    // recorded with unknown/unspecified os_type.
    let _ = os_type;
    let header_tokens: Vec<&str> = header.split_whitespace().collect();
    let lan_name = header_tokens
        .first()
        .copied()
        .filter(|tok| !tok.is_empty())
        .unwrap_or("LAN");
    let entry_type = header_tokens
        .iter()
        .find(|tok| matches!(tok.to_ascii_lowercase().as_str(), "dynamic" | "static"))
        .map(|tok| tok.to_ascii_lowercase());

    let mut entries = Vec::new();
    let mut current_port: Option<(String, usize, usize)> = None; // (name, expected, seen)
    for line in lines {
        if let Some(rest) = line.strip_prefix("port ") {
            if let Some((port_name, expected, seen)) = current_port.take() {
                if seen != expected {
                    return Err(AdapterError::internal(format!(
                        "Yamaha MAC table entry count mismatch for {port_name}: expected {expected}, found {seen}"
                    )));
                }
            }
            let (port_num, count_str) = rest.split_once(':').ok_or_else(|| {
                AdapterError::internal(format!("Unexpected Yamaha MAC table port header: {line}"))
            })?;
            let expected = count_str.trim().parse::<usize>().map_err(|_| {
                AdapterError::internal(format!("Invalid Yamaha MAC table count: {line}"))
            })?;
            current_port = Some((format!("{lan_name} port {}", port_num.trim()), expected, 0));
            continue;
        }
        let compact: String = line.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        if compact.len() == 12
            && line
                .chars()
                .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '-' | '.'))
        {
            let Some((port_name, _, seen)) = current_port.as_mut() else {
                return Err(AdapterError::internal(
                    "Yamaha MAC table entry appeared before any port header",
                ));
            };
            let mac = mikomai_core::network::canonicalization::normalize_mac(line);
            let mut record = json!({
                "vrf": "global",
                "mac_address": mac,
                "vlan": 1,
                "interface": port_name.as_str(),
            });
            if let Some(kind) = &entry_type {
                record["entry_type"] = json!(kind);
            }
            entries.push(record);
            *seen += 1;
            continue;
        }
        return Err(AdapterError::internal(format!(
            "Unrecognized line in Yamaha MAC table output: {line}"
        )));
    }
    if let Some((port_name, expected, seen)) = current_port {
        if seen != expected {
            return Err(AdapterError::internal(format!(
                "Yamaha MAC table entry count mismatch for {port_name}: expected {expected}, found {seen}"
            )));
        }
    }
    Ok(Some(VendorParsed {
        normalized: Value::Object(
            [(String::from("mac_entry"), Value::Array(entries))]
                .into_iter()
                .collect(),
        ),
        mode: "yamaha_mac_table_parser",
    }))
}

fn is_ipv6_token(token: &str) -> bool {
    let addr = token.split('%').next().unwrap_or("");
    addr.parse::<std::net::Ipv6Addr>().is_ok()
}

fn is_mac_token(token: &str) -> bool {
    let compact: String = token.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    compact.len() == 12
        && token
            .chars()
            .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '-' | '.'))
}

fn is_missing_mac_marker(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    matches!(lower.as_str(), "-" | "(incomplete)" | "incomplete" | "none")
        || token.chars().all(|c| c == '-')
}

/// Parses Yamaha `show ipv6 neighbor cache` output into canonical `ndp` records
/// using default `vrf="global"` when absent.
fn parse_ndp_table(os_type: &str, raw: &str) -> AdapterResult<Option<VendorParsed>> {
    let mut lines = raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .peekable();
    // Skip an optional echoed CLI prompt line (e.g. `> show ipv6 neighbor cache`).
    if let Some(first) = lines.peek() {
        let lower = first.to_ascii_lowercase();
        if (first.starts_with('>') || first.starts_with('#'))
            && lower.contains("show ipv6 neighbor cache")
        {
            lines.next();
        }
    }
    let Some(header) = lines.next() else {
        return Ok(None);
    };
    let header_lower = header.to_ascii_lowercase();
    let matches_header = header_lower.contains("neighbor")
        && header_lower.contains("linklayer")
        && header_lower.contains("interface")
        && header_lower.contains("state");
    if !matches_header {
        return Ok(None);
    }
    // Preserve explicit os_type routing while still accepting Yamaha fixtures
    // recorded with unknown/unspecified os_type.
    let _ = os_type;

    let mut entries = Vec::new();
    for line in lines {
        if line.chars().all(|c| c == '-' || c == ' ') && line.contains('-') {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let (flag, rest) = if let Some(first) = tokens.first() {
            if is_ipv6_token(first) {
                (None, &tokens[..])
            } else if tokens.get(1).is_some_and(|second| is_ipv6_token(second)) {
                (Some(*first), &tokens[1..])
            } else {
                return Err(AdapterError::internal(format!(
                    "Unrecognized line in Yamaha NDP table output: {line}"
                )));
            }
        } else {
            continue;
        };

        let ip_address = rest[0];
        let after_ip = &rest[1..];
        if after_ip.is_empty() {
            return Err(AdapterError::internal(format!(
                "Incomplete Yamaha NDP table entry (missing interface): {line}"
            )));
        }
        let (link_layer_address, iface_idx) = if is_mac_token(after_ip[0]) {
            (
                Some(mikomai_core::network::canonicalization::normalize_mac(
                    after_ip[0],
                )),
                1usize,
            )
        } else if is_missing_mac_marker(after_ip[0]) {
            (None, 1usize)
        } else {
            // Linklayer Address column may be blank for incomplete entries.
            (None, 0usize)
        };

        let Some(interface) = after_ip.get(iface_idx).copied().filter(|s| !s.is_empty()) else {
            return Err(AdapterError::internal(format!(
                "Incomplete Yamaha NDP table entry (missing interface): {line}"
            )));
        };
        let neighbor_state = after_ip.get(iface_idx + 1).copied();
        let trailing_flag = after_ip.get(iface_idx + 2).copied();

        let mut record = json!({
            "vrf": "global",
            "interface": interface,
            "ip_address": ip_address,
        });
        if let Some(mac) = link_layer_address {
            record["link_layer_address"] = json!(mac);
        }
        if let Some(state) = neighbor_state {
            record["neighbor_state"] = json!(state);
            let upper_state = state.to_ascii_uppercase();
            if upper_state == "STATIC" || upper_state == "PERMANENT" {
                record["origin"] = json!("static");
            }
        }
        if let Some(f) = flag {
            let upper_flag = f.to_ascii_uppercase();
            if upper_flag.contains('S') {
                record["origin"] = json!("static");
            }
            if upper_flag.contains('R') {
                record["is_router"] = json!(true);
            }
        }
        if trailing_flag.is_some_and(|f| f.eq_ignore_ascii_case("R")) {
            record["is_router"] = json!(true);
        }
        entries.push(record);
    }

    Ok(Some(VendorParsed {
        normalized: Value::Object(
            [(String::from("ndp"), Value::Array(entries))]
                .into_iter()
                .collect(),
        ),
        mode: "yamaha_ndp_table_parser",
    }))
}
