use crate::port::PlanDecision;
use crate::TaskSnapshot;
use serde::{Deserialize, Serialize};

/// Non-secret inventory shared by planning and device adapters.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredDevice {
    #[serde(default)]
    pub id: Option<String>,
    pub hostname: String,
    #[serde(default)]
    pub ip: Option<String>,
    #[serde(default)]
    pub device_type: Option<String>,
}

pub fn rag_brand_for_device_type(kind: &str) -> Option<&'static str> {
    match kind.trim().to_lowercase().as_str() {
        "yamaha" | "yamaha_rtx" => Some("yamaha"),
        "cisco" | "cisco_ios" | "cisco_xe" | "cisco_xr" | "cisco_nxos" => Some("cisco_ios"),
        "juniper" | "junos" | "juniper_junos" => Some("juniper_junos"),
        "furukawa" | "fitelnet" | "furukawa_fitelnet" | "f220" | "fx201" | "fx310" => {
            Some("furukawa_fitelnet")
        }
        "nec" | "nec_ix" | "univerge_ix" | "ix2000" | "ix3000" | "ix2107" | "ix2215" | "ix2235"
        | "ix2310" | "ix3315" => Some("nec_ix"),
        "arista" | "arista_eos" => Some("arista_eos"),
        "fortinet" | "fortigate" | "fortios" => Some("fortinet"),
        "a10" | "a10_ax" | "a10_vthreads" => Some("a10"),
        "paloalto" | "palo_alto" | "panos" | "paloalto_panos" => Some("paloalto_panos"),
        _ => None,
    }
}

/// Resolve manual questions from inventory, without treating a request for
/// instructions as authorization to change the device.
pub fn registered_manual_query(
    goal: &str,
    inventory: &[RegisteredDevice],
) -> Option<(String, serde_json::Value)> {
    let lower = goal.to_lowercase();
    if ![
        "方法",
        "手順",
        "使い方",
        "設定例",
        "説明して",
        "仕組み",
        "とは",
        "how to",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
        || [
            "設定して",
            "変更して",
            "投入して",
            "削除して",
            "確認して",
            "取得して",
            "実行して",
        ]
        .iter()
        .any(|marker| lower.contains(marker))
        || !crate::reference_context::needs_selected_references(goal)
    {
        return None;
    }
    let matches = inventory
        .iter()
        .filter(|device| {
            !device.hostname.is_empty() && lower.contains(&device.hostname.to_lowercase())
                || device
                    .ip
                    .as_deref()
                    .is_some_and(|ip| !ip.is_empty() && lower.contains(ip))
        })
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return None;
    }
    let device = matches[0];
    let kind = device
        .device_type
        .as_deref()
        .unwrap_or_default()
        .to_lowercase();
    let brand = rag_brand_for_device_type(&kind);
    let mut args = serde_json::json!({"query":goal, "expand_documents":true});
    if let Some(brand) = brand {
        // Device aliases carry no meaning in a manual embedding search.
        let mut query = regex::Regex::new(&format!("(?i){}", regex::escape(&device.hostname)))
            .ok()?
            .replace_all(goal, kind.as_str())
            .into_owned();
        if let Some(ip) = device.ip.as_deref().filter(|ip| !ip.is_empty()) {
            query = query.replace(ip, &kind);
        }
        args["query"] = query.into();
        args["brand"] = brand.into();
    }
    Some((device.hostname.clone(), args))
}

