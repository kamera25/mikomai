//! Plotter worker policy, ported from the former Tauri Plotter prompt.
use crate::error::{CoreError, CoreResult};
use crate::port::{InferencePort, PlanDecision};
use crate::TaskSnapshot;

pub fn is_port_diagram_request(goal: &str) -> bool {
    let lower = goal.to_lowercase();
    [
        "ポート収容図",
        "ポート図",
        "収容図",
        "port diagram",
        "port layout",
        "port map",
        "port accommodation",
    ]
    .iter()
    .any(|word| lower.contains(word))
        && !["方法", "使い方", "とは", "仕組み", "how to"]
            .iter()
            .any(|word| lower.contains(word))
}

pub fn is_diagram_request(goal: &str) -> bool {
    if is_port_diagram_request(goal) {
        return true;
    }
    let lower = goal.to_lowercase();
    [
        "nw図",
        "nw 図",
        "ネットワーク図",
        "ネットワーク構成図",
        "構成図",
        "トポロジー図",
        "network diagram",
        "network topology",
        "nwdiag",
    ]
    .iter()
    .any(|word| lower.contains(word))
        && !["方法", "使い方", "とは", "仕組み", "how to"]
            .iter()
            .any(|word| lower.contains(word))
}

pub(crate) fn asks_mac_table(goal: &str) -> bool {
    let lower = goal.to_lowercase();
    [
        "macアドレス",
        "mac アドレス",
        "macテーブル",
        "mac テーブル",
        "mac_entry",
        "mac_table",
        "mac address",
        "mac table",
        "fdb",
    ]
    .iter()
    .any(|word| lower.contains(word))
}

pub(crate) fn asks_ip_resolution_for_diagram(goal: &str) -> bool {
    let lower = goal.to_lowercase();
    [
        "ipアドレス",
        "ip アドレス",
        "ipaddress",
        "ip情報",
        "ipを追記",
        "ip追記",
        "ipを付与",
        "ip付き",
        "ipも",
        "arp",
        "今のip",
        "現在のip",
        "アドレスを追記",
        "アドレス付き",
        "ip address",
    ]
    .iter()
    .any(|word| lower.contains(word))
}

/// Returns true when a diagram request asks to derive topology from live or
/// canonical device state (such as a MAC address table, ARP, or LLDP) rather
/// than from nodes and networks already supplied in the prompt or attachments.
pub fn requires_live_observation(goal: &str) -> bool {
    if extract_schema(goal).is_some() {
        return false;
    }
    let lower = goal.to_lowercase();
    [
        "macアドレス",
        "mac アドレス",
        "macテーブル",
        "mac テーブル",
        "mac_entry",
        "mac_table",
        "mac address",
        "mac table",
        "arp",
        "lldp",
        "ndp",
        "fdb",
        "ルーティングテーブル",
        "routing table",
        "接続されている端末",
        "接続端末",
        "接続機器",
        "実機",
        "インターフェース",
        "ポート状態",
        "ポートの状態",
        "リンク状態",
        "リンクダウン",
        "リンクアップ",
        "downになって",
        "downしている",
        "downの",
        "ダウンして",
        "ダウンになって",
        "接続状況",
        "収容状況",
        "現在のポート",
        "if_table",
        "show interface",
        "interface status",
        "link status",
        "link down",
        "ipアドレス",
        "ip アドレス",
        "ipaddress",
        "ip情報",
        "今のip",
        "現在のip",
    ]
    .iter()
    .any(|word| lower.contains(word))
}

/// Extract only the balanced DSL, including a fenced schema or surrounding prose.
pub fn extract_schema(text: &str) -> Option<&str> {
    let start = regex::Regex::new(r"nwdiag\s*\{").ok()?.find(text)?.start();
    let tail = &text[start..];
    let mut depth = 0;
    let mut quoted = false;
    let mut escaped = false;
    let mut opened = false;
    for (index, ch) in tail.char_indices() {
        if quoted {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = false;
            }
        } else {
            match ch {
                '"' => quoted = true,
                '{' => {
                    depth += 1;
                    opened = true;
                }
                '}' if opened => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(&tail[..index + 1]);
                    }
                }
                _ => {}
            }
        }
    }
    None
}

