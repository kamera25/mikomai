//! Missing-observation guards, target resolution, and deterministic fallbacks
//! used during agent replanning.
use super::super::inventory::{
    normalize_routing_family, observation_succeeded, observed_request, resolve_registered_hostname,
    RegisteredDevice,
};
use crate::port::PlanDecision;
use crate::{Evidence, TaskSnapshot};

/// Identifies a registered device whose config should be inspected via `fetch_config`
/// before giving up with `ASK_HUMAN` (for example after `get_state` `interfaces`
/// returns only IPv4 addresses on an IPv6 or configuration query).
pub(super) fn missing_config_target_before_ask_human(
    task: &TaskSnapshot,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
) -> Option<String> {
    if !planning_tools.iter().any(|tool| tool == "fetch_config")
        || crate::intent::is_configuration_change_request(&task.task.goal)
        || task.evidence.iter().any(|item| {
            item.source.tool.as_deref() == Some("fetch_config") || !observation_succeeded(item)
        })
    {
        return None;
    }
    let goal_lower = task.task.goal.to_lowercase();
    let has_successful_interface_or_tunnel_state = task.evidence.iter().any(|item| {
        item.source.tool.as_deref() == Some("get_state")
            && observation_succeeded(item)
            && item.source.request.as_deref().is_some_and(|raw| {
                serde_json::from_str::<serde_json::Value>(raw)
                    .ok()
                    .is_some_and(|args| {
                        matches!(args["resource"].as_str(), Some("interfaces" | "tunnel"))
                    })
            })
    });
    let asks_config_or_ipv6 = [
        "ipv6",
        "設定",
        "config",
        "コンフィグ",
        "アドレス",
        "vlan",
        "dhcp",
        "nat",
        "filter",
        "フィルタ",
        "acl",
        "ルート",
        "route",
        "vpn",
        "ipsec",
        "tunnel",
        "トンネル",
        "エンドポイント",
        "endpoint",
        "対向",
        "snmp",
        "ospf",
        "bgp",
    ]
    .iter()
    .any(|keyword| goal_lower.contains(keyword));
    if !has_successful_interface_or_tunnel_state && !asks_config_or_ipv6 {
        return None;
    }
    let goal_matches = matching_registered_devices(&task.task.goal, inventory);
    if goal_matches.len() == 1 {
        return Some(goal_matches[0].hostname.clone());
    }
    unique_evidence_target(task, inventory, |item| {
        item.source.tool.as_deref() == Some("get_state")
    })
}

/// When `graph_impact` reports `missing_resources` containing `arp` for a registered device,
/// deterministically follow up with read-only `get_state(resource="arp")` and `get_state(resource="ndp")`
/// so the final answer includes live connected IPv4/IPv6 endpoints instead of giving up early.
pub(super) fn missing_graph_impact_arp_or_ndp_target(
    task: &TaskSnapshot,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
) -> Option<(String, &'static str)> {
    if !planning_tools.iter().any(|tool| tool == "get_state") {
        return None;
    }
    let mut missing_device: Option<String> = None;
    for item in &task.evidence {
        if item.source.tool.as_deref() != Some("graph_impact") || !observation_succeeded(item) {
            continue;
        }
        let Some(Ok(parsed)) = serde_json::Deserializer::from_str(item.content.trim_start())
            .into_iter::<serde_json::Value>()
            .next()
        else {
            continue;
        };
        let Some(arr) = parsed.get("missing_resources").and_then(|v| v.as_array()) else {
            continue;
        };
        for m in arr {
            if m.get("resource").and_then(|v| v.as_str()) == Some("arp") {
                if let Some(dev) = m.get("device").and_then(|v| v.as_str()) {
                    if let Some(reg) = inventory.iter().find(|d| {
                        d.hostname.eq_ignore_ascii_case(dev)
                            || d.id
                                .as_deref()
                                .is_some_and(|id| id.eq_ignore_ascii_case(dev))
                    }) {
                        missing_device = Some(reg.hostname.clone());
                        break;
                    }
                }
            }
        }
        if missing_device.is_some() {
            break;
        }
    }
    let device = missing_device?;
    for resource in ["arp", "ndp"] {
        let already_tried = task.evidence.iter().any(|item| {
            item.source.tool.as_deref() == Some("get_state")
                && item.source.request.as_deref().is_some_and(|raw| {
                    serde_json::from_str::<serde_json::Value>(raw)
                        .ok()
                        .is_some_and(|v| v["resource"].as_str() == Some(resource))
                })
        });
        if !already_tried {
            return Some((device, resource));
        }
    }
    None
}

pub(super) fn missing_arp_or_ndp_target(
    task: &TaskSnapshot,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
) -> Option<(String, &'static str)> {
    if !planning_tools.iter().any(|tool| tool == "get_state")
        || crate::intent::is_configuration_change_request(&task.task.goal)
        || task
            .evidence
            .iter()
            .any(|item| !observation_succeeded(item))
    {
        return None;
    }
    let goal_lower = task.task.goal.to_lowercase();
    if crate::dispatch::is_explanatory_request(&goal_lower) {
        return None;
    }
    let has_action_verb = [
        "確認",
        "取得",
        "表示",
        "調べ",
        "要約",
        "まとめ",
        "状態",
        "一覧",
        "check",
        "show",
        "get",
        "summar",
    ]
    .iter()
    .any(|verb| goal_lower.contains(verb));
    let is_manual_only = ["方法", "手順", "教えて", "how to"]
        .iter()
        .any(|word| goal_lower.contains(word))
        && !has_action_verb;
    if is_manual_only || !has_action_verb {
        return None;
    }
    let wants_ndp = [
        "ndp",
        "近隣探索",
        "近隣キャッシュ",
        "近隣テーブル",
        "隣接",
        "neighbor",
        "neighbour",
    ]
    .iter()
    .any(|keyword| goal_lower.contains(keyword));
    let wants_arp = goal_lower.contains("arp");
    if !wants_ndp && !wants_arp {
        return None;
    }

    let target_device = {
        let goal_matches = matching_registered_devices(&task.task.goal, inventory);
        if goal_matches.len() == 1 {
            Some(goal_matches[0].hostname.clone())
        } else {
            unique_evidence_target(task, inventory, |item| {
                item.source.tool.as_deref() == Some("get_state")
            })
        }
    }?;

    let has_resource = |resource: &str| {
        task.evidence.iter().any(|item| {
            if !observation_succeeded(item) {
                return false;
            }
            let same_target = evidence_device_target(item, inventory)
                .is_some_and(|t| t.eq_ignore_ascii_case(&target_device));
            if !same_target {
                return false;
            }
            match item.source.tool.as_deref() {
                Some("get_state") => item.source.request.as_deref().is_some_and(|raw| {
                    serde_json::from_str::<serde_json::Value>(raw)
                        .ok()
                        .is_some_and(|args| args["resource"] == resource)
                }),
                Some("fetch_arp") if resource == "arp" => true,
                _ => false,
            }
        })
    };

    if wants_ndp && !has_resource("ndp") {
        return Some((target_device, "ndp"));
    }
    if wants_arp && !has_resource("arp") {
        return Some((target_device, "arp"));
    }
    None
}