// Resolve explicit ARP reads from caller-supplied, non-secret inventory rather
// than asking the model to invent a tool or choose an arbitrary device.
pub fn registered_arp_decision(
    task: &TaskSnapshot,
    inventory: &[RegisteredDevice],
) -> Option<PlanDecision> {
    let goal = task.task.goal.to_lowercase();
    let is_compound_or_summary = [
        "ndp",
        "ipv6",
        "近隣",
        "隣接",
        "neighbor",
        "neighbour",
        "route",
        "routing",
        "ルート",
        "経路",
        "interface",
        "インタフェース",
        "インターフェース",
        "config",
        "コンフィグ",
        "設定",
        "lldp",
        "bgp",
        "ospf",
        "isis",
        "bfd",
        "vrrp",
        "lacp",
        "vlan",
        "nat",
        "dhcp",
        "dns",
        "snmp",
        "vpn",
        "ipsec",
        "macテーブル",
        "mac table",
        "macアドレス表",
        "macエントリ",
        "mac_entry",
        "ping",
        "ピング",
        "traceroute",
        "トレース",
        "および",
        "あわせて",
        "合わせて",
        "両方",
        "に加えて",
        "も確認",
        "も取得",
        "も表示",
        "も調べ",
        "要約",
        "まとめ",
        "整理",
        "分析",
        "比較",
        "summarize",
        "summary",
        "analyze",
        "analyse",
    ]
    .iter()
    .any(|word| goal.contains(word));
    if !goal.contains("arp")
        || is_compound_or_summary
        || crate::dispatch::is_explanatory_request(&goal)
        || ["方法", "手順", "教えて"]
            .iter()
            .any(|word| goal.contains(word))
        || crate::dispatch::is_configuration_change_request(&goal)
        || crate::dispatch::arp_mac_target(&goal).is_some()
        || !["確認", "取得", "表示", "調べ", "check", "show", "get"]
            .iter()
            .any(|verb| goal.contains(verb))
    {
        return None;
    }
    let matches_alias =
        |alias: &str, text: &str| !alias.trim().is_empty() && text.contains(&alias.to_lowercase());
    let direct = inventory
        .iter()
        .filter(|device| {
            matches_alias(&device.hostname, &goal)
                || device
                    .ip
                    .as_deref()
                    .is_some_and(|ip| matches_alias(ip, &goal))
        })
        .collect::<Vec<_>>();
    let candidates = if direct.is_empty() {
        inventory
            .iter()
            .filter(|device| {
                device
                    .device_type
                    .as_deref()
                    .is_some_and(|kind| matches_alias(kind, &goal))
            })
            .collect::<Vec<_>>()
    } else {
        direct
    };
    let selection = task
        .evidence
        .iter()
        .rev()
        .find_map(|item| item.content.strip_prefix("__USER_CHOICE__"));
    let chosen = selection.and_then(|selection| {
        let selection = selection.trim().to_lowercase();
        if let Ok(index) = selection.parse::<usize>() {
            candidates.get(index.wrapping_sub(1)).copied()
        } else {
            candidates.iter().copied().find(|device| {
                device.hostname.to_lowercase() == selection
                    || device
                        .ip
                        .as_deref()
                        .is_some_and(|ip| ip.to_lowercase() == selection)
            })
        }
    });
    let target = chosen.or_else(|| (candidates.len() == 1).then(|| candidates[0]));
    let Some(device) = target else {
        let message = if candidates.is_empty() {
            "ARP確認の対象を登録機器から特定できません。機器を登録し、機器名またはIPアドレスを指定してください。".to_string()
        } else {
            format!(
                "ARP確認の対象が複数あります。番号、機器名またはIPアドレスを指定してください。\n{}",
                candidates
                    .iter()
                    .enumerate()
                    .map(|(index, device)| format!("{}. {}", index + 1, device.hostname))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        };
        return Some(PlanDecision::AskUser { message });
    };
    if let Some(observation) = task.evidence.iter().rev().find(|item| {
        item.source.tool.as_deref() == Some("get_state")
            && item.source.target.as_deref() == Some(device.hostname.as_str())
            && item.source.request.as_deref().is_some_and(|request| {
                serde_json::from_str::<serde_json::Value>(request)
                    .ok()
                    .is_some_and(|args| args["resource"] == "arp")
            })
    }) {
        return Some(PlanDecision::Complete {
            brief: format!(
                "{} のARP確認結果です。\n\n```text\n{}\n```",
                device.hostname, observation.content
            ),
        });
    }
    Some(PlanDecision::Observe {
        tool: "get_state".into(),
        target: Some(device.hostname.clone()),
        args: serde_json::json!({"device":device.hostname,"resource":"arp"}),
    })
}

pub(crate) fn resolve_registered_hostname(name: &str, inventory: &[RegisteredDevice]) -> String {
    let matches = inventory
        .iter()
        .filter(|d| {
            d.hostname.eq_ignore_ascii_case(name)
                || d.id.as_deref() == Some(name)
                || d.ip.as_deref() == Some(name)
        })
        .collect::<Vec<_>>();
    if matches.len() == 1 {
        matches[0].hostname.clone()
    } else {
        name.to_owned()
    }
}

pub(crate) fn normalize_routing_family(args: &serde_json::Value) -> &'static str {
    let raw = args
        .get("family")
        .or_else(|| args.get("ip_version"))
        .or_else(|| args.get("protocol"))
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .map(str::to_ascii_lowercase);
    match raw.as_deref() {
        Some("ipv4" | "v4" | "ip") => "ipv4",
        Some("ipv6" | "v6") => "ipv6",
        _ => "all",
    }
}