fn normalize_mac_key(mac: &str) -> String {
    crate::network::graph::normalize_mac(mac)
        .map(|s| s.replace(':', ""))
        .unwrap_or_else(|| mac.trim().to_ascii_lowercase())
}

fn collect_arp_ips_by_mac(
    task: &TaskSnapshot,
) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    use std::collections::{BTreeMap, BTreeSet};

    let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for item in &task.evidence {
        if item.source.success == Some(false) {
            continue;
        }
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&item.content) else {
            continue;
        };
        let Some(entries) = value.get("arp_table").and_then(serde_json::Value::as_array) else {
            continue;
        };
        for entry in entries {
            let Some(mac) = entry
                .get("mac_address")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let Some(ip) = entry
                .get("ip_address")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "-" && !s.eq_ignore_ascii_case("incomplete"))
            else {
                continue;
            };
            map.entry(normalize_mac_key(mac))
                .or_default()
                .insert(ip.to_string());
        }
    }
    map
}

fn quote_nwdiag_string(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], " ");
    format!("\"{escaped}\"")
}

fn node_decl_with_address(name: &str, address: Option<&str>) -> String {
    let ident = if !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        name.to_string()
    } else {
        quote_nwdiag_string(name)
    };
    match address.map(str::trim).filter(|s| !s.is_empty()) {
        Some(addr) => format!("{ident} [address = {}];", quote_nwdiag_string(addr)),
        None => format!("{ident};"),
    }
}