/// Identifies a registered device whose IPv6 routing table still needs to be
/// inspected (via `network_show` `"show ipv6 route"` or `fetch_config`) when an
/// earlier routing observation returned only IPv4 routes for an IPv6 route query.
pub(super) fn missing_ipv6_routing_target(
    task: &TaskSnapshot,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
) -> Option<String> {
    if !planning_tools
        .iter()
        .any(|tool| matches!(tool.as_str(), "network_show" | "fetch_config"))
        || crate::intent::is_configuration_change_request(&task.task.goal)
        || task
            .evidence
            .iter()
            .any(|item| !observation_succeeded(item))
    {
        return None;
    }
    let goal_lower = task.task.goal.to_lowercase();
    let asks_ipv6_routing = goal_lower.contains("ipv6")
        && ["ルーティング", "ルート", "経路", "route", "routing"]
            .iter()
            .any(|keyword| goal_lower.contains(keyword));
    if !asks_ipv6_routing {
        return None;
    }
    let has_routing_observation = task.evidence.iter().any(|item| {
        observation_succeeded(item)
            && (item.source.tool.as_deref() == Some("fetch_routing")
                || (item.source.tool.as_deref() == Some("get_state")
                    && item.source.request.as_deref().is_some_and(|raw| {
                        serde_json::from_str::<serde_json::Value>(raw)
                            .ok()
                            .is_some_and(|args| args["resource"] == "routes")
                    })))
    });
    if !has_routing_observation {
        return None;
    }
    let already_checked_ipv6 = task.evidence.iter().any(|item| {
        if !observation_succeeded(item) {
            return false;
        }
        match item.source.tool.as_deref() {
            Some("fetch_config") => true,
            Some("network_show") => item.source.request.as_deref().is_some_and(|raw| {
                let lower = raw.to_ascii_lowercase();
                lower.contains("ipv6") || lower.contains("show route")
            }),
            Some("fetch_routing") => {
                item.source
                    .request
                    .as_deref()
                    .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
                    .is_some_and(|args| normalize_routing_family(&args) == "ipv6")
                    || output_has_ipv6_route_info(&item.content)
            }
            Some("get_state") => output_has_ipv6_route_info(&item.content),
            _ => false,
        }
    });
    if already_checked_ipv6 {
        return None;
    }
    let goal_matches = matching_registered_devices(&task.task.goal, inventory);
    if goal_matches.len() == 1 {
        return Some(goal_matches[0].hostname.clone());
    }
    unique_evidence_target(task, inventory, |item| {
        matches!(
            item.source.tool.as_deref(),
            Some("fetch_routing" | "get_state")
        )
    })
}

fn output_has_ipv6_route_info(output: &str) -> bool {
    let lower = output.to_ascii_lowercase();
    if lower.contains("ipv6") || lower.contains("inet6") {
        return true;
    }
    output.split_whitespace().any(|word| {
        let token = word.trim_matches(|ch: char| matches!(ch, ',' | '(' | ')' | '[' | ']'));
        token.parse::<std::net::Ipv6Addr>().is_ok()
            || token.split_once('/').is_some_and(|(ip, prefix)| {
                ip.parse::<std::net::Ipv6Addr>().is_ok() && prefix.parse::<u8>().is_ok()
            })
    })
}

pub(super) fn is_cli_error_output(content: &str) -> bool {
    let lower = content.to_ascii_lowercase();
    content.lines().any(|line| {
        let trimmed = line.trim();
        trimmed.starts_with("エラー:") || trimmed.starts_with("エラー：")
    }) || content.contains("コマンド名を確認してください")
        || content.contains("パラメータが誤っています")
        || lower.contains("% invalid input")
        || lower.contains("% incomplete command")
        || lower.contains("% ambiguous command")
        || lower.contains("unknown command")
        || lower.contains("syntax error")
        || lower.contains("unrecognized command")
        || lower.contains("command not found")
}

pub(super) fn contains_ascii_word(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(offset) = haystack[start..].find(needle) {
        let idx = start + offset;
        let end = idx + needle.len();
        let before_ok = haystack[..idx]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_ascii_alphanumeric());
        let after_ok = haystack[end..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_alphanumeric());
        if before_ok && after_ok {
            return true;
        }
        start = end;
    }
    false
}

fn goal_asks_error_counters(goal_lower: &str) -> bool {
    [
        "エラーカウンタ",
        "error counter",
        "エラー数",
        "パケットエラー",
        "オーバーフロー",
        "送受信パケット",
        "受信パケット",
        "送信パケット",
        "パケット数",
        "カウンタ",
        "overflow",
        "packet counter",
        "crc",
        "mtu",
    ]
    .iter()
    .any(|kw| goal_lower.contains(kw))
}