/// Compare operations, not just tool names. Local probes may use a saved
/// display name, its address, or either historical TCP tool ID.
pub(crate) fn observed_request<'a>(
    task: &'a TaskSnapshot,
    tool: &str,
    target: Option<&str>,
    args: &serde_json::Value,
    inventory: &[RegisteredDevice],
) -> Option<&'a crate::Evidence> {
    fn key(
        tool: &str,
        target: Option<&str>,
        args: &serde_json::Value,
        inventory: &[RegisteredDevice],
    ) -> serde_json::Value {
        let tool = if tool == "self_network_test_net_connection" {
            "self_network_test_connection"
        } else {
            tool
        };
        let local = matches!(
            tool,
            "self_network_ping"
                | "self_network_traceroute"
                | "self_network_test_connection"
                | "self_network_route"
        );
        let mut args = args.clone();
        let clean_target = target.map(str::trim).filter(|s| !s.is_empty());
        let device_arg = args
            .get("device")
            .or_else(|| args.get("target"))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let resolve_device_target = || {
            clean_target
                .or(device_arg.as_deref())
                .map(|name| resolve_registered_hostname(name, inventory))
        };
        let mut canonical_target = clean_target.map(str::to_owned);
        if tool == "get_state" {
            canonical_target = resolve_device_target();
            let redundant_device = args["device"].as_str().is_some_and(|device| {
                let trimmed = device.trim();
                !trimmed.is_empty()
                    && Some(resolve_registered_hostname(trimmed, inventory)) == canonical_target
            });
            if let Some(object) = args.as_object_mut() {
                if redundant_device {
                    object.remove("device");
                }
                object.retain(|key, _| {
                    [
                        "device",
                        "resource",
                        "interface",
                        "refresh",
                        "mac",
                        "family",
                    ]
                    .contains(&key.as_str())
                });
                object
                    .entry("refresh")
                    .or_insert(serde_json::Value::Bool(false));
                if let Some(interface) = object
                    .get("interface")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_ascii_lowercase)
                {
                    object.insert("interface".into(), interface.into());
                }
            }
        } else if matches!(tool, "fetch_config" | "fetch_arp") {
            canonical_target = resolve_device_target();
            args = serde_json::json!({});
        } else if tool == "fetch_routing" {
            canonical_target = resolve_device_target();
            let family = normalize_routing_family(&args);
            args = serde_json::json!({"family": family});
        } else if tool == "network_show" {
            canonical_target = resolve_device_target();
            if let Some(object) = args.as_object_mut() {
                object.remove("device");
                object.remove("target");
                if let Some(cmd) = object
                    .get("command")
                    .and_then(serde_json::Value::as_str)
                    .map(|s| s.trim().to_ascii_lowercase())
                {
                    object.insert("command".into(), cmd.into());
                }
            }
        }
        if local {
            if let Some(host) = args["host"].as_str() {
                let matches = inventory
                    .iter()
                    .filter(|device| {
                        device.hostname.eq_ignore_ascii_case(host)
                            || device.id.as_deref() == Some(host)
                    })
                    .collect::<Vec<_>>();
                let host = if matches.len() == 1 {
                    matches[0].ip.as_deref().unwrap_or(host)
                } else {
                    host
                };
                let host = host
                    .trim()
                    .parse::<std::net::IpAddr>()
                    .map(|ip| ip.to_string())
                    .unwrap_or_else(|_| host.trim().to_ascii_lowercase());
                args["host"] = host.into();
            }
            if tool == "self_network_test_connection" {
                if let Some(object) = args.as_object_mut() {
                    object.retain(|key, _| ["host", "port", "protocol"].contains(&key.as_str()));
                    let protocol = object
                        .get("protocol")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("tcp")
                        .to_ascii_lowercase();
                    object.insert("protocol".into(), protocol.into());
                }
            }
        }
        serde_json::json!({"tool":tool,"target":if local {None} else {canonical_target},"args":args})
    }
    let proposed = key(tool, target, args, inventory);
    task.evidence.iter().rev().find(|item| {
        item.provenance.origin == crate::domain::evidence::ProvenanceOrigin::Tool
            && item.source.tool.as_deref().is_some_and(|executed_tool| {
                item.source
                    .request
                    .as_deref()
                    .and_then(|request| serde_json::from_str::<serde_json::Value>(request).ok())
                    .is_some_and(|executed_args| {
                        let executed = key(
                            executed_tool,
                            item.source.target.as_deref(),
                            &executed_args,
                            inventory,
                        );
                        executed == proposed
                            || (proposed["tool"] == "fetch_routing"
                                && executed["tool"] == "fetch_routing"
                                && executed["target"] == proposed["target"]
                                && executed["args"]["family"] == "all")
                    })
            })
    })
}

