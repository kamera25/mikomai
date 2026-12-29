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
