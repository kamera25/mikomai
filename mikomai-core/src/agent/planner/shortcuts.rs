//! Deterministic pre-planning shortcuts and special evidence handlers run
//! before invoking the LLM planner.
use super::super::inventory::{
    observation_succeeded, observed_request, ping_statistics_answer, ping_statistics_target,
    registered_arp_decision, registered_manual_query, resolve_registered_hostname,
    single_ping_request,
};
use super::guards::{
    contains_ascii_word, matching_registered_devices, missing_diagram_mac_or_arp_observation,
};
use super::AgentPlanner;
use crate::error::CoreError;
use crate::port::PlanDecision;
use crate::TaskSnapshot;

pub(super) fn try_handle_last_evidence(task: &TaskSnapshot) -> Option<PlanDecision> {
    let last = task.evidence.last()?;
    if let Some(question) = last.content.strip_prefix("__ASK_HUMAN__") {
        if let Ok(choice) = serde_json::from_str::<serde_json::Value>(question) {
            let title = choice
                .get("title")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("選択");
            let prompt = choice
                .get("question")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("選択内容を指定してください。");
            let options = choice
                .get("options")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_str)
                .collect::<Vec<_>>();
            let options = if options.is_empty() {
                String::new()
            } else {
                format!(
                    "\n候補:\n{}",
                    options
                        .iter()
                        .enumerate()
                        .map(|(index, value)| format!("{}. {}", index + 1, value))
                        .collect::<Vec<_>>()
                        .join("\n")
                )
            };
            return Some(PlanDecision::AskUser {
                message: format!(
                    "{title}\n{prompt}{options}\n番号または値を返信すると、この操作を続けます。"
                ),
            });
        }
        return Some(PlanDecision::AskUser {
            message: question.to_string(),
        });
    }
    if let Some(artifact) = last
        .content
        .strip_prefix("__PORTABLE_ARTIFACT__")
        .filter(|_| observation_succeeded(last))
    {
        return Some(PlanDecision::Complete {
            brief: artifact.to_string(),
        });
    }
    if let Ok(worker) = serde_json::from_str::<serde_json::Value>(&last.content) {
        match worker.get("status").and_then(serde_json::Value::as_str) {
            Some("awaiting_user_input") | Some("awaiting_approval") => {
                if let Some(message) = worker.get("message").and_then(serde_json::Value::as_str) {
                    return Some(PlanDecision::AskUser {
                        message: message.to_string(),
                    });
                }
            }
            _ => {}
        }
    }
    None
}

fn has_known_model_in_evidence(task: &TaskSnapshot) -> bool {
    task.evidence.iter().any(|item| {
        let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&item.content) else {
            return false;
        };
        parsed
            .get("system")
            .and_then(|sys| {
                sys.get("model").or_else(|| {
                    sys.as_array()
                        .and_then(|arr| arr.first())
                        .and_then(|first| first.get("model"))
                })
            })
            .and_then(serde_json::Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
    })
}

fn has_attempted_get_state_resource(
    task: &TaskSnapshot,
    target: &str,
    resource: &str,
    inventory: &[super::super::inventory::RegisteredDevice],
) -> bool {
    task.evidence.iter().any(|item| {
        item.source.tool.as_deref() == Some("get_state")
            && item.source.target.as_deref().is_some_and(|t| {
                resolve_registered_hostname(t, inventory).eq_ignore_ascii_case(target)
            })
            && item.source.request.as_deref().is_some_and(|raw| {
                serde_json::from_str::<serde_json::Value>(raw)
                    .ok()
                    .is_some_and(|args| args["resource"] == resource)
            })
    })
}