pub(super) fn observation_succeeded(item: &crate::Evidence) -> bool {
    item.source.success != Some(false) && !item.content.starts_with("FastRouter execution failed:")
}

/// Only complete a whole, single-probe request; compound goals still need planning.
pub(super) fn single_ping_request(goal: &str) -> Option<crate::dispatch::LegacyShortcut> {
    let pattern = regex::Regex::new(
        r"(?ix)^(?:[a-z0-9][a-z0-9_.:-]*\s*(?:に|へ|を)\s*(?:ping|ピング)\s*(?:して|してください|を実行して|を実行してください)|(?:ping|ピング)\s+[a-z0-9][a-z0-9_.:-]*\s*(?:して|してください|を実行して|を実行してください))\s*[。！!]?\s*$"
    ).ok()?;
    pattern
        .is_match(goal.trim())
        .then(|| crate::dispatch::legacy_shortcut(goal))
        .flatten()
}

/// Identify a single-target statistics request independently of command routing.
/// Natural-language goals may enter through the planner rather than FastRouter.
pub(crate) fn ping_statistics_target(goal: &str) -> Option<String> {
    let normalized = goal.to_lowercase();
    if !["ping", "ピング", "疎通"]
        .iter()
        .any(|term| normalized.contains(term))
        || ![
            "成功率",
            "応答率",
            "損失率",
            "パケットロス",
            "統計",
            "送信数",
            "受信数",
        ]
        .iter()
        .any(|term| normalized.contains(term))
        || [
            "traceroute",
            "trace",
            "トレース",
            "tcp",
            "udp",
            "ポート",
            "設定",
            "nw図",
            "経路",
        ]
        .iter()
        .any(|term| normalized.contains(term))
    {
        return None;
    }
    let tokens = regex::Regex::new(r"[a-z0-9][a-z0-9_.:%-]*").ok()?;
    let hosts = tokens
        .find_iter(&normalized)
        .map(|item| item.as_str().trim_end_matches('.'))
        .filter(|token| {
            token.parse::<std::net::IpAddr>().is_ok()
                || token.contains('.')
                    && token
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        })
        .collect::<std::collections::HashSet<_>>();
    if hosts.len() != 1 {
        return None;
    }
    hosts.into_iter().next().map(str::to_owned)
}

pub(super) fn ping_statistics_answer(goal: &str, output: &str) -> Option<String> {
    ping_statistics_target(goal)?;
    let stats = regex::Regex::new(r"(?m)(\d+) packets transmitted,\s*(\d+) (?:packets )?received,\s*([0-9]+(?:\.[0-9]+)?)% packet loss").ok()?;
    let values = stats.captures(output)?;
    let sent: u64 = values[1].parse().ok()?;
    let received: u64 = values[2].parse().ok()?;
    let loss: f64 = values[3].parse().ok()?;
    if sent == 0 || received > sent || !(0.0..=100.0).contains(&loss) {
        return None;
    }
    Some(format!(
        "パケット損失率は{}%です（{}回送信、{}回応答）。",
        &values[3], sent, received
    ))
}