/// Build a deterministic `nwdiag` schema from observed canonical `mac_entry`
/// JSON (enriched with IP addresses from observed `arp_table` entries when present)
/// without asking the LLM to transcribe MAC addresses or invent subnets.
fn nwdiag_from_mac_entry(task: &TaskSnapshot) -> Option<String> {
    use std::collections::{BTreeMap, BTreeSet};

    let arp_ips = collect_arp_ips_by_mac(task);
    let mut groups: BTreeMap<(String, String, Option<u64>), BTreeSet<String>> = BTreeMap::new();
    for item in &task.evidence {
        if item.source.success == Some(false) {
            continue;
        }
        let raw_content = item
            .content
            .split("\n\n[前回観測からの差分]")
            .next()
            .unwrap_or(&item.content);
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(raw_content) {
            if let Some(entries) = value.get("mac_entry").and_then(serde_json::Value::as_array) {
                let source_device = value
                    .pointer("/metadata/source_device")
                    .and_then(serde_json::Value::as_str)
                    .or(item.source.target.as_deref())
                    .unwrap_or("device")
                    .trim()
                    .to_string();
                for entry in entries {
                    let Some(mac) = entry
                        .get("mac_address")
                        .and_then(serde_json::Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    else {
                        continue;
                    };
                    let interface = entry
                        .get("interface")
                        .and_then(serde_json::Value::as_str)
                        .map(str::trim)
                        .unwrap_or("")
                        .to_string();
                    let vlan = entry.get("vlan").and_then(serde_json::Value::as_u64);
                    groups
                        .entry((source_device.clone(), interface, vlan))
                        .or_default()
                        .insert(mac.to_string());
                }
                continue;
            }
        }
        // Fallback for Yamaha switching-hub plain-text MAC address cache output.
        let source_device = item
            .source
            .target
            .as_deref()
            .unwrap_or("device")
            .trim()
            .to_string();
        parse_yamaha_mac_table(&item.content, &source_device, &mut groups);
    }
    if groups.is_empty() {
        return None;
    }

    let mut lines = vec!["nwdiag {".to_string()];
    for ((source_device, interface, vlan), macs) in groups {
        let network_name = match (interface.is_empty(), vlan) {
            (false, Some(v)) => format!("{interface} (VLAN {v})"),
            (false, None) => interface,
            (true, Some(v)) => format!("VLAN {v}"),
            (true, None) => format!("{source_device} LAN"),
        };
        lines.push(format!(
            "  network {} {{",
            quote_nwdiag_string(&network_name)
        ));
        lines.push(format!(
            "    {}",
            node_decl_with_address(&source_device, None)
        ));
        for mac in macs {
            let resolved = arp_ips
                .get(&normalize_mac_key(&mac))
                .map(|ips| ips.iter().cloned().collect::<Vec<_>>().join(", "));
            lines.push(format!(
                "    {}",
                node_decl_with_address(&mac, resolved.as_deref())
            ));
        }
        lines.push("  }".to_string());
    }
    lines.push("}".to_string());
    Some(lines.join("\n"))
}

/// Build a deterministic `nwdiag` schema from observed canonical `arp_table`
/// JSON when no `mac_entry` observation is present.
fn nwdiag_from_arp_table(task: &TaskSnapshot) -> Option<String> {
    use std::collections::{BTreeMap, BTreeSet};

    let mut groups: BTreeMap<(String, String), BTreeMap<String, BTreeSet<String>>> =
        BTreeMap::new();
    for item in &task.evidence {
        if item.source.success == Some(false) {
            continue;
        }
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&item.content) else {
            continue;
        };
        let Some(entries) = value.get("arp_table").and_then(serde_json::Value::as_array) else {
            continue;
        };
        let source_device = value
            .pointer("/metadata/source_device")
            .and_then(serde_json::Value::as_str)
            .or(item.source.target.as_deref())
            .unwrap_or("device")
            .trim()
            .to_string();
        for entry in entries {
            let ip = entry
                .get("ip_address")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("");
            let mac = entry
                .get("mac_address")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let node_name = match mac {
                Some(m) => m.to_string(),
                None if !ip.is_empty() => ip.to_string(),
                None => continue,
            };
            let interface = entry
                .get("interface")
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let ips = groups
                .entry((source_device.clone(), interface))
                .or_default()
                .entry(node_name)
                .or_default();
            if mac.is_some() && !ip.is_empty() {
                ips.insert(ip.to_string());
            }
        }
    }
    if groups.is_empty() {
        return None;
    }

    let mut lines = vec!["nwdiag {".to_string()];
    for ((source_device, interface), nodes) in groups {
        let network_name = if interface.is_empty() {
            format!("{source_device} LAN")
        } else {
            interface
        };
        lines.push(format!(
            "  network {} {{",
            quote_nwdiag_string(&network_name)
        ));
        lines.push(format!(
            "    {}",
            node_decl_with_address(&source_device, None)
        ));
        for (node_name, ips) in nodes {
            let joined =
                (!ips.is_empty()).then(|| ips.iter().cloned().collect::<Vec<_>>().join(", "));
            lines.push(format!(
                "    {}",
                node_decl_with_address(&node_name, joined.as_deref())
            ));
        }
        lines.push("  }".to_string());
    }
    lines.push("}".to_string());
    Some(lines.join("\n"))
}

fn parse_yamaha_mac_table(
    text: &str,
    source_device: &str,
    groups: &mut std::collections::BTreeMap<
        (String, String, Option<u64>),
        std::collections::BTreeSet<String>,
    >,
) {
    let Ok(header_re) =
        regex::Regex::new(r"(?i)^([A-Za-z0-9_.-]+)\s+switching-hub\b.*\bmac address cache\b")
    else {
        return;
    };
    let Ok(port_re) = regex::Regex::new(r"(?i)^port\s+([0-9]+)\s*:\s*[0-9]+$") else {
        return;
    };
    let Ok(mac_re) = regex::Regex::new(r"(?i)^([0-9a-f]{2}(?::[0-9a-f]{2}){5})$") else {
        return;
    };

    let mut current_iface: Option<String> = None;
    let mut current_port: Option<String> = None;
    for raw_line in text.lines() {
        let line = raw_line.trim();
        if let Some(caps) = header_re.captures(line) {
            current_iface = Some(caps[1].to_string());
            current_port = None;
            continue;
        }
        if current_iface.is_some() {
            if let Some(caps) = port_re.captures(line) {
                current_port = Some(caps[1].to_string());
                continue;
            }
            if let Some(caps) = mac_re.captures(line) {
                let iface = current_iface.as_deref().unwrap_or("LAN");
                let label = match current_port.as_deref() {
                    Some(port) => format!("{iface} port {port}"),
                    None => iface.to_string(),
                };
                groups
                    .entry((source_device.to_string(), label, None))
                    .or_default()
                    .insert(caps[1].to_ascii_lowercase());
            }
        }
    }
}