pub(super) fn goal_asks_physical_port_status(goal_lower: &str) -> bool {
    let basic_kw = [
        "ポート収容",
        "収容状態",
        "リンク速度",
        "物理リンク",
        "物理ポート",
        "デュプレックス",
        "duplex",
        "未使用ポート",
        "空きポート",
        "スイッチポート",
    ]
    .iter()
    .any(|kw| goal_lower.contains(kw));
    if basic_kw {
        return true;
    }
    [
        "port1",
        "port2",
        "port3",
        "port4",
        "ポート1",
        "ポート2",
        "ポート3",
        "ポート4",
    ]
    .iter()
    .any(|kw| {
        let mut start = 0;
        while let Some(offset) = goal_lower[start..].find(kw) {
            let idx = start + offset;
            let end = idx + kw.len();
            let before_ok = !kw.is_ascii()
                || goal_lower[..idx]
                    .chars()
                    .next_back()
                    .is_none_or(|c| !c.is_ascii_alphanumeric());
            let after_ok = goal_lower[end..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_ascii_digit());
            if before_ok && after_ok {
                return true;
            }
            start = end;
        }
        false
    })
}

pub(super) fn missing_system_state_after_network_show_error(
    task: &TaskSnapshot,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
) -> Option<String> {
    if !planning_tools.iter().any(|tool| tool == "get_state")
        || crate::intent::is_configuration_change_request(&task.task.goal)
    {
        return None;
    }
    let goal_lower = task.task.goal.to_lowercase();
    let asks_system_info = [
        "バージョン",
        "version",
        "稼働時間",
        "uptime",
        "cpu",
        "メモリ",
        "memory",
        "リソース",
        "機種",
        "ファームウェア",
        "firmware",
    ]
    .iter()
    .any(|kw| goal_lower.contains(kw));
    if !asks_system_info {
        return None;
    }
    let last_failed_network_show = task.evidence.iter().rev().any(|item| {
        item.source.tool.as_deref() == Some("network_show") && is_cli_error_output(&item.content)
    });
    if !last_failed_network_show {
        return None;
    }
    let already_has_system = task.evidence.iter().any(|item| {
        observation_succeeded(item)
            && item.source.tool.as_deref() == Some("get_state")
            && item.source.request.as_deref().is_some_and(|raw| {
                serde_json::from_str::<serde_json::Value>(raw)
                    .ok()
                    .is_some_and(|args| args["resource"] == "system")
            })
    });
    if already_has_system {
        return None;
    }
    let goal_matches = matching_registered_devices(&task.task.goal, inventory);
    if goal_matches.len() == 1 {
        return Some(goal_matches[0].hostname.clone());
    }
    None
}

pub(super) fn is_multi_section_compound_goal(goal: &str) -> bool {
    let lower = goal.to_lowercase();
    let asks_system = [
        "システム稼働",
        "稼働状況",
        "稼働時間",
        "uptime",
        "osバージョン",
        "環境情報",
        "シリアル",
        "起動時刻",
        "cpu",
        "メモリ",
        "リソース",
        "機種",
    ]
    .iter()
    .any(|kw| lower.contains(kw));
    let asks_interfaces = [
        "インターフェース",
        "リンク状態",
        "リンクアップ",
        "リンクダウン",
        "interface",
        "link state",
    ]
    .iter()
    .any(|kw| lower.contains(kw));
    let asks_routing = [
        "ルーティング",
        "デフォルト経路",
        "デフォルトルート",
        "デフォルトゲートウェイ",
        "default gateway",
        "routing",
        "route",
    ]
    .iter()
    .any(|kw| lower.contains(kw));
    let asks_neighbor = [
        "arp",
        "ndp",
        "近隣探索",
        "近隣テーブル",
        "neighbor",
        "macアドレス",
        "mac アドレス",
        "macテーブル",
        "mac テーブル",
    ]
    .iter()
    .any(|kw| lower.contains(kw));
    let live_sections = [
        asks_system,
        asks_interfaces || goal_asks_error_counters(&lower),
        asks_routing,
        asks_neighbor,
    ]
    .into_iter()
    .filter(|&flag| flag)
    .count();
    let non_interface_live_section =
        asks_system || goal_asks_error_counters(&lower) || asks_routing || asks_neighbor;
    live_sections >= 2 || (non_interface_live_section && goal_asks_config(&lower))
}

fn goal_asks_config(goal_lower: &str) -> bool {
    [
        "ipv6アドレス",
        "ipv4/ipv6アドレス",
        "ipv6設定",
        "ipv6 設定",
        "ipv4/ipv6設定",
        "ipv4/ipv6 設定",
        "割り当てipv6",
        "割り当てipv4/ipv6",
        "アドレス構成",
        "現在の設定",
        "設定から",
        "設定内容",
        "設定確認",
        "設定状況",
        "設定を取得",
        "設定を実機",
        "設定を確認",
        "設定と",
        "設定の整合",
        "整合し",
        "整合性",
        "vlan",
        "nat",
        "dhcp",
        "pppoe",
        "フィルタ",
        "config",
        "コンフィグ",
    ]
    .iter()
    .any(|kw| goal_lower.contains(kw))
}

pub(super) struct LatencyInvestigationGap {
    pub(super) fallback: PlanDecision,
    pub(super) feedback: String,
}

fn extract_previous_user_utterance(history: &str) -> &str {
    for line in history.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("直前のユーザー発話:") {
            return rest.trim();
        }
    }
    history.trim()
}