fn asks_yamaha_physical_port_details(goal: &str) -> bool {
    let lower = goal.to_lowercase();
    if [
        "物理リンク",
        "物理ポート",
        "リンク速度",
        "速度",
        "デュプレックス",
        "duplex",
        "speed",
        "スイッチポート",
        "未使用ポート",
        "空きポート",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
    {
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
    .any(|kw| lower.contains(kw))
}

fn missing_yamaha_port_diagram_show_command(
    task: &TaskSnapshot,
    target: &str,
    inventory: &[super::super::inventory::RegisteredDevice],
) -> Option<String> {
    let goal_lower = task.task.goal.to_lowercase();
    if !asks_yamaha_physical_port_details(&goal_lower) {
        return None;
    }
    let mut required_cmds: Vec<String> = ["lan1", "lan2", "lan3", "wan1"]
        .into_iter()
        .filter(|iface| contains_ascii_word(&goal_lower, iface))
        .map(|iface| format!("show status {iface}"))
        .collect();
    if required_cmds.is_empty() {
        required_cmds.push("show status lan1".into());
    }
    required_cmds.into_iter().find(|cmd| {
        !task.evidence.iter().any(|item| {
            item.source.tool.as_deref() == Some("network_show")
                && item.source.target.as_deref().is_some_and(|t| {
                    resolve_registered_hostname(t, inventory).eq_ignore_ascii_case(target)
                })
                && item.source.request.as_deref().is_some_and(|raw| {
                    serde_json::from_str::<serde_json::Value>(raw)
                        .ok()
                        .and_then(|v| {
                            v["command"]
                                .as_str()
                                .map(|s| s.trim().eq_ignore_ascii_case(cmd))
                        })
                        .unwrap_or(false)
                })
        })
    })
}

pub(super) async fn try_handle_diagram_request(
    planner: &AgentPlanner<'_>,
    task: &TaskSnapshot,
) -> Result<Option<PlanDecision>, CoreError> {
    if !crate::plotter::is_diagram_request(&task.task.goal) {
        return Ok(None);
    }
    let required_tool = if crate::plotter::is_port_diagram_request(&task.task.goal) {
        "self_network_port_diagram"
    } else {
        "self_network_nwdiag"
    };
    if !planner.tools.iter().any(|tool| tool == required_tool) {
        return Err(CoreError::unsupported(format!(
            "図生成ツール ({required_tool}) が利用できません。"
        )));
    }
    let matched_devices = matching_registered_devices(&task.task.goal, planner.inventory);
    let needs_observation = crate::plotter::requires_live_observation(&task.task.goal)
        || (required_tool == "self_network_port_diagram"
            && matched_devices.len() == 1
            && planner.attachments.trim().is_empty()
            && planner.tools.iter().any(|tool| tool == "get_state"));
    let has_observation = task.evidence.iter().any(|item| {
        observation_succeeded(item)
            && !matches!(
                item.source.tool.as_deref(),
                Some("self_network_nwdiag")
                    | Some("self_network_port_diagram")
                    | Some("graph_system_info")
                    | Some("user_choice")
                    | None
            )
            && !(!matched_devices.is_empty()
                && matches!(
                    item.source.tool.as_deref(),
                    Some("network_get_ip_info" | "self_network_route" | "self_network_ndp")
                ))
    });
    if !needs_observation || has_observation {
        if required_tool == "self_network_nwdiag"
            && needs_observation
            && planner.tools.iter().any(|tool| tool == "get_state")
        {
            if let Some((target, resource)) =
                missing_diagram_mac_or_arp_observation(task, &matched_devices, planner.inventory)
            {
                return Ok(Some(PlanDecision::Observe {
                    tool: "get_state".into(),
                    target: Some(target.clone()),
                    args: serde_json::json!({
                        "device": target,
                        "resource": resource,
                    }),
                }));
            }
        }
        if required_tool == "self_network_port_diagram"
            && matched_devices.len() == 1
            && planner.attachments.trim().is_empty()
        {
            let target = &matched_devices[0].hostname;
            if planner.tools.iter().any(|tool| tool == "get_state")
                && !has_known_model_in_evidence(task)
                && !has_attempted_get_state_resource(task, target, "system", planner.inventory)
            {
                return Ok(Some(PlanDecision::Observe {
                    tool: "get_state".into(),
                    target: Some(target.clone()),
                    args: serde_json::json!({
                        "device": target,
                        "resource": "system",
                    }),
                }));
            }
            if matched_devices[0]
                .device_type
                .as_deref()
                .is_some_and(|dt| dt.to_ascii_lowercase().contains("yamaha"))
                && planner.tools.iter().any(|tool| tool == "network_show")
            {
                if let Some(cmd) =
                    missing_yamaha_port_diagram_show_command(task, target, planner.inventory)
                {
                    return Ok(Some(PlanDecision::Observe {
                        tool: "network_show".into(),
                        target: Some(target.clone()),
                        args: serde_json::json!({
                            "command": cmd,
                        }),
                    }));
                }
            }
        }
        return crate::plotter::plan(
            task,
            planner.history,
            planner.attachments,
            planner.inference,
        )
        .await
        .map(Some);
    }
    if required_tool == "self_network_port_diagram"
        && matched_devices.len() == 1
        && planner.tools.iter().any(|tool| tool == "get_state")
    {
        let target = &matched_devices[0].hostname;
        let attempted = task.evidence.iter().rev().find(|item| {
            item.source.tool.as_deref() == Some("get_state")
                && item.source.target.as_deref().is_some_and(|t| {
                    resolve_registered_hostname(t, planner.inventory).eq_ignore_ascii_case(target)
                })
                && item.source.request.as_deref().is_some_and(|raw| {
                    serde_json::from_str::<serde_json::Value>(raw)
                        .ok()
                        .is_some_and(|args| args["resource"] == "interfaces")
                })
        });
        if let Some(failed) = attempted {
            if !observation_succeeded(failed) {
                return Ok(Some(PlanDecision::AskUser {
                    message: format!(
                        "{target} のインターフェース状態を取得できなかったため、ポート収容図を生成できませんでした。\n{}",
                        failed.content
                    ),
                }));
            }
        } else {
            return Ok(Some(PlanDecision::Observe {
                tool: "get_state".into(),
                target: Some(target.clone()),
                args: serde_json::json!({
                    "device": target,
                    "resource": "interfaces",
                    "refresh": true,
                }),
            }));
        }
    }
    Ok(None)
}

pub(super) async fn try_handle_deterministic_routes(
    planner: &AgentPlanner<'_>,
    task: &TaskSnapshot,
) -> Result<Option<PlanDecision>, CoreError> {
    if planner.attachments.is_empty() && crate::network::ndp::is_local_request(&task.task.goal) {
        let args = serde_json::json!({"device":"localhost","resource":"ndp"});
        if let Some(observation) = observed_request(
            task,
            "get_state",
            Some("localhost"),
            &args,
            planner.inventory,
        ) {
            if !observation_succeeded(observation) {
                return Err(CoreError::internal(format!(
                    "自機のNDP取得に失敗しました: {}",
                    observation.content
                )));
            }
            return Ok(Some(PlanDecision::Complete {
                brief: crate::network::ndp::local_answer(&observation.content)?,
            }));
        }
        return Ok(Some(PlanDecision::Observe {
            tool: "get_state".into(),
            target: Some("localhost".into()),
            args,
        }));
    }
    if let Some(route) = crate::dispatch::local_next_hop_shortcut(&task.task.goal) {
        if let Some(observation) = task.evidence.iter().rev().find(|item| {
            item.source.tool.as_deref() == Some("self_network_route")
                && item.source.target.as_deref() == Some("localhost")
                && item.source.request.as_deref() == Some(route.args.to_string().as_str())
        }) {
            return Ok(Some(PlanDecision::Complete {
                brief: crate::network::route::local_route_answer(
                    route.args["destination"].as_str().unwrap_or("default"),
                    &observation.content,
                ),
            }));
        }
        let tool = route
            .tool
            .ok_or_else(|| CoreError::invalid_input("local route shortcut missing tool"))?;
        return Ok(Some(PlanDecision::Observe {
            tool,
            target: route.target,
            args: route.args,
        }));
    }
    if planner.attachments.is_empty() {
        if let Some(shortcut) = single_ping_request(&task.task.goal) {
            if let Some(observation) = observed_request(
                task,
                "self_network_ping",
                None,
                &shortcut.args,
                planner.inventory,
            )
            .filter(|item| item.source.success == Some(true) && observation_succeeded(item))
            {
                return Ok(Some(PlanDecision::Complete {
                    brief: format!(
                        "{} へのPing実行結果です。\n\n```text\n{}\n```",
                        shortcut.args["host"].as_str().unwrap_or("対象"),
                        observation.content
                    ),
                }));
            }
        }
        if let Some(shortcut) = crate::dispatch::fast_route(&task.task.goal) {
            if let Some(observation) = shortcut
                .tool
                .as_deref()
                .and_then(|tool| {
                    observed_request(
                        task,
                        tool,
                        shortcut.target.as_deref(),
                        &shortcut.args,
                        planner.inventory,
                    )
                })
                .filter(|item| observation_succeeded(item))
            {
                let brief = if shortcut.tool.as_deref() == Some("self_network_route") {
                    crate::network::route::local_route_answer(
                        shortcut.args["scope"].as_str().unwrap_or("default"),
                        &observation.content,
                    )
                } else {
                    observation.content.clone()
                };
                return Ok(Some(PlanDecision::Complete { brief }));
            }
        }
    }
    // The same measured completion applies after either deterministic
    // routing or a natural-language planner observation.
    if let Some(host) = ping_statistics_target(&task.task.goal) {
        if let Some(answer) = task
            .evidence
            .iter()
            .rev()
            .find(|item| {
                item.source.tool.as_deref() == Some("self_network_ping")
                    && observation_succeeded(item)
                    && item
                        .source
                        .request
                        .as_deref()
                        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
                        .is_some_and(|args| {
                            args["host"]
                                .as_str()
                                .is_some_and(|executed| executed.eq_ignore_ascii_case(&host))
                        })
            })
            .and_then(|item| ping_statistics_answer(&task.task.goal, &item.content))
        {
            return Ok(Some(PlanDecision::Complete { brief: answer }));
        }
    }
    if let Some(shortcut) = crate::dispatch::legacy_shortcut(&task.task.goal) {
        if let Some(reply) = shortcut.reply {
            if planner.attachments.is_empty() && task.evidence.is_empty() {
                return Ok(Some(PlanDecision::Complete { brief: reply }));
            }
        }
        if let Some(tool) = shortcut.tool {
            let already_observed = observed_request(
                task,
                &tool,
                shortcut.target.as_deref(),
                &shortcut.args,
                planner.inventory,
            )
            .is_some()
                || task.evidence.iter().any(|evidence| {
                    // Older snapshots may lack recorded arguments.
                    evidence.source.request.is_none()
                        && evidence.source.tool.as_deref() == Some(tool.as_str())
                });
            if !already_observed {
                return Ok(Some(PlanDecision::Observe {
                    tool,
                    target: shortcut.target,
                    args: shortcut.args,
                }));
            }
        }
    }
    if let Some(mac) = crate::dispatch::arp_mac_target(&task.task.goal) {
        let local = crate::dispatch::local_arp_mac_target(&task.task.goal).is_some();
        let target = if local {
            Some("localhost".to_string())
        } else {
            let matching = matching_registered_devices(&task.task.goal, planner.inventory);
            if matching.len() > 1 {
                return Ok(Some(PlanDecision::AskUser {
                    message: "ARP照会対象が複数あります。機器名を1台指定してください。".into(),
                }));
            }
            matching.first().map(|device| device.hostname.clone())
        };
        if let Some(observation) = task.evidence.iter().rev().find(|evidence| {
            evidence.source.tool.as_deref() == Some("get_state")
                && evidence.source.target.as_deref() == target.as_deref()
        }) {
            let brief = crate::network::arp::mac_lookup_answer(
                target.as_deref().unwrap_or("対象端末"),
                &mac,
                &observation.content,
            );
            return Ok(Some(PlanDecision::Complete { brief }));
        }
        let Some(target) = target else {
            return Ok(Some(PlanDecision::AskUser {
                message: format!(
                    "MAC {mac} のARP照会対象となる登録機器がありません。対象機器を登録してください。"
                ),
            }));
        };
        return Ok(Some(PlanDecision::Observe {
            tool: "get_state".into(),
            target: Some(target.clone()),
            args: serde_json::json!({"device":target,"resource":"arp","mac":mac}),
        }));
    }
    if let Some(decision) = crate::network::interface_check::decision(task, planner.inventory) {
        return Ok(Some(decision));
    }
    if let Some(decision) =
        crate::network::interface_check::observed_completion(task, planner.inventory)
    {
        return Ok(Some(decision));
    }
    if let Some(decision) = registered_arp_decision(task, planner.inventory) {
        return Ok(Some(decision));
    }
    if let Some((target, args)) = registered_manual_query(&task.task.goal, planner.inventory) {
        if planner.tools.iter().any(|tool| tool == "query_rag") {
            if let Some(observation) =
                observed_request(task, "query_rag", Some(&target), &args, planner.inventory)
            {
                if !observation_succeeded(observation) {
                    return Ok(Some(PlanDecision::AskUser {
                        message: format!(
                            "{} の資料を検索しましたが、回答の根拠を取得できませんでした。検索結果: {}",
                            target, observation.content
                        ),
                    }));
                }
                let context = crate::response::ResponseContext {
                    question: &task.task.goal,
                    history: planner.history,
                    references: &observation.content,
                    attachments: planner.attachments,
                };
                return Ok(Some(PlanDecision::Complete {
                    brief: context.answer(planner.inference).await?,
                }));
            }
            return Ok(Some(PlanDecision::Observe {
                tool: "query_rag".into(),
                target: Some(target),
                args,
            }));
        }
    }
    Ok(None)
}

/// Returns a deterministic operator clarification prompt for ARP lookups when
/// no matching registered device exists or multiple candidates are ambiguous,
/// so `RunCoordinator` can respond without calling the LLM.
pub fn try_build_shortcut_choice(
    goal: &str,
    inventory: &[super::super::inventory::RegisteredDevice],
) -> Option<crate::domain::planner_action::ChoiceSpec> {
    use crate::domain::planner_action::ChoiceSpec;
    if let Some(mac) = crate::dispatch::arp_mac_target(goal) {
        if crate::dispatch::local_arp_mac_target(goal).is_none() {
            let matching = matching_registered_devices(goal, inventory);
            if matching.len() > 1 {
                return Some(ChoiceSpec {
                    prompt: "ARP照会対象が複数あります。機器名を1台指定してください。".into(),
                    options: matching.iter().map(|d| d.hostname.clone()).collect(),
                    reason: Some("ambiguous_arp_target".into()),
                });
            }
            if matching.is_empty() {
                return Some(ChoiceSpec {
                    prompt: format!(
                        "MAC {mac} のARP照会対象となる登録機器がありません。対象機器を登録してください。"
                    ),
                    options: Vec::new(),
                    reason: Some("missing_arp_target".into()),
                });
            }
        }
    }
    None
}

/// Bypasses the LLM planner for deterministic read-only queries by directly
/// building a batch of `IntentSpec` records to enqueue and run on the 3-lane worker.
pub fn try_build_shortcut_intents(
    goal: &str,
    inventory: &[super::super::inventory::RegisteredDevice],
) -> Option<Vec<crate::domain::planner_action::IntentSpec>> {
    use crate::domain::planner_action::{IntentLaneSpec, IntentSpec};

    if crate::intent::is_configuration_change_request(goal) {
        return None;
    }
    let lower = goal.to_lowercase();
    let matched = matching_registered_devices(goal, inventory);
    let device = (matched.len() == 1).then(|| matched[0].hostname.clone());

    if let Some(host) = ping_statistics_target(goal) {
        return Some(vec![IntentSpec {
            lane: IntentLaneSpec::StatelessIo,
            tool_kind: "self_network_ping".into(),
            device_id: Some(host.clone()),
            params_json: format!(r#"{{"host":"{host}"}}"#),
        }]);
    }

    let asks_route = lower.contains("ルーティング")
        || lower.contains("経路")
        || lower.contains("routing")
        || lower.contains("default route");
    let asks_mac = lower.contains("mac") && (lower.contains("テーブル") || lower.contains("table"));
    let asks_neighbors =
        lower.contains("隣接") || lower.contains("neighbor") || lower.contains("lldp");

    let mut intents = Vec::new();
    if asks_route {
        if let Some(ref dev) = device {
            intents.push(IntentSpec {
                lane: IntentLaneSpec::SessionIo,
                tool_kind: "fetch_routing".into(),
                device_id: Some(dev.clone()),
                params_json: r#"{"family":"both"}"#.into(),
            });
        }
    }
    if asks_mac {
        if let Some(ref dev) = device {
            intents.push(IntentSpec {
                lane: IntentLaneSpec::SessionIo,
                tool_kind: "get_state".into(),
                device_id: Some(dev.clone()),
                params_json: serde_json::json!({
                    "device": dev,
                    "resource": "mac_entry",
                })
                .to_string(),
            });
        }
    }
    if asks_neighbors {
        if let Some(ref dev) = device {
            intents.push(IntentSpec {
                lane: IntentLaneSpec::LocalDb,
                tool_kind: "graph_neighbors".into(),
                device_id: Some(dev.clone()),
                params_json: format!(r#"{{"device":"{dev}","include_stale":true}}"#),
            });
        }
    }
    if intents.is_empty() {
        None
    } else {
        intents.truncate(crate::domain::planner_action::MAX_DISPATCH_INTENTS);
        Some(intents)
    }
}