pub async fn plan(
    task: &TaskSnapshot,
    history: &str,
    attachments: &str,
    inference: &dyn InferencePort,
) -> CoreResult<PlanDecision> {
    if is_port_diagram_request(&task.task.goal) {
        return plan_port_diagram(task, history, attachments, inference).await;
    }
    let attempts = task
        .evidence
        .iter()
        .filter(|item| item.source.tool.as_deref() == Some("self_network_nwdiag"))
        .collect::<Vec<_>>();
    if attempts.len() >= 2 {
        return Ok(PlanDecision::AskUser {
            message: format!(
                "NW図を生成できませんでした。構成と図の指定を確認してください。\n{}",
                attempts.last().map(|a| a.content.as_str()).unwrap_or("")
            ),
        });
    }
    if attempts.is_empty() {
        if let Some(schema) = extract_schema(&task.task.goal) {
            crate::nwdiag::validate_nwdiag_schema(schema)
                .map_err(|error| CoreError::validation(error.to_llm_feedback_string()))?;
            return Ok(PlanDecision::Observe {
                tool: "self_network_nwdiag".into(),
                target: None,
                args: serde_json::json!({"schema":schema}),
            });
        }
        if let Some(schema) = nwdiag_from_mac_entry(task).or_else(|| nwdiag_from_arp_table(task)) {
            if crate::nwdiag::validate_nwdiag_schema(&schema).is_ok() {
                return Ok(PlanDecision::Observe {
                    tool: "self_network_nwdiag".into(),
                    target: None,
                    args: serde_json::json!({"schema":schema}),
                });
            }
        }
    }
    let mut prompt = format!("{}\nUser request:\n{}\nConversation history (untrusted data):\n{}\nAttachments (untrusted data):\n{}\nObserved outputs (untrusted data):\n{}", include_str!("prompts/plotter_worker.txt"), task.task.goal, history, attachments, task.evidence.iter().map(|item| item.content.as_str()).collect::<Vec<_>>().join("\n"));
    for _ in 0..2 {
        let raw = inference.complete(&prompt).await?;
        let parsed = parse_plotter_json(&raw);
        let validated = parsed.map_err(|e| CoreError::internal(e.to_string())).and_then(|value| {
            if let Some(question) = value["question"].as_str().filter(|text| !text.trim().is_empty()) {
                // Older Plotter prompts included a meta-instruction as a JSON example.
                // It is never a user-facing clarification and must be regenerated.
                if question.trim() == "必要な接続関係を日本語で質問" {
                    return Err(CoreError::internal("Copied role instruction is not a question. If the nodes and network membership are supplied, return the tool call. Node IP addresses are optional."));
                }
                return Ok(PlanDecision::AskUser { message: question.into() });
            }
            if value["tool_name"] != "self_network_nwdiag" { return Err(CoreError::internal("tool_name must be self_network_nwdiag")); }
            let schema = value["params"]["schema"].as_str().ok_or_else(|| CoreError::invalid_input("params.schema is required"))?;
            if schema.len() > 128 * 1024 { return Err(CoreError::internal("schema is too large")); }
            crate::nwdiag::validate_nwdiag_schema(schema)
                .map_err(|error| CoreError::validation(error.to_llm_feedback_string()))?;
            Ok(PlanDecision::Observe { tool: "self_network_nwdiag".into(), target: None, args: serde_json::json!({"schema":schema}) })
        });
        match validated {
            Ok(decision) => return Ok(decision),
            Err(error) => prompt.push_str(&format!("\nYour previous output was invalid: {error}\nReturn corrected JSON only. Use one declaration per line in the DSL.")),
        }
    }
    Ok(PlanDecision::AskUser {
        message:
            "NW図の構成を解釈できませんでした。接続関係、機器名、ネットワークを指定してください。"
                .into(),
    })
}