/// Identifies missing diagnostic probes or gateway network-path checks when
/// investigating slow internet/network response (`遅い` / `遅延` / `latency`).
pub(super) fn missing_latency_investigation_observation(
    task: &TaskSnapshot,
    history: &str,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
) -> Option<LatencyInvestigationGap> {
    if crate::intent::is_configuration_change_request(&task.task.goal) {
        return None;
    }
    let goal_lower = task.task.goal.to_lowercase();
    if crate::dispatch::is_explanatory_request(&goal_lower)
        || crate::reference_context::is_explicit_manual_request(&task.task.goal)
    {
        return None;
    }
    let latency_keywords = [
        "遅い",
        "遅く",
        "遅延",
        "応答が遅",
        "通信が遅",
        "ネットが遅",
        "回線が遅",
        "重い",
        "latency",
        "slow",
    ];
    let goal_has_latency = latency_keywords.iter().any(|kw| goal_lower.contains(kw));
    let explicit_system_only_goal = !goal_has_latency
        && [
            "cpu",
            "メモリ",
            "uptime",
            "稼働時間",
            "シリアル",
            "機種",
            "バージョン",
        ]
        .iter()
        .any(|kw| goal_lower.contains(kw));
    if explicit_system_only_goal {
        return None;
    }

    let prev_user = extract_previous_user_utterance(history);
    let prev_user_lower = prev_user.to_lowercase();
    let prev_has_latency = latency_keywords
        .iter()
        .any(|kw| prev_user_lower.contains(kw));
    if !goal_has_latency && !prev_has_latency {
        return None;
    }
    if !goal_has_latency {
        let is_investigation_followup = [
            "調査",
            "調べ",
            "確認",
            "診断",
            "切り分け",
            "原因",
            "状況",
            "詳しく",
            "詳細",
            "お願い",
            "investigate",
            "diagnose",
            "troubleshoot",
            "check",
            "continue",
        ]
        .iter()
        .any(|kw| goal_lower.contains(kw))
            || crate::nev::is_elliptical_followup(&task.task.goal);
        if !is_investigation_followup {
            return None;
        }
    }

    let has_tool = |tool_name: &str| planning_tools.iter().any(|t| t == tool_name);
    let has_attempted_probe = task.evidence.iter().any(|item| {
        matches!(
            item.source.tool.as_deref(),
            Some("self_network_ping" | "self_network_traceroute")
        )
    });
    if !has_attempted_probe && has_tool("self_network_ping") {
        let ping_host = crate::nev::extract_host_candidates(&task.task.goal)
            .into_iter()
            .chain(crate::nev::extract_host_candidates(prev_user))
            .find(|candidate| {
                !inventory.iter().any(|d| {
                    d.hostname.eq_ignore_ascii_case(candidate)
                        || d.ip
                            .as_deref()
                            .is_some_and(|ip| ip.eq_ignore_ascii_case(candidate))
                })
            })
            .unwrap_or_else(|| "8.8.8.8".to_string());
        return Some(LatencyInvestigationGap {
            fallback: PlanDecision::Observe {
                tool: "self_network_ping".into(),
                target: None,
                args: serde_json::json!({"host": ping_host}),
            },
            feedback: format!(
                "\nThis task investigates slow network/internet response, which cannot be diagnosed from system info (CPU/memory) alone. Do not finish or ask the user yet. Measure external reachability and RTT/packet loss using tool=\"self_network_ping\", target=null, parameters={{\"host\":\"{ping_host}\"}} (or self_network_traceroute), and inspect the gateway's interfaces and routing."
            ),
        });
    }

    let target_device = {
        let goal_matches = matching_registered_devices(&task.task.goal, inventory);
        if goal_matches.len() == 1 {
            Some(goal_matches[0].hostname.clone())
        } else {
            let hist_matches = matching_registered_devices(prev_user, inventory);
            if hist_matches.len() == 1 {
                Some(hist_matches[0].hostname.clone())
            } else {
                unique_evidence_target(task, inventory, |_| true)
                    .or_else(|| (inventory.len() == 1).then(|| inventory[0].hostname.clone()))
            }
        }
    };
    if let Some(target_device) = target_device {
        let has_gateway_network_check = task.evidence.iter().any(|item| {
            let same_target = evidence_device_target(item, inventory)
                .is_some_and(|t| t.eq_ignore_ascii_case(&target_device));
            if !same_target {
                return false;
            }
            match item.source.tool.as_deref() {
                Some("fetch_routing" | "fetch_config" | "network_show") => true,
                Some("get_state") => item.source.request.as_deref().is_none_or(|raw| {
                    serde_json::from_str::<serde_json::Value>(raw)
                        .ok()
                        .is_some_and(|v| v["resource"].as_str() != Some("system"))
                }),
                _ => false,
            }
        });
        if !has_gateway_network_check {
            if has_tool("get_state") {
                return Some(LatencyInvestigationGap {
                    fallback: PlanDecision::Observe {
                        tool: "get_state".into(),
                        target: Some(target_device.clone()),
                        args: serde_json::json!({
                            "device": target_device,
                            "resource": "interfaces",
                            "refresh": true
                        }),
                    },
                    feedback: format!(
                        "\nYou have not inspected the gateway's interface states or routing yet for slow-response diagnostics. Do not finish or ask the user yet. Call tool=\"get_state\", target=\"{target_device}\", parameters={{\"device\":\"{target_device}\",\"resource\":\"interfaces\",\"refresh\":true}} (or tool=\"fetch_routing\")."
                    ),
                });
            }
            if has_tool("fetch_routing") {
                return Some(LatencyInvestigationGap {
                    fallback: PlanDecision::Observe {
                        tool: "fetch_routing".into(),
                        target: Some(target_device.clone()),
                        args: serde_json::json!({}),
                    },
                    feedback: format!(
                        "\nYou have not inspected the gateway's routing table yet for slow-response diagnostics. Do not finish or ask the user yet. Call tool=\"fetch_routing\", target=\"{target_device}\", parameters={{}}."
                    ),
                });
            }
        }
    }
    None
}

