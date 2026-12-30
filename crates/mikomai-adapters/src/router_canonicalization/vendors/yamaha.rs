//! Yamaha router output parsers for canonical graph tables.
use super::VendorParsed;
use crate::error::{AdapterError, AdapterResult};
use serde_json::{json, Value};

pub(super) fn try_parse(
    table: &str,
    device: &str,
    os_type: &str,
    raw: &str,
) -> AdapterResult<Option<VendorParsed>> {
    match table {
        "mac_entry" => parse_mac_table(os_type, raw),
        "ndp" => parse_ndp_table(os_type, raw),
        "system" => parse_system(device, os_type, raw),
        "tunnel" => parse_tunnel(os_type, raw),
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
    // Skip an optional echoed CLI prompt line (e.g. `> show ipv6 neighbor cache`)
    // and optional count line (e.g. `Entry : 1015`).
    if let Some(first) = lines.peek() {
        let lower = first.to_ascii_lowercase();
        if (first.starts_with('>') || first.starts_with('#'))
            && lower.contains("show ipv6 neighbor cache")
        {
            lines.next();
        }
    }
    if let Some(first) = lines.peek() {
        let lower = first.to_ascii_lowercase();
        if lower.starts_with("entry") && first.contains(':') {
            lines.next();
        }
    }
    let Some(header) = lines.next() else {
        return Ok(None);
    };
    let header_lower = header.to_ascii_lowercase();
    let matches_header = header_lower.contains("neighbor")
        && header_lower.contains("linklayer")
        && (header_lower.contains("interface") || header_lower.contains("iface"))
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

fn strip_label_prefix<'a>(line: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    let lower = line.to_ascii_lowercase();
    for prefix in prefixes {
        if line.starts_with(prefix) || lower.starts_with(&prefix.to_ascii_lowercase()) {
            let rest = &line[prefix.len()..];
            let trimmed = rest.trim_start();
            if let Some(after_colon) = trimmed
                .strip_prefix(':')
                .or_else(|| trimmed.strip_prefix('：'))
            {
                return Some(after_colon.trim());
            }
        }
    }
    None
}

fn parse_percent_buckets(segment: &str) -> Vec<(String, i64)> {
    let mut out = Vec::new();
    let mut rest = segment;
    while let Some(pct_idx) = rest.find("%(") {
        let before = &rest[..pct_idx];
        let num_str = before
            .rsplit(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap_or("");
        let after_paren = &rest[pct_idx + 2..];
        if let Some(close_idx) = after_paren.find(')') {
            let label = after_paren[..close_idx].trim();
            if let Ok(value) = num_str.parse::<i64>() {
                if !label.is_empty() {
                    out.push((label.to_owned(), value));
                }
            }
            rest = &after_paren[close_idx + 1..];
        } else {
            break;
        }
    }
    out
}

/// Parses Yamaha `show environment` output into a canonical `system` record,
/// using the managed `device` name as required `name` identity when absent.
fn parse_system(device: &str, os_type: &str, raw: &str) -> AdapterResult<Option<VendorParsed>> {
    let mut lines = raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .peekable();
    if let Some(first) = lines.peek() {
        let lower = first.to_ascii_lowercase();
        if (first.starts_with('>') || first.starts_with('#')) && lower.contains("show environment")
        {
            lines.next();
        }
    }
    let collected: Vec<&str> = lines.collect();
    if collected.is_empty() {
        return Ok(None);
    }
    let joined = collected.join("\n");
    let joined_lower = joined.to_ascii_lowercase();
    let looks_like_yamaha_env = os_type.to_ascii_lowercase().contains("yamaha")
        || joined.contains("BootROM Ver.")
        || joined.contains("起動からの経過時間")
        || (joined_lower.contains("rev.")
            && joined_lower.contains("cpu:")
            && (joined.contains("メモリ:") || joined_lower.contains("memory:")));
    if !looks_like_yamaha_env {
        return Ok(None);
    }

    let mut model: Option<String> = None;
    let mut software_version: Option<String> = None;
    let mut serial: Option<String> = None;
    let mut boot_time: Option<String> = None;
    let mut current_datetime: Option<String> = None;
    let mut uptime: Option<String> = None;
    let mut cpus: Vec<Value> = Vec::new();
    let mut memory = serde_json::Map::new();

    for line in &collected {
        if let Some(rev_pos) = line.find("Rev.") {
            let prefix = line[..rev_pos].trim();
            if !prefix.is_empty()
                && !prefix.contains("BootROM")
                && !prefix.contains("FlashROM")
                && model.is_none()
            {
                model = prefix.split_whitespace().last().map(ToOwned::to_owned);
            }
            if software_version.is_none() {
                software_version = Some(line[rev_pos..].trim().to_owned());
            }
        }
        if line.starts_with("main:") {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if model.is_none() {
                if let Some(m) = tokens.get(1).copied().filter(|t| !t.contains('=')) {
                    model = Some(m.to_owned());
                }
            }
            for tok in tokens {
                if let Some(s) = tok.strip_prefix("serial=") {
                    if !s.is_empty() && serial.is_none() {
                        serial = Some(s.to_owned());
                    }
                }
            }
        }
        if let Some(val) = strip_label_prefix(line, &["起動時刻", "Boot time"]) {
            if !val.is_empty() {
                boot_time = Some(val.to_owned());
            }
            continue;
        }
        if let Some(val) = strip_label_prefix(line, &["現在の時刻", "Current time"]) {
            if !val.is_empty() {
                current_datetime = Some(val.to_owned());
            }
            continue;
        }
        if let Some(val) =
            strip_label_prefix(line, &["起動からの経過時間", "Elapsed time from boot"])
        {
            if !val.is_empty() {
                uptime = Some(val.to_owned());
            }
            continue;
        }
        if let Some(after_cpu) = strip_label_prefix(line, &["CPU"]) {
            let (cpu_part, mem_part) = if let Some(idx) = after_cpu.find("メモリ:") {
                (&after_cpu[..idx], Some(&after_cpu[idx + "メモリ:".len()..]))
            } else if let Some(idx) = after_cpu.find("メモリ：") {
                (
                    &after_cpu[..idx],
                    Some(&after_cpu[idx + "メモリ：".len()..]),
                )
            } else if let Some(idx) = after_cpu.to_ascii_lowercase().find("memory:") {
                (&after_cpu[..idx], Some(&after_cpu[idx + "memory:".len()..]))
            } else {
                (after_cpu, None)
            };
            for (interval, pct) in parse_percent_buckets(cpu_part) {
                cpus.push(json!({"interval": interval, "usage_percent": pct}));
            }
            if let Some(mem) = mem_part {
                if let Some(pct_idx) = mem.find('%') {
                    let digits = mem[..pct_idx]
                        .trim()
                        .rsplit(|c: char| !c.is_ascii_digit())
                        .next()
                        .unwrap_or("");
                    if let Ok(used) = digits.parse::<i64>() {
                        memory.insert("used_percent".into(), json!(used));
                    }
                }
            }
            continue;
        }
        if let Some(mem) = strip_label_prefix(line, &["メモリ", "Memory"]) {
            if let Some(pct_idx) = mem.find('%') {
                let digits = mem[..pct_idx]
                    .trim()
                    .rsplit(|c: char| !c.is_ascii_digit())
                    .next()
                    .unwrap_or("");
                if let Ok(used) = digits.parse::<i64>() {
                    memory.insert("used_percent".into(), json!(used));
                }
            }
            continue;
        }
        if let Some(pb) = strip_label_prefix(line, &["パケットバッファ", "Packet buffer"]) {
            let buckets = parse_percent_buckets(pb);
            if !buckets.is_empty() {
                let mut map = serde_json::Map::new();
                for (name, pct) in buckets {
                    map.insert(name, json!(pct));
                }
                memory.insert("packet_buffer_percent".into(), Value::Object(map));
            }
        }
    }

    let has_env_content = model.is_some()
        || software_version.is_some()
        || boot_time.is_some()
        || current_datetime.is_some()
        || uptime.is_some()
        || !cpus.is_empty()
        || !memory.is_empty();
    if !has_env_content {
        return Ok(None);
    }

    let system_name = if !device.trim().is_empty() {
        device.trim().to_owned()
    } else {
        model.clone().unwrap_or_else(|| "yamaha".to_owned())
    };
    let mut record = serde_json::Map::new();
    record.insert("name".into(), json!(system_name));
    if let Some(m) = model {
        record.insert("model".into(), json!(m));
    }
    if let Some(v) = software_version {
        record.insert("software_version".into(), json!(v));
    }
    if let Some(s) = serial {
        record.insert("serial".into(), json!(s));
    }
    if let Some(b) = boot_time {
        record.insert("boot_time".into(), json!(b));
    }
    if let Some(c) = current_datetime {
        record.insert("current_datetime".into(), json!(c));
    }
    if let Some(u) = uptime {
        record.insert("uptime".into(), json!(u));
    }
    if !memory.is_empty() {
        record.insert("memory".into(), Value::Object(memory));
    }
    if !cpus.is_empty() {
        record.insert("cpus".into(), Value::Array(cpus));
    }

    Ok(Some(VendorParsed {
        normalized: Value::Object(
            [(
                String::from("system"),
                Value::Array(vec![Value::Object(record)]),
            )]
            .into_iter()
            .collect(),
        ),
        mode: "yamaha_system_parser",
    }))
}

fn canonical_yamaha_tunnel_name(line: &str) -> Option<(String, Option<&'static str>)> {
    let trimmed = line.trim().trim_end_matches(':').trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("tunnel[") {
        if let Some((num, trailing)) = rest.split_once(']') {
            if !num.is_empty()
                && num.chars().all(|c| c.is_ascii_digit())
                && trailing.trim().is_empty()
            {
                return Some((format!("TUNNEL[{num}]"), None));
            }
        }
    }
    if let Some(rest) = lower.strip_prefix("ipip tunnel") {
        let num = rest.trim();
        if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
            return Some((format!("TUNNEL[{num}]"), None));
        }
    }
    if let Some(rest) = lower.strip_prefix("tunnel") {
        let mut parts = rest.split_whitespace();
        if let Some(num) = parts.next() {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                let tail: Vec<&str> = parts.collect();
                let status = if tail == ["is", "up"] {
                    Some("up")
                } else if tail == ["is", "down"] {
                    Some("down")
                } else {
                    None
                };
                if tail.is_empty() || status.is_some() {
                    return Some((format!("TUNNEL[{num}]"), status));
                }
            }
        }
    }
    None
}