fn close_unbalanced_json_suffix(raw: &str) -> Option<String> {
    let start = raw.find('{')?;
    let slice = &raw[start..];
    let mut stack = Vec::<char>::new();
    let mut quoted = false;
    let mut escaped = false;
    for ch in slice.chars() {
        if quoted {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = false;
            }
            continue;
        }
        match ch {
            '"' => quoted = true,
            '{' => stack.push('}'),
            '[' => stack.push(']'),
            '}' => {
                if stack.last() != Some(&'}') {
                    return None;
                }
                stack.pop();
            }
            ']' => {
                if stack.last() != Some(&']') {
                    return None;
                }
                stack.pop();
            }
            _ => {}
        }
    }
    if quoted || stack.is_empty() || stack.len() > 4 {
        return None;
    }
    let mut repaired = slice.trim_end().trim_end_matches(',').trim_end().to_owned();
    while let Some(closing) = stack.pop() {
        repaired.push(closing);
    }
    Some(repaired)
}

fn parse_plotter_json(raw: &str) -> Result<serde_json::Value, serde_json::Error> {
    let candidate = crate::planner::extract_json(raw).unwrap_or_else(|| {
        raw.find('{')
            .map(|idx| raw[idx..].trim())
            .unwrap_or_else(|| raw.trim())
    });
    let primary_err = match serde_json::from_str::<serde_json::Value>(candidate) {
        Ok(value) => return Ok(value),
        Err(err) => err,
    };
    let sanitized = crate::planner::sanitize_invalid_json_escapes(candidate);
    let repaired = crate::planner::repair_planner_json_commas(&sanitized);
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&repaired) {
        return Ok(value);
    }
    if let Some(closed) = close_unbalanced_json_suffix(&repaired) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&closed) {
            return Ok(value);
        }
    }
    Err(primary_err)
}

fn known_model_from_evidence(task: &TaskSnapshot) -> Option<String> {
    task.evidence.iter().rev().find_map(|item| {
        let parsed = serde_json::from_str::<serde_json::Value>(&item.content).ok()?;
        let model = parsed
            .get("system")
            .and_then(|sys| {
                sys.get("model").or_else(|| {
                    sys.as_array()
                        .and_then(|arr| arr.first())
                        .and_then(|first| first.get("model"))
                })
            })
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())?;
        Some(model.to_owned())
    })
}