pub(super) fn deterministic_missing_observation_fallback(
    task: &TaskSnapshot,
    history: &str,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
) -> Option<PlanDecision> {
    let not_already_observed = |decision: &PlanDecision| {
        let PlanDecision::Observe { tool, target, args } = decision else {
            return true;
        };
        !observed_request(task, tool, target.as_deref(), args, inventory)
            .is_some_and(observation_succeeded)
    };
    if let Some((target_device, missing_resource)) =
        missing_graph_impact_arp_or_ndp_target(task, inventory, planning_tools)
    {
        let candidate = PlanDecision::Observe {
            tool: "get_state".into(),
            target: Some(target_device.clone()),
            args: serde_json::json!({"device": target_device, "resource": missing_resource}),
        };
        if not_already_observed(&candidate) {
            return Some(candidate);
        }
    }
    if let Some((target_device, missing_resource)) =
        missing_arp_or_ndp_target(task, inventory, planning_tools)
    {
        let candidate = PlanDecision::Observe {
            tool: "get_state".into(),
            target: Some(target_device.clone()),
            args: serde_json::json!({"device": target_device, "resource": missing_resource}),
        };
        if not_already_observed(&candidate) {
            return Some(candidate);
        }
    }
    if let Some(target_device) = missing_ipv6_routing_target(task, inventory, planning_tools) {
        if planning_tools.iter().any(|tool| tool == "network_show") {
            let candidate = PlanDecision::Observe {
                tool: "network_show".into(),
                target: Some(target_device.clone()),
                args: serde_json::json!({"command": "show ipv6 route"}),
            };
            if not_already_observed(&candidate) {
                return Some(candidate);
            }
        }
        if planning_tools.iter().any(|tool| tool == "fetch_config") {
            let candidate = PlanDecision::Observe {
                tool: "fetch_config".into(),
                target: Some(target_device),
                args: serde_json::json!({}),
            };
            if not_already_observed(&candidate) {
                return Some(candidate);
            }
        }
    }
    if let Some(target_device) =
        missing_system_state_after_network_show_error(task, inventory, planning_tools)
    {
        let candidate = PlanDecision::Observe {
            tool: "get_state".into(),
            target: Some(target_device.clone()),
            args: serde_json::json!({"device": target_device, "resource": "system"}),
        };
        if not_already_observed(&candidate) {
            return Some(candidate);
        }
    }
    if let Some(target_device) =
        missing_tunnel_endpoint_config_target(task, inventory, planning_tools)
    {
        let candidate = PlanDecision::Observe {
            tool: "fetch_config".into(),
            target: Some(target_device),
            args: serde_json::json!({}),
        };
        if not_already_observed(&candidate) {
            return Some(candidate);
        }
    }
    if let Some(fallback) = missing_compound_readonly_target(task, inventory, planning_tools) {
        if not_already_observed(&fallback) {
            return Some(fallback);
        }
    }
    if let Some(gap) =
        missing_latency_investigation_observation(task, history, inventory, planning_tools)
    {
        if not_already_observed(&gap.fallback) {
            return Some(gap.fallback);
        }
    }
    None
}

pub(super) fn missing_compound_readonly_target(
    task: &TaskSnapshot,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
) -> Option<PlanDecision> {
    if crate::intent::is_configuration_change_request(&task.task.goal)
        || task
            .evidence
            .iter()
            .any(|item| !observation_succeeded(item))
    {
        return None;
    }
    let goal_lower = task.task.goal.to_lowercase();
    if crate::dispatch::is_explanatory_request(&goal_lower) {
        return None;
    }
    let target_device = {
        let goal_matches = matching_registered_devices(&task.task.goal, inventory);
        if goal_matches.len() == 1 {
            Some(goal_matches[0].hostname.clone())
        } else {
            unique_evidence_target(task, inventory, |_| true)
        }
    }?;

    let has_tool = |tool_name: &str| planning_tools.iter().any(|t| t == tool_name);
    let has_get_state_resource = |resource: &str| {
        task.evidence.iter().any(|item| {
            observation_succeeded(item)
                && evidence_device_target(item, inventory)
                    .is_some_and(|t| t.eq_ignore_ascii_case(&target_device))
                && evidence_matches_resource(item, resource)
        })
    };
    let has_observed_tool = |tool_name: &str| {
        task.evidence.iter().any(|item| {
            observation_succeeded(item)
                && item.source.tool.as_deref() == Some(tool_name)
                && evidence_device_target(item, inventory)
                    .is_some_and(|t| t.eq_ignore_ascii_case(&target_device))
        })
    };

    let asks_system = [
        "システム稼働",
        "稼働状況",
        "稼働時間",
        "uptime",
        "osバージョン",
        "環境情報",
        "シリアル",
        "起動時刻",
        "cpu",
        "メモリ",
        "リソース",
        "機種",
    ]
    .iter()
    .any(|kw| goal_lower.contains(kw));
    if asks_system && has_tool("get_state") && !has_get_state_resource("system") {
        return Some(PlanDecision::Observe {
            tool: "get_state".into(),
            target: Some(target_device.clone()),
            args: serde_json::json!({"device": target_device, "resource": "system"}),
        });
    }

    let asks_error_counters = goal_asks_error_counters(&goal_lower);
    let asks_physical_ports = goal_asks_physical_port_status(&goal_lower);
    let is_yamaha = is_yamaha_target(&target_device, inventory);
    let yamaha_physical_port_only = asks_physical_ports
        && is_yamaha
        && has_tool("network_show")
        && !is_multi_section_compound_goal(&task.task.goal)
        && ![
            "全インターフェース",
            "all interface",
            "ipアドレス",
            "ip address",
        ]
        .iter()
        .any(|kw| goal_lower.contains(kw));

    let asks_interfaces = [
        "インターフェース",
        "リンク状態",
        "リンクアップ",
        "リンクダウン",
        "interface",
        "link state",
    ]
    .iter()
    .any(|kw| goal_lower.contains(kw));
    if asks_interfaces
        && !yamaha_physical_port_only
        && has_tool("get_state")
        && !has_get_state_resource("interfaces")
    {
        return Some(PlanDecision::Observe {
            tool: "get_state".into(),
            target: Some(target_device.clone()),
            args: serde_json::json!({"device": target_device, "resource": "interfaces"}),
        });
    }

    let asks_routing = [
        "ルーティング",
        "デフォルト経路",
        "デフォルトルート",
        "デフォルトゲートウェイ",
        "default gateway",
        "routing",
        "route",
    ]
    .iter()
    .any(|kw| goal_lower.contains(kw));
    if asks_routing
        && has_tool("fetch_routing")
        && !has_observed_tool("fetch_routing")
        && !has_get_state_resource("routes")
    {
        return Some(PlanDecision::Observe {
            tool: "fetch_routing".into(),
            target: Some(target_device),
            args: serde_json::json!({}),
        });
    }

    let asks_mac_entry = [
        "macアドレス",
        "mac アドレス",
        "macテーブル",
        "mac テーブル",
        "mac_entry",
    ]
    .iter()
    .any(|kw| goal_lower.contains(kw));
    if asks_mac_entry && has_tool("get_state") && !has_get_state_resource("mac_entry") {
        return Some(PlanDecision::Observe {
            tool: "get_state".into(),
            target: Some(target_device.clone()),
            args: serde_json::json!({"device": target_device, "resource": "mac_entry"}),
        });
    }

    if (asks_error_counters || asks_physical_ports) && has_tool("network_show") {
        if is_yamaha {
            let mut required_cmds: Vec<String> = ["lan1", "lan2", "lan3", "wan1"]
                .into_iter()
                .filter(|iface| contains_ascii_word(&goal_lower, iface))
                .map(|iface| format!("show status {iface}"))
                .collect();
            if required_cmds.is_empty() {
                required_cmds.push("show status lan1".into());
            }
            for cmd in required_cmds {
                let already_ok = task.evidence.iter().any(|item| {
                    observation_succeeded(item)
                        && !is_cli_error_output(&item.content)
                        && item.source.tool.as_deref() == Some("network_show")
                        && evidence_device_target(item, inventory)
                            .is_some_and(|t| t.eq_ignore_ascii_case(&target_device))
                        && item.source.request.as_deref().is_some_and(|raw| {
                            serde_json::from_str::<serde_json::Value>(raw)
                                .ok()
                                .and_then(|v| {
                                    v["command"]
                                        .as_str()
                                        .map(|s| s.trim().eq_ignore_ascii_case(&cmd))
                                })
                                .unwrap_or(false)
                        })
                });
                if !already_ok {
                    return Some(PlanDecision::Observe {
                        tool: "network_show".into(),
                        target: Some(target_device),
                        args: serde_json::json!({"command": cmd}),
                    });
                }
            }
        } else {
            let has_interface_counter_show = task.evidence.iter().any(|item| {
                observation_succeeded(item)
                    && !is_cli_error_output(&item.content)
                    && item.source.tool.as_deref() == Some("network_show")
                    && evidence_device_target(item, inventory)
                        .is_some_and(|t| t.eq_ignore_ascii_case(&target_device))
                    && item.source.request.as_deref().is_some_and(|raw| {
                        let lower = raw.to_ascii_lowercase();
                        lower.contains("show status lan")
                            || lower.contains("show status wan")
                            || lower.contains("show interface")
                    })
            });
            if has_get_state_resource("interfaces") && !has_interface_counter_show {
                return Some(PlanDecision::Observe {
                    tool: "network_show".into(),
                    target: Some(target_device),
                    args: serde_json::json!({"command": "show interfaces"}),
                });
            }
        }
    }

    if goal_asks_config(&goal_lower)
        && has_tool("fetch_config")
        && !has_observed_tool("fetch_config")
    {
        return Some(PlanDecision::Observe {
            tool: "fetch_config".into(),
            target: Some(target_device),
            args: serde_json::json!({}),
        });
    }

    None
}