fn normalize_yamaha_tunnel_status(raw_status: &str) -> Option<String> {
    let lower = raw_status.trim().to_ascii_lowercase();
    if lower.is_empty() || lower == "-" {
        return None;
    }
    if lower.contains("接続されていません")
        || lower.contains("切断")
        || lower.contains("現在使用できません")
        || lower.contains("使用できません")
        || lower.contains("offline")
        || lower == "down"
        || lower.contains("is down")
        || lower.contains("無効")
    {
        return Some("down".into());
    }
    if lower.contains("接続されています")
        || lower.contains("online")
        || lower == "up"
        || lower.contains("is up")
    {
        return Some("up".into());
    }
    Some(raw_status.trim().to_owned())
}

/// Parses Yamaha `show status tunnel` and `show status ipip` output into
/// canonical `tunnel` records, merging per-tunnel details by `name`.
fn parse_tunnel(os_type: &str, raw: &str) -> AdapterResult<Option<VendorParsed>> {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|line| {
            if line.is_empty() {
                return false;
            }
            let lower = line.to_ascii_lowercase();
            !((line.starts_with('>') || line.starts_with('#'))
                && (lower.contains("show status tunnel") || lower.contains("show status ipip")))
        })
        .collect();
    if lines.is_empty() {
        return Ok(None);
    }

    let joined = lines.join("\n");
    let looks_like_yamaha_tunnel = os_type.to_ascii_lowercase().contains("yamaha")
        || joined.contains("TUNNEL[")
        || joined.contains("IPIP INFORMATION")
        || joined.contains("インタフェースの種類")
        || joined.contains("トンネルインタフェースは")
        || joined.contains("トンネルは設定されていません")
        || joined.contains("IPIPトンネル");
    if !looks_like_yamaha_tunnel {
        return Ok(None);
    }
    // Reject non-Yamaha JSON/synthetic inputs even if os_type happens to be yamaha.
    if joined.trim_start().starts_with('{') {
        return Ok(None);
    }

    let mut order: Vec<String> = Vec::new();
    let mut records: std::collections::HashMap<String, serde_json::Map<String, Value>> =
        std::collections::HashMap::new();
    let mut current_name: Option<String> = None;
    let mut in_ipip_section = false;
    let mut saw_yamaha_marker = joined.contains("TUNNEL[")
        || joined.contains("IPIP INFORMATION")
        || joined.contains("インタフェースの種類")
        || joined.contains("トンネルインタフェースは")
        || joined.contains("トンネルは設定されていません")
        || joined.contains("IPIPトンネル")
        || joined
            .to_ascii_lowercase()
            .contains("number of ipip tunnels");

    for line in &lines {
        let lower = line.to_ascii_lowercase();
        if lower.contains("ipip information") {
            in_ipip_section = true;
            current_name = None;
            saw_yamaha_marker = true;
            continue;
        }
        if lower.starts_with("number of ipip tunnels")
            || line.contains("IPIPトンネル数")
            || line.contains("トンネルは設定されていません")
        {
            saw_yamaha_marker = true;
            continue;
        }
        if let Some((name, inline_status)) = canonical_yamaha_tunnel_name(line) {
            saw_yamaha_marker = true;
            if !records.contains_key(&name) {
                let mut map = serde_json::Map::new();
                map.insert("name".into(), json!(name));
                records.insert(name.clone(), map);
                order.push(name.clone());
            }
            if let Some(entry) = records.get_mut(&name) {
                if let Some(status) = inline_status {
                    entry.entry("status").or_insert_with(|| json!(status));
                }
                if in_ipip_section {
                    entry
                        .entry("encapsulation")
                        .or_insert_with(|| json!("IPIP"));
                }
            }
            current_name = Some(name);
            continue;
        }
        let Some(name) = current_name.as_deref() else {
            continue;
        };
        let Some(entry) = records.get_mut(name) else {
            continue;
        };
        if let Some(desc) = strip_label_prefix(line, &["説明", "Description"]) {
            if !desc.is_empty() {
                entry.entry("description").or_insert_with(|| json!(desc));
            }
            continue;
        }
        if let Some(encap) = strip_label_prefix(
            line,
            &[
                "インタフェースの種類",
                "Interface type",
                "Encapsulation",
                "カプセル化",
            ],
        ) {
            if !encap.is_empty() {
                entry.insert("encapsulation".into(), json!(encap));
            }
            continue;
        }
        if let Some(src) = strip_label_prefix(
            line,
            &[
                "Local address",
                "ローカルエンドポイントアドレス",
                "ローカルアドレス",
                "自局アドレス",
            ],
        ) {
            let val = src.split_whitespace().next().unwrap_or("");
            if !val.is_empty() && val != "-" {
                entry.insert("src".into(), json!(val));
            }
            continue;
        }
        if let Some(dst) = strip_label_prefix(
            line,
            &[
                "Remote address",
                "リモートエンドポイントアドレス",
                "リモートアドレス",
                "対向エンドポイントアドレス",
                "対向アドレス",
                "相手先アドレス",
            ],
        ) {
            let val = dst.split_whitespace().next().unwrap_or("");
            if !val.is_empty() && val != "-" {
                entry.insert("dst".into(), json!(val));
            }
            continue;
        }
        if let Some(status_raw) = strip_label_prefix(line, &["Status", "Current status", "状態"])
        {
            if let Some(status) = normalize_yamaha_tunnel_status(status_raw) {
                entry.insert("status".into(), json!(status));
            }
            continue;
        }
        if let Some(mtu_raw) = strip_label_prefix(line, &["MTU"]) {
            if let Some(num) = mtu_raw
                .split_whitespace()
                .next()
                .and_then(|t| t.parse::<i64>().ok())
                .filter(|&n| (68..=65535).contains(&n))
            {
                entry.entry("mtu").or_insert_with(|| json!(num));
            }
            continue;
        }
        if let Some(ttl_raw) = strip_label_prefix(line, &["TTL"]) {
            if let Some(num) = ttl_raw
                .split_whitespace()
                .next()
                .and_then(|t| t.parse::<i64>().ok())
                .filter(|&n| (1..=255).contains(&n))
            {
                entry.entry("ttl").or_insert_with(|| json!(num));
            }
            continue;
        }
        if let Some(status) = normalize_yamaha_tunnel_status(line) {
            if line.contains("トンネルインタフェースは")
                || line.contains("使用できません")
                || lower.contains("current status is")
            {
                entry.insert("status".into(), json!(status));
            }
        }
    }

    if !saw_yamaha_marker {
        return Ok(None);
    }

    let entries: Vec<Value> = order
        .into_iter()
        .filter_map(|name| records.remove(&name).map(Value::Object))
        .collect();

    Ok(Some(VendorParsed {
        normalized: Value::Object(
            [(String::from("tunnel"), Value::Array(entries))]
                .into_iter()
                .collect(),
        ),
        mode: "yamaha_tunnel_parser",
    }))
}
