use crate::error::{CoreError, CoreResult};
/// Normalize observed CLI rows before lookup or graph ingestion. Unknown lines
/// invalidate the table: command errors must never become an empty cache.
pub fn parse_observed_table(raw: &str) -> CoreResult<serde_json::Value> {
    let invalid = || CoreError::validation("ARPテーブルの出力を解析できません。".to_string());
    if raw.trim().is_empty() {
        return Err(CoreError::internal("ARP取得結果が空です。"));
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) {
        let entries = value
            .get("arp_table")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(invalid)?;
        let mut normalized = Vec::new();
        for entry in entries {
            let ip = entry
                .get("ip_address")
                .and_then(serde_json::Value::as_str)
                .and_then(|ip| ip.parse::<std::net::IpAddr>().ok())
                .ok_or_else(invalid)?;
            let mac = match entry.get("mac_address") {
                Some(serde_json::Value::String(mac)) => {
                    Some(crate::dispatch::mac_address_in_goal(mac).ok_or_else(invalid)?)
                }
                Some(serde_json::Value::Null)
                    if entry.get("type").and_then(serde_json::Value::as_str)
                        == Some("incomplete") =>
                {
                    None
                }
                _ => return Err(invalid()),
            };
            let mut entry = entry.clone();
            entry["ip_address"] = serde_json::json!(ip.to_string());
            entry["mac_address"] = serde_json::json!(mac);
            normalized.push(entry);
        }
        return Ok(serde_json::json!({"arp_table":normalized}));
    }
    let mut entries = Vec::new();
    let mut header_seen = false;
    for line in raw.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let lower = line.to_ascii_lowercase();
        let header = (lower.starts_with("protocol")
            && lower.contains("address")
            && lower.contains("hardware"))
            || ((lower.starts_with("ip address")
                || lower.starts_with("address")
                || lower.starts_with("mac address"))
                && (lower.contains("mac") || lower.contains("hardware")));
        if header {
            header_seen = true;
            continue;
        }
        // The old multi-command fetcher included these delimiters.
        if lower.starts_with("=== command: show ")
            && lower.contains("arp")
            && lower.ends_with(" ===")
        {
            continue;
        }
        let fields = line.split_whitespace().collect::<Vec<_>>();
        let ip = fields
            .iter()
            .find_map(|field| {
                field
                    .trim_matches(['(', ')', ','])
                    .parse::<std::net::IpAddr>()
                    .ok()
            })
            .ok_or_else(invalid)?;
        let mac = crate::dispatch::mac_address_in_goal(line);
        let incomplete = fields.iter().any(|field| {
            field
                .trim_matches(['(', ')'])
                .eq_ignore_ascii_case("incomplete")
        });
        if mac.is_none() && !incomplete {
            return Err(invalid());
        }
        let interface = if let Some(index) = fields.iter().position(|field| *field == "on") {
            fields.get(index + 1).copied()
        } else {
            fields.last().copied().filter(|field| {
                field.chars().any(|ch| ch.is_ascii_alphabetic())
                    && !["arpa", "dynamic", "static", "incomplete", "(incomplete)"]
                        .contains(&field.to_ascii_lowercase().as_str())
                    && crate::dispatch::mac_address_in_goal(field).is_none()
            })
        };
        entries.push(
            serde_json::json!({"ip_address":ip.to_string(),"mac_address":mac,"interface":interface,
            "type":if incomplete {"incomplete"} else {"dynamic"}}),
        );
    }
    if entries.is_empty() && !header_seen {
        return Err(invalid());
    }
    Ok(serde_json::json!({"arp_table":entries}))
}

/// Answer only from an observed table. Accept canonical JSON and native
/// macOS/BSD `arp -an` output, including omitted leading zeroes in MAC octets.
pub fn mac_lookup_answer(host: &str, mac: &str, raw: &str) -> String {
    let normalized = crate::dispatch::mac_address_in_goal(mac).unwrap_or_else(|| mac.to_string());
    // macOS 27 may silently hide the ARP cache from an unentitled process.
    // A successful process with blank stdout is not evidence of absence.
    if raw.trim().is_empty() {
        return format!("{host} のARP取得結果が空のため、MAC {normalized} の有無を判定できません。macOS 27ではアプリのNetwork Topology Observation権限がないとARP情報が非表示になる場合があります。ターミナルの arp -a の結果と照合してください。");
    }
    let Ok(table) = parse_observed_table(raw) else {
        return format!("ARPテーブルの出力を解析できず、MAC {normalized} の有無を判定できません。");
    };
    let entries = table["arp_table"].as_array().expect("validated ARP table");
    let ips = entries
        .iter()
        .filter(|entry| {
            entry
                .get("mac_address")
                .and_then(serde_json::Value::as_str)
                .and_then(crate::dispatch::mac_address_in_goal)
                .as_deref()
                == Some(normalized.as_str())
        })
        .filter_map(|entry| entry.get("ip_address").and_then(serde_json::Value::as_str))
        .collect::<Vec<_>>();
    if ips.is_empty() {
        format!("{host} のARPテーブルに MAC {normalized} は存在しません。")
    } else {
        format!(
            "{host} のARPテーブルに MAC {normalized} が見つかりました。対応IP: {}。",
            ips.join(", ")
        )
    }
}