/// Identifies a registered device whose `fetch_config` should be inspected when
/// the goal asks for tunnel endpoints (`対向` / `endpoint`) and an existing
/// `get_state(resource="tunnel")` observation lacks `dst` endpoint data.
pub(super) fn missing_tunnel_endpoint_config_target(
    task: &TaskSnapshot,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
) -> Option<String> {
    if !planning_tools.iter().any(|tool| tool == "fetch_config")
        || crate::intent::is_configuration_change_request(&task.task.goal)
        || task.evidence.iter().any(|item| {
            item.source.tool.as_deref() == Some("fetch_config") || !observation_succeeded(item)
        })
    {
        return None;
    }
    let goal_lower = task.task.goal.to_lowercase();
    let asks_tunnel = ["tunnel", "トンネル", "ipip", "gre"]
        .iter()
        .any(|kw| goal_lower.contains(kw));
    let asks_endpoint = ["エンドポイント", "endpoint", "対向", "相手先"]
        .iter()
        .any(|kw| goal_lower.contains(kw));
    if !asks_tunnel || !asks_endpoint {
        return None;
    }
    let target_device = {
        let goal_matches = matching_registered_devices(&task.task.goal, inventory);
        if goal_matches.len() == 1 {
            Some(goal_matches[0].hostname.clone())
        } else {
            unique_evidence_target(task, inventory, |item| {
                item.source.tool.as_deref() == Some("get_state")
            })
        }
    }?;
    let tunnel_obs = task.evidence.iter().find(|item| {
        observation_succeeded(item)
            && evidence_device_target(item, inventory)
                .is_some_and(|t| t.eq_ignore_ascii_case(&target_device))
            && evidence_matches_resource(item, "tunnel")
    })?;
    let has_dst = serde_json::from_str::<serde_json::Value>(&tunnel_obs.content)
        .ok()
        .and_then(|val| val["tunnel"].as_array().cloned())
        .is_some_and(|entries| {
            entries
                .iter()
                .any(|entry| entry["dst"].as_str().is_some_and(|s| !s.trim().is_empty()))
        });
    (!has_dst).then_some(target_device)
}

pub(super) fn evidence_matches_resource(item: &Evidence, resource: &str) -> bool {
    let by_request = item.source.tool.as_deref() == Some("get_state")
        && item.source.request.as_deref().is_some_and(|raw| {
            serde_json::from_str::<serde_json::Value>(raw)
                .ok()
                .is_some_and(|args| args["resource"] == resource)
        });
    if by_request {
        return true;
    }
    if resource == "arp" && item.source.tool.as_deref() == Some("fetch_arp") {
        return true;
    }
    let json_key = match resource {
        "arp" => "arp_table",
        "mac_entry" => "mac_entry",
        other => other,
    };
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&item.content) {
        if val.get(json_key).is_some() {
            return true;
        }
    }
    resource == "mac_entry"
        && item
            .content
            .to_ascii_lowercase()
            .contains("mac address cache")
}

pub(super) fn missing_diagram_mac_or_arp_observation(
    task: &TaskSnapshot,
    matched_devices: &[&RegisteredDevice],
    inventory: &[RegisteredDevice],
) -> Option<(String, &'static str)> {
    let wants_mac = crate::plotter::asks_mac_table(&task.task.goal);
    let wants_ip = crate::plotter::asks_ip_resolution_for_diagram(&task.task.goal);
    if !wants_ip && !wants_mac {
        return None;
    }
    let has_mac_succeeded = task
        .evidence
        .iter()
        .any(|item| observation_succeeded(item) && evidence_matches_resource(item, "mac_entry"));
    let has_mac_attempted = task
        .evidence
        .iter()
        .any(|item| evidence_matches_resource(item, "mac_entry"));
    let has_arp_succeeded = task
        .evidence
        .iter()
        .any(|item| observation_succeeded(item) && evidence_matches_resource(item, "arp"));
    let has_arp_attempted = task
        .evidence
        .iter()
        .any(|item| evidence_matches_resource(item, "arp"));

    let missing_resource = if has_mac_succeeded && wants_ip && !has_arp_attempted {
        "arp"
    } else if has_arp_succeeded && wants_mac && !has_mac_attempted {
        "mac_entry"
    } else {
        return None;
    };

    let target = if matched_devices.len() == 1 {
        Some(matched_devices[0].hostname.clone())
    } else {
        unique_evidence_target(task, inventory, |_| true)
    }?;
    Some((target, missing_resource))
}