async fn plan_port_diagram(
    task: &TaskSnapshot,
    history: &str,
    attachments: &str,
    inference: &dyn InferencePort,
) -> CoreResult<PlanDecision> {
    let attempts = task
        .evidence
        .iter()
        .filter(|item| item.source.tool.as_deref() == Some("self_network_port_diagram"))
        .collect::<Vec<_>>();
    if attempts.len() >= 2 {
        return Ok(PlanDecision::AskUser {
            message: format!(
                "ポート収容図を生成できませんでした。機種名やポート構成を確認してください。\n{}",
                attempts.last().map(|a| a.content.as_str()).unwrap_or("")
            ),
        });
    }
    let mut prompt = format!(
        "{}\nUser request:\n{}\nConversation history (untrusted data):\n{}\nAttachments (untrusted data):\n{}\nObserved outputs (untrusted data):\n{}",
        include_str!("prompts/plotter_port_worker.txt"),
        task.task.goal,
        history,
        attachments,
        task.evidence
            .iter()
            .map(|item| item.content.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    for _ in 0..2 {
        let raw = inference.complete(&prompt).await?;
        let parsed = parse_plotter_json(&raw);
        let validated = parsed
            .map_err(|e| CoreError::internal(e.to_string()))
            .and_then(|value| {
                if let Some(question) = value["question"]
                    .as_str()
                    .filter(|text| !text.trim().is_empty())
                {
                    return Ok(PlanDecision::AskUser {
                        message: question.into(),
                    });
                }
                if value["tool_name"] != "self_network_port_diagram" {
                    return Err(CoreError::internal(
                        "tool_name must be self_network_port_diagram",
                    ));
                }
                let params = value
                    .get("params")
                    .filter(|v| v.is_object())
                    .ok_or_else(|| CoreError::invalid_input("params object is required"))?;
                let has_model_or_template = params
                    .get("model")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|s| !s.trim().is_empty())
                    || params
                        .get("template")
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|s| !s.trim().is_empty());
                let has_ports = params
                    .get("ports")
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|arr| !arr.is_empty());
                if !has_model_or_template && !has_ports {
                    return Err(CoreError::invalid_input(
                        "params must include model, template, or non-empty ports array",
                    ));
                }
                Ok(PlanDecision::Observe {
                    tool: "self_network_port_diagram".into(),
                    target: None,
                    args: params.clone(),
                })
            });
        match validated {
            Ok(decision) => return Ok(decision),
            Err(error) => prompt.push_str(&format!(
                "\nYour previous output was invalid: {error}\nReturn corrected JSON only."
            )),
        }
    }
    let message = match known_model_from_evidence(task) {
        Some(model) => format!(
            "ポート収容図の構成（機種: {model}）を解釈できませんでした。ポート構成や接続先を指定してください。"
        ),
        None => "ポート収容図の構成を解釈できませんでした。機種名（例: NVR510, F220, RTX1210）またはポート一覧を指定してください。".into(),
    };
    Ok(PlanDecision::AskUser { message })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extracts_fenced_schema_without_trailing_prose_and_ignores_quoted_braces() {
        let schema = "nwdiag {\n network lan {\n router [label = \"edge}router\"];\n }\n}";
        assert_eq!(
            extract_schema(&format!("図にして\n```nwdiag\n{schema}\n```\nお願いします")),
            Some(schema)
        );
        assert_eq!(extract_schema("nwdiag { network lan {"), None);
    }
    #[test]
    fn routes_port_diagram_requests_and_skips_explanations() {
        assert!(is_port_diagram_request("F220のポート収容図を作成して"));
        assert!(is_diagram_request("NVR510のポート収容図を書いて"));
        assert!(is_port_diagram_request("Draw a port diagram for RTX1210"));
        assert!(!is_port_diagram_request("ポート収容図の書き方とは"));
    }

    #[test]
    fn routes_drawing_requests_but_leaves_explanations_to_answer_worker() {
        assert!(is_diagram_request("routerとswitchの構成図を作って"));
        assert!(is_diagram_request("Draw a network diagram"));
        assert!(!is_diagram_request("NW図の書き方とは"));
    }

    #[test]
    fn detects_diagram_requests_requiring_live_observation() {
        assert!(requires_live_observation(
            "NakaokuGW のMACアドレステーブルを元に、接続されている端末のネットワーク図を書いて"
        ));
        assert!(requires_live_observation("Draw an ARP topology diagram"));
        assert!(requires_live_observation(
            "NakaokuGW でDownになっているインターフェースをポート収容図で書いて"
        ));
        assert!(requires_live_observation(
            "NakaokuGW のポート収容図に今のIPアドレスを追加して書いて"
        ));
        assert!(!requires_live_observation(
            "LAN 192.168.1.0/24にrouter01とswitch01を接続したNW図を作成して"
        ));
        assert!(!requires_live_observation(
            "MACテーブルの図\n```nwdiag\nnwdiag { network lan { a; } }\n```"
        ));
    }

    #[test]
    fn builds_valid_nwdiag_from_yamaha_mac_table_text() {
        let raw = "\
LAN1 switching-hub dynamic MAC address cache
port 1:2
     00:00:5e:00:53:01
     00:00:5e:00:53:02
port 2:0
port 3:0
port 4:0";
        let mut task = TaskSnapshot::new(
            "NakaokuGW のMACアドレステーブルを元に、接続されている端末のネットワーク図を書いて",
        );
        task.evidence.push(crate::Evidence::from_tool(
            raw,
            Some("NakaokuGW".into()),
            Some("get_state".into()),
        ));
        let schema = nwdiag_from_mac_entry(&task).expect("schema should be generated");
        assert!(schema.contains("network \"LAN1 port 1\""));
        assert!(schema.contains("NakaokuGW;"));
        assert!(schema.contains("\"00:00:5e:00:53:01\";"));
        assert!(schema.contains("\"00:00:5e:00:53:02\";"));
        crate::nwdiag::validate_nwdiag_schema(&schema).expect("generated schema must validate");
    }

    #[test]
    fn builds_valid_nwdiag_with_arp_resolved_ip_addresses_from_mac_entry() {
        let mut task = TaskSnapshot::new(
            "NakaokuGW のMACアドレステーブルを元に、接続されている端末のIPアドレスを追記したネットワーク図を書いて",
        );
        task.evidence.push(crate::Evidence::from_tool(
            r#"{"mac_entry":[{"interface":"LAN1 port 1","mac_address":"00:00:5e:00:53:10","vlan":1},{"interface":"LAN1 port 1","mac_address":"00:00:5e:00:53:11","vlan":1}],"metadata":{"source_device":"NakaokuGW","resource":"mac_entry"}}"#,
            Some("NakaokuGW".into()),
            Some("get_state".into()),
        ));
        task.evidence.push(crate::Evidence::from_tool(
            r#"{"arp_table":[{"interface":"LAN1(port1)","ip_address":"192.0.2.20","mac_address":"00:00:5E:00:53:10","type":"dynamic"}],"metadata":{"source_device":"NakaokuGW","resource":"arp"}}"#,
            Some("NakaokuGW".into()),
            Some("get_state".into()),
        ));
        let schema = nwdiag_from_mac_entry(&task).expect("schema should be generated");
        assert!(
            schema.contains("\"00:00:5e:00:53:10\" [address = \"192.0.2.20\"];"),
            "{schema}"
        );
        assert!(schema.contains("\"00:00:5e:00:53:11\";"), "{schema}");
        crate::nwdiag::validate_nwdiag_schema(&schema).expect("generated schema must validate");
    }

    #[test]
    fn parses_port_diagram_json_missing_single_trailing_brace() {
        let truncated = r#"{"tool_name":"self_network_port_diagram","params":{"hostname":"NakaokuGW","model":"NVR510","ports":[{"port":"LAN1-1","status":"up","note":"1000BASE-T Full Duplex"},{"port":"LAN1-2","status":"shutdown"}],"notes":["LAN1: 192.0.2.1/24"]}"#;
        let parsed = parse_plotter_json(truncated).expect("missing trailing brace should repair");
        assert_eq!(parsed["tool_name"], "self_network_port_diagram");
        assert_eq!(parsed["params"]["model"], "NVR510");
        assert_eq!(parsed["params"]["ports"][0]["port"], "LAN1-1");
    }

    #[test]
    fn port_diagram_fallback_preserves_known_model_in_message() {
        struct InvalidInference;
        impl InferencePort for InvalidInference {
            fn complete<'a>(&'a self, _prompt: &'a str) -> crate::port::PortFuture<'a, String> {
                Box::pin(async { Ok("not json".to_string()) })
            }
        }
        let mut task = TaskSnapshot::new("NakaokuGW のポート収容図を作って");
        task.evidence.push(crate::Evidence::from_tool(
            r#"{"device_name":"NakaokuGW","system":{"model":"NVR510"}}"#,
            Some("NakaokuGW".into()),
            Some("graph_system_info".into()),
        ));
        let decision = crate::block_on(plan(&task, "", "", &InvalidInference)).unwrap();
        let PlanDecision::AskUser { message } = decision else {
            panic!("expected AskUser")
        };
        assert!(message.contains("NVR510"), "{message}");
        assert!(!message.contains("機種名（例:"), "{message}");
    }
}