pub(super) fn is_yamaha_target(target: &str, inventory: &[RegisteredDevice]) -> bool {
    let resolved = resolve_registered_hostname(target, inventory);
    inventory
        .iter()
        .find(|d| d.hostname.eq_ignore_ascii_case(&resolved))
        .and_then(|d| d.device_type.as_deref())
        .is_some_and(|dt| {
            let lower = dt.to_ascii_lowercase();
            lower.contains("yamaha") || lower.contains("rtx") || lower.contains("nvr")
        })
}

pub(super) fn invalid_yamaha_network_show_reason(
    target: Option<&str>,
    args: &serde_json::Value,
    inventory: &[RegisteredDevice],
) -> Option<&'static str> {
    let target_name = target
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            args.get("device")
                .or_else(|| args.get("target"))
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })?;
    if !is_yamaha_target(target_name, inventory) {
        return None;
    }
    let command = args
        .get("command")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    let lower = command.to_ascii_lowercase();
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    if tokens.len() >= 2 && tokens[0] == "show" && matches!(tokens[1], "interface" | "interfaces") {
        return Some(
            "Yamaha routers do not support `show interfaces`. Use `get_state(resource=\"interfaces\")` or `network_show` with `show status lan1` / `show status lan2`.",
        );
    }
    if tokens.len() >= 2 && tokens[0] == "show" && tokens[1] == "status" {
        if tokens.len() == 2 {
            return Some(
                "Yamaha `show status` requires an interface name such as `show status lan1` or `show status lan2`.",
            );
        }
        if tokens[2..].iter().any(|token| token.contains(',')) {
            return Some(
                "Yamaha `show status` accepts only one interface per command (e.g. `show status lan1`); never use comma-separated interfaces like `lan1,lan2`.",
            );
        }
        if tokens.len() == 3 && matches!(tokens[2], "lan" | "wan") {
            return Some(
                "Specify a concrete Yamaha interface such as `show status lan1` or `show status wan1`, never bare `lan` or `wan`.",
            );
        }
        if tokens.len() > 3
            && (tokens[2].starts_with("lan") || tokens[2].starts_with("wan"))
            && tokens[2]
                .chars()
                .last()
                .is_some_and(|ch| ch.is_ascii_digit())
        {
            return Some(
                "Yamaha `show status lan1` already includes all switch ports (PORT1-PORT4); do not append port ranges like `1-4` or extra interface arguments.",
            );
        }
    }
    None
}

pub(super) fn matching_registered_devices<'a>(
    goal: &str,
    inventory: &'a [RegisteredDevice],
) -> Vec<&'a RegisteredDevice> {
    let goal_lower = goal.to_lowercase();
    inventory
        .iter()
        .filter(|device| {
            (!device.hostname.trim().is_empty()
                && goal_lower.contains(&device.hostname.to_lowercase()))
                || device.ip.as_deref().is_some_and(|ip| {
                    !ip.trim().is_empty() && goal_lower.contains(&ip.to_lowercase())
                })
        })
        .collect()
}

/// Resolves the device target for an observation even if the model omitted
/// top-level `target` and only supplied `parameters.device` (or metadata).
fn evidence_device_target(item: &Evidence, inventory: &[RegisteredDevice]) -> Option<String> {
    let raw = item
        .source
        .target
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            item.source.request.as_deref().and_then(|req| {
                serde_json::from_str::<serde_json::Value>(req)
                    .ok()
                    .and_then(|v| {
                        v.get("device")
                            .or_else(|| v.get("target"))
                            .and_then(serde_json::Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned)
                    })
            })
        })
        .or_else(|| {
            serde_json::from_str::<serde_json::Value>(&item.content)
                .ok()
                .and_then(|v| {
                    v.get("metadata")
                        .and_then(|m| m.get("source_device"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                })
        })?;
    Some(resolve_registered_hostname(&raw, inventory))
}

pub(super) fn unique_evidence_target(
    task: &TaskSnapshot,
    inventory: &[RegisteredDevice],
    predicate: impl Fn(&Evidence) -> bool,
) -> Option<String> {
    let evidence_targets: Vec<String> = task
        .evidence
        .iter()
        .filter(|item| observation_succeeded(item) && predicate(item))
        .filter_map(|item| evidence_device_target(item, inventory))
        .filter(|resolved| inventory.iter().any(|d| d.hostname == *resolved))
        .collect();
    let unique: std::collections::HashSet<&str> =
        evidence_targets.iter().map(String::as_str).collect();
    (unique.len() == 1)
        .then(|| unique.into_iter().next().map(str::to_owned))
        .flatten()
}

// ---------------------------------------------------------------------------
// Deterministic guards for DB-driven `PlannerAction`
// ---------------------------------------------------------------------------

/// Validates a `PlannerAction` against live index cards and `canonical_snapshots`
/// observation coverage (`observed_empty` vs `unobserved`).
pub fn guard_planner_action(
    action: &crate::domain::planner_action::PlannerAction,
    available_cards: &[crate::domain::index_card::IndexCard],
    coverage: &[(String, String, crate::domain::fact_intent::ObservationState)],
    require_evidence: bool,
    goal: &str,
) -> crate::error::CoreResult<()> {
    guard_planner_action_with_history(action, available_cards, coverage, &[], require_evidence, goal)
}

/// Validates a `PlannerAction` against live index cards, observation coverage,
/// and the current run's executed/failed intent history to prevent duplicate loops.
pub fn guard_planner_action_with_history(
    action: &crate::domain::planner_action::PlannerAction,
    available_cards: &[crate::domain::index_card::IndexCard],
    coverage: &[(String, String, crate::domain::fact_intent::ObservationState)],
    intent_summaries: &[super::prompt::IntentExecutionSummary],
    require_evidence: bool,
    goal: &str,
) -> crate::error::CoreResult<()> {
    use crate::domain::fact_intent::ObservationState;
    use crate::domain::planner_action::{validate_supporting_facts, PlannerAction};
    use crate::error::CoreError;

    action.validate()?;

    match action {
        PlannerAction::FinalAnswer {
            supporting_fact_ids,
            ..
        } => {
            validate_supporting_facts(supporting_fact_ids, available_cards, require_evidence)?;

            // Enforce observe-omission rejection when evidence is required.
            if require_evidence
                && !coverage.is_empty()
                && !coverage.iter().any(|(_, _, state)| state.is_observed())
            {
                return Err(CoreError::validation(
                    "FinalAnswer rejected: no observed canonical snapshot (all unobserved)",
                ));
            }

            // IPv4/IPv6 dual-check based on ObservationState: ObservedEmpty satisfies
            // coverage, whereas Unobserved blocks FinalAnswer when IPv6 routing is requested.
            let goal_lower = goal.to_lowercase();
            let wants_ipv6_route = (goal_lower.contains("ipv6")
                || goal_lower.contains("v6")
                || goal_lower.contains("デュアルスタック"))
                && (goal_lower.contains("route")
                    || goal_lower.contains("routing")
                    || goal_lower.contains("経路")
                    || goal_lower.contains("ルート"));
            if wants_ipv6_route {
                let has_unobserved_v6 = coverage.iter().any(|(_, source_kind, state)| {
                    source_kind == "routing_v6" && matches!(state, ObservationState::Unobserved)
                });
                let has_observed_v6 = coverage.iter().any(|(_, source_kind, state)| {
                    source_kind == "routing_v6" && state.is_observed()
                });
                if has_unobserved_v6 && !has_observed_v6 {
                    return Err(CoreError::validation(
                        "FinalAnswer rejected: routing_v6 is unobserved (observe IPv6 routing first)",
                    ));
                }
            }
            Ok(())
        }
        PlannerAction::DispatchIntents { intents } => {
            for intent in intents {
                let asks_refresh = intent.params_json.contains("\"refresh\":true")
                    || intent.params_json.contains("\"refresh\": true");

                // Validate supported `get_state` resources upfront so the planner
                // immediately switches to the right dedicated tool.
                if intent.tool_kind == "get_state" {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(&intent.params_json) {
                        if let Some(res) = val.get("resource").and_then(serde_json::Value::as_str) {
                            let res_lower = res.trim().to_ascii_lowercase();
                            match res_lower.as_str() {
                                "interfaces" | "mac_entry" | "arp" | "ndp" | "system" | "tunnel" => {}
                                "routing" | "route" | "routes" => {
                                    return Err(CoreError::validation(
                                        "unsupported get_state resource 'routing': use tool_kind=\"fetch_routing\" with params_json={\"device\":\"...\",\"family\":\"both\"} instead",
                                    ));
                                }
                                "config" | "configuration" | "running_config" => {
                                    return Err(CoreError::validation(
                                        "unsupported get_state resource 'config': use tool_kind=\"fetch_config\" with params_json={\"device\":\"...\"} instead",
                                    ));
                                }
                                other => {
                                    return Err(CoreError::validation(format!(
                                        "unsupported get_state resource '{other}': supported resources are interfaces, mac_entry, arp, ndp, system, tunnel"
                                    )));
                                }
                            }
                        }
                    }
                }

                // Prevent repeating an identical intent that already succeeded or failed
                // in the current run.
                let candidate_params = super::prompt::summarize_intent_params(&intent.params_json);
                let candidate_dev = intent
                    .device_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if !asks_refresh {
                    if let Some(prev) = intent_summaries.iter().find(|s| {
                        s.tool_kind.eq_ignore_ascii_case(&intent.tool_kind)
                            && s.device_id
                                .as_deref()
                                .map(str::trim)
                                .filter(|d| !d.is_empty())
                                .map(str::to_ascii_lowercase)
                                == candidate_dev.map(str::to_ascii_lowercase)
                            && s.params_summary == candidate_params
                    }) {
                        let label = match &candidate_params {
                            Some(p) => format!(
                                "{}({}, {})",
                                intent.tool_kind,
                                candidate_dev.unwrap_or("local"),
                                p
                            ),
                            None => format!(
                                "{}({})",
                                intent.tool_kind,
                                candidate_dev.unwrap_or("local")
                            ),
                        };
                        if prev.status == "succeeded" {
                            return Err(CoreError::validation(format!(
                                "duplicate intent rejected: {label} already succeeded in this run. Use a different tool (e.g. fetch_config, self_network_ping, fetch_routing) or return final_answer."
                            )));
                        }
                        if prev.status == "failed" {
                            let reason = prev.error_summary.as_deref().unwrap_or("previous failure");
                            return Err(CoreError::validation(format!(
                                "repeated failed intent rejected: {label} already failed ({reason}). Choose a different tool or strategy."
                            )));
                        }
                    }
                }

                if asks_refresh {
                    continue;
                }
                let expected_source = match intent.tool_kind.as_str() {
                    "fetch_routing" => {
                        if intent.params_json.contains("ipv6") {
                            Some("routing_v6")
                        } else if intent.params_json.contains("ipv4") {
                            Some("routing_v4")
                        } else {
                            None
                        }
                    }
                    "mac_table" | "mac_entry" => Some("mac_table"),
                    "graph_neighbors" => Some("graph_neighbors"),
                    "locate_endpoint" => Some("locate_endpoint"),
                    "graph_path" => Some("graph_path"),
                    "graph_impact" => Some("graph_impact"),
                    "graph_route_impact" => Some("graph_route_impact"),
                    "graph_common_transit" => Some("graph_common_transit"),
                    "graph_vlan_continuity" => Some("graph_vlan_continuity"),
                    _ => None,
                };
                if let Some(src) = expected_source {
                    let already_observed = coverage.iter().any(|(dev, kind, state)| {
                        kind == src
                            && state.is_observed()
                            && intent
                                .device_id
                                .as_deref()
                                .is_none_or(|d| d.eq_ignore_ascii_case(dev))
                    });
                    if already_observed {
                        return Err(CoreError::validation(format!(
                            "duplicate read-only intent rejected: {src} is already observed"
                        )));
                    }
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
