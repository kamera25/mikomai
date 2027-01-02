//! Multi-step agent planner orchestrating `InferencePort` and `OperationProposalPort`.
//! Parsed single-step decision DTOs live in `crate::planner::PlannerDecision`.
mod guards;
mod prompt;
mod shortcuts;

use super::inventory::{
    observation_succeeded, observed_request, ping_statistics_target, resolve_registered_hostname,
    RegisteredDevice,
};
use crate::domain::observation_analytics::ObservationAnalyticsPort;
use crate::error::CoreError;
use crate::planner::PlannerDecision;
use crate::port::{InferencePort, OperationProposalPort, PlanDecision, PortFuture};
use crate::TaskSnapshot;

use guards::{
    contains_ascii_word, deterministic_missing_observation_fallback,
    goal_asks_physical_port_status, invalid_yamaha_network_show_reason, is_cli_error_output,
    is_multi_section_compound_goal, matching_registered_devices, missing_arp_or_ndp_target,
    missing_compound_readonly_target, missing_config_target_before_ask_human,
    missing_graph_impact_arp_or_ndp_target, missing_ipv6_routing_target,
    missing_latency_investigation_observation, missing_system_state_after_network_show_error,
    missing_tunnel_endpoint_config_target, unique_evidence_target,
};
#[cfg(test)]
pub(super) use prompt::compact_observation_for_planner;
use prompt::{build_planner_prompt, compact_reference_for_planner, format_evidence_for_planner};
use shortcuts::{
    try_handle_deterministic_routes, try_handle_diagram_request, try_handle_last_evidence,
};

pub struct AgentPlanner<'a> {
    pub inventory: &'a [RegisteredDevice],
    pub devices: &'a [String],
    pub tools: &'a [String],
    pub fact_cards: &'a str,
    pub history: &'a str,
    pub attachments: &'a str,
    pub reference_material: &'a str,
    pub inference: &'a dyn InferencePort,
    pub worker: &'a dyn InferencePort,
    pub approval: &'a dyn OperationProposalPort,
}

impl AgentPlanner<'_> {
    pub fn plan_with_cancellation<'a>(
        &'a self,
        task: &'a TaskSnapshot,
        cancelled: bool,
    ) -> PortFuture<'a, PlanDecision> {
        self.plan_with_cancellation_and_analytics(task, cancelled, None)
    }

    pub fn plan_with_cancellation_and_analytics<'a>(
        &'a self,
        task: &'a TaskSnapshot,
        cancelled: bool,
        analytics: Option<&'a dyn ObservationAnalyticsPort>,
    ) -> PortFuture<'a, PlanDecision> {
        self.plan_with_cancellation_and_analytics_streaming(task, cancelled, analytics, None)
    }

    pub fn plan_with_cancellation_and_analytics_streaming<'a>(
        &'a self,
        task: &'a TaskSnapshot,
        cancelled: bool,
        analytics: Option<&'a dyn ObservationAnalyticsPort>,
        answer_streaming: Option<crate::response::StreamingAnswerSink<'a>>,
    ) -> PortFuture<'a, PlanDecision> {
        Box::pin(async move {
            if cancelled {
                return Ok(PlanDecision::Complete {
                    brief: "生成を停止しました。".into(),
                });
            }
            if let Some(decision) = try_handle_last_evidence(task) {
                return Ok(decision);
            }
            if let Some(decision) = try_handle_diagram_request(self, task).await? {
                return Ok(decision);
            }
            if let Some(decision) = try_handle_deterministic_routes(self, task).await? {
                return Ok(decision);
            }

            let evidence = format_evidence_for_planner(task);
            let statistics_host = ping_statistics_target(&task.task.goal);
            let planning_tools = if statistics_host.is_some() {
                self.tools
                    .iter()
                    .filter(|tool| tool.as_str() == "self_network_ping")
                    .cloned()
                    .collect::<Vec<_>>()
            } else {
                self.tools.to_vec()
            };
            let schema = crate::planner::build_goal_decision_schema(
                self.devices,
                &planning_tools,
                &task.task.goal,
            );
            let compact_reference = compact_reference_for_planner(self.reference_material);
            let mut prompt = build_planner_prompt(
                &task.task.goal,
                self.fact_cards,
                self.history,
                &evidence,
                &compact_reference,
                self.attachments,
                &planning_tools,
                self.devices,
                &schema,
                statistics_host.as_deref(),
            );

            let decision = self
                .decide_with_replanning(
                    task,
                    &mut prompt,
                    &compact_reference,
                    &evidence,
                    &planning_tools,
                    &schema,
                    statistics_host.as_deref(),
                )
                .await?;
            match decision {
                ReplanOutcome::EarlyReturn(plan_decision) => Ok(plan_decision),
                ReplanOutcome::Decision(decision) => {
                    self.finalize_decision(
                        task,
                        decision,
                        analytics,
                        &planning_tools,
                        statistics_host.is_some(),
                        answer_streaming,
                    )
                    .await
                }
            }
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn decide_with_replanning(
        &self,
        task: &TaskSnapshot,
        prompt: &mut String,
        compact_reference: &str,
        evidence: &str,
        planning_tools: &[String],
        schema: &str,
        statistics_host: Option<&str>,
    ) -> Result<ReplanOutcome, CoreError> {
        let mut decision = None;
        for attempt in 0..2 {
            let raw = self.inference.complete(prompt).await?;
            let mut proposed = match PlannerDecision::parse(&raw).and_then(|decision| {
                decision.validate(planning_tools)?;
                if statistics_host.is_some() && decision.action == crate::ActionType::Finish {
                    // Valid measured statistics would already have completed above.
                    return Err(CoreError::validation(
                        "Ping statistics require a measured Ping observation before FINISH",
                    ));
                }
                Ok(decision)
            }) {
                Ok(decision) => decision,
                Err(error)
                    if attempt == 0
                        && is_retryable_planner_error(
                            &error.message,
                            statistics_host.is_some(),
                        ) =>
                {
                    // A malformed follow-up must not discard an executed probe's answer.
                    // Replan with the existing evidence; never treat final_answer alone
                    // as proof that the entire goal was completed.
                    if (error.message == "planner did not return a JSON decision"
                        || error.message.starts_with("invalid planner JSON:"))
                        && !compact_reference.is_empty()
                    {
                        *prompt = build_planner_prompt(
                            &task.task.goal,
                            self.fact_cards,
                            self.history,
                            evidence,
                            "(omitted on retry to preserve planner context)",
                            self.attachments,
                            planning_tools,
                            self.devices,
                            schema,
                            statistics_host,
                        );
                    }
                    if error
                        .message
                        .starts_with("network_get_ip_info only inspects localhost")
                    {
                        let fact_hint = if !self.fact_cards.trim().is_empty()
                            && planning_tools.iter().any(|t| t == "read_fact")
                        {
                            " First call tool=\"read_fact\" with parameters={\"fact_id\":\"F-...\"} from Known Fact index cards."
                        } else {
                            ""
                        };
                        prompt.push_str(&format!(
                            "\nInvalid decision: {error}. Never use network_get_ip_info for remote devices.{fact_hint} Or use get_state (e.g. resource=\"tunnel\" or \"interfaces\") / fetch_config on the remote device."
                        ));
                    } else {
                        prompt.push_str(&format!("\nInvalid decision: {error}. Never set tool=null for OBSERVE or VERIFY; choose a concrete read-only tool at the top level (such as get_state, fetch_routing, fetch_config, or network_show). For network_show, use a single unchained \"show ...\" command without pipes (|) or semicolons (;), or use get_state with resource=\"system\" (version/uptime/CPU/memory) or resource=\"interfaces\" (link state). objective/tool/target/final_answer must be strings (or permitted null), and reason/expected_observation must be arrays of strings, never objects. If the observations satisfy the entire request, return action_type FINISH and put a concise 1-2 sentence final_answer so the JSON completes within the token limit. Do not repeat completed operations."));
                    }
                    continue;
                }
                Err(error) => {
                    if error
                        .message
                        .starts_with("network_get_ip_info only inspects localhost")
                    {
                        if task.evidence.is_empty()
                            && planning_tools.iter().any(|tool| tool == "read_fact")
                        {
                            if let Some(fact_id) = first_fact_card_id(self.fact_cards) {
                                return Ok(ReplanOutcome::EarlyReturn(PlanDecision::Observe {
                                    tool: "read_fact".into(),
                                    target: None,
                                    args: serde_json::json!({"fact_id": fact_id}),
                                }));
                            }
                        }
                        if planning_tools.iter().any(|tool| tool == "fetch_config") {
                            let target_device = {
                                let goal_matches =
                                    matching_registered_devices(&task.task.goal, self.inventory);
                                if goal_matches.len() == 1 {
                                    Some(goal_matches[0].hostname.clone())
                                } else {
                                    unique_evidence_target(task, self.inventory, |_| true).or_else(
                                        || {
                                            if self.history.trim().is_empty() {
                                                return None;
                                            }
                                            let hist_matches = matching_registered_devices(
                                                self.history,
                                                self.inventory,
                                            );
                                            (hist_matches.len() == 1)
                                                .then(|| hist_matches[0].hostname.clone())
                                        },
                                    )
                                }
                            };
                            if let Some(target_device) = target_device {
                                return Ok(ReplanOutcome::EarlyReturn(PlanDecision::Observe {
                                    tool: "fetch_config".into(),
                                    target: Some(target_device),
                                    args: serde_json::json!({}),
                                }));
                            }
                        }
                    }
                    if let Some(fallback) = deterministic_missing_observation_fallback(
                        task,
                        self.history,
                        self.inventory,
                        planning_tools,
                    ) {
                        return Ok(ReplanOutcome::EarlyReturn(fallback));
                    }
                    if should_finish_from_evidence_on_planner_error(
                        task,
                        &error.message,
                        statistics_host.is_some(),
                    ) {
                        return Ok(ReplanOutcome::Decision(PlannerDecision {
                            action: crate::ActionType::Finish,
                            objective: task.task.goal.clone(),
                            tool: None,
                            target: None,
                            parameters: serde_json::json!({}),
                            reason: vec![],
                            expected_observation: vec![],
                            final_answer: None,
                        }));
                    }
                    return Err(error);
                }
            };
            let has_latency_gap = missing_latency_investigation_observation(
                task,
                self.history,
                self.inventory,
                planning_tools,
            )
            .is_some();
            if matches!(
                proposed.action,
                crate::ActionType::Finish | crate::ActionType::AskHuman
            ) && task.evidence.is_empty()
                && !self.history.trim().is_empty()
                && (!self.fact_cards.trim().is_empty()
                    || (!has_latency_gap
                        && crate::dispatch::select_dispatch_mode_for_devices(
                            self.history,
                            self.devices,
                        ) == crate::DispatchMode::Agent))
                && !crate::dispatch::is_explanatory_request(&task.task.goal.to_lowercase())
                && !crate::reference_context::is_explicit_manual_request(&task.task.goal)
            {
                if attempt == 0 {
                    prompt.push_str("\nThis follow-up depends on the previous device investigation and no Fact or device has been inspected yet. Do not return FINISH or ASK_HUMAN without evidence. Call tool=\"read_fact\" with parameters={\"fact_id\":\"F-...\"} from Known Fact index cards, or inspect the target device from the disambiguation hint with get_state/fetch_config.");
                    continue;
                }
                if planning_tools.iter().any(|tool| tool == "read_fact") {
                    if let Some(fact_id) = first_fact_card_id(self.fact_cards) {
                        return Ok(ReplanOutcome::EarlyReturn(PlanDecision::Observe {
                            tool: "read_fact".into(),
                            target: None,
                            args: serde_json::json!({"fact_id": fact_id}),
                        }));
                    }
                }
            }
            if matches!(
                proposed.action,
                crate::ActionType::Observe | crate::ActionType::Verify
            ) {
                if let Some(tool) = proposed.tool.as_deref() {
                    // Resolve target before duplicate/guard checks so omitted or empty
                    // targets cannot bypass replanning and fail later in ChatService.
                    proposed.target = self.resolve_observe_target(
                        task,
                        tool,
                        proposed.target.as_deref(),
                        &proposed.parameters,
                    );
                }
            }
            if let Some(feedback) =
                self.check_missing_observation_feedback(task, &proposed, planning_tools)
            {
                if attempt == 0 {
                    prompt.push_str(&feedback);
                    continue;
                }
                if let Some(fallback) = deterministic_missing_observation_fallback(
                    task,
                    self.history,
                    self.inventory,
                    planning_tools,
                ) {
                    return Ok(ReplanOutcome::EarlyReturn(fallback));
                }
            }
            if proposed.action == crate::ActionType::AskHuman {
                if let Some(target_device) =
                    missing_config_target_before_ask_human(task, self.inventory, planning_tools)
                {
                    if attempt == 0 {
                        prompt.push_str(&format!(
                            "\nDo not ask the user yet: get_state does not return IPv6 addresses or full configuration settings. Before returning ASK_HUMAN, inspect the configuration on {target_device} using tool=\"fetch_config\", target=\"{target_device}\", parameters={{}}."
                        ));
                        continue;
                    }
                    return Ok(ReplanOutcome::EarlyReturn(PlanDecision::Observe {
                        tool: "fetch_config".into(),
                        target: Some(target_device),
                        args: serde_json::json!({}),
                    }));
                }
            }
            if matches!(
                proposed.action,
                crate::ActionType::Observe | crate::ActionType::Verify
            ) {
                if let Some(observation) = proposed
                    .tool
                    .as_deref()
                    .and_then(|tool| {
                        observed_request(
                            task,
                            tool,
                            proposed.target.as_deref(),
                            &proposed.parameters,
                            self.inventory,
                        )
                    })
                    .filter(|item| observation_succeeded(item))
                {
                    if attempt == 1 {
                        if let Some(outcome) = try_fallback_or_finish_from_evidence(
                            task,
                            self.history,
                            self.inventory,
                            planning_tools,
                            statistics_host.is_some(),
                        ) {
                            return Ok(outcome);
                        }
                        return Ok(ReplanOutcome::EarlyReturn(PlanDecision::AskUser {
                            message: format!(
                                "同じ確認の繰り返しを停止しました。依頼全体の完了はまだ確認できません。取得済みの結果:\n{}\n追加で確認する対象・条件を指定してください。",
                                task.evidence
                                    .iter()
                                    .map(|item| item.content.as_str())
                                    .collect::<Vec<_>>()
                                    .join("\n")
                            ),
                        }));
                    }
                    if is_cli_error_output(&observation.content) {
                        prompt.push_str(&format!(
                            "\nThe proposed command previously failed with a CLI error and must not be repeated: {}\nChoose a vendor-appropriate command or tool for the remaining goal, or return ASK_HUMAN/FINISH with observed facts.",
                            observation.content
                        ));
                    } else {
                        prompt.push_str(&format!(
                            "\nThe proposed operation already succeeded. Do not repeat it. Existing result: {}\nUse this result to choose a different operation for the remaining goal, FINISH if complete, or ASK_HUMAN if required information is missing.",
                            observation.content
                        ));
                    }
                    continue;
                }
                if proposed.tool.as_deref() == Some("network_show") {
                    if let Some(reason) = invalid_yamaha_network_show_reason(
                        proposed.target.as_deref(),
                        &proposed.parameters,
                        self.inventory,
                    ) {
                        if attempt == 0 {
                            prompt.push_str(&format!(
                                "\nInvalid Yamaha CLI command: {reason} Use a valid command like `show status lan1` or return FINISH if the required facts are already observed."
                            ));
                            continue;
                        }
                        if let Some(outcome) = try_fallback_or_finish_from_evidence(
                            task,
                            self.history,
                            self.inventory,
                            planning_tools,
                            statistics_host.is_some(),
                        ) {
                            return Ok(outcome);
                        }
                    }
                }
            }
            decision = Some(proposed);
            break;
        }
        Ok(ReplanOutcome::Decision(decision.expect(
            "bounded replanning produces a decision or returns",
        )))
    }

    fn check_missing_observation_feedback(
        &self,
        task: &TaskSnapshot,
        proposed: &PlannerDecision,
        planning_tools: &[String],
    ) -> Option<String> {
        let is_duplicate_observe = matches!(
            proposed.action,
            crate::ActionType::Observe | crate::ActionType::Verify
        ) && proposed
            .tool
            .as_deref()
            .and_then(|tool| {
                observed_request(
                    task,
                    tool,
                    proposed.target.as_deref(),
                    &proposed.parameters,
                    self.inventory,
                )
            })
            .is_some_and(observation_succeeded);

        if let Some((target_device, missing_resource)) =
            missing_graph_impact_arp_or_ndp_target(task, self.inventory, planning_tools)
        {
            if matches!(
                proposed.action,
                crate::ActionType::Finish | crate::ActionType::AskHuman
            ) || is_duplicate_observe
            {
                return Some(format!(
                    "\nThe graph_impact result reported missing `{missing_resource}` data on {target_device}. Do not finish, ask the user, or repeat graph_impact. Call tool=\"get_state\", target=\"{target_device}\", parameters={{\"device\":\"{target_device}\",\"resource\":\"{missing_resource}\"}} to observe live connected endpoints."
                ));
            }
        }
        if let Some((target_device, missing_resource)) =
            missing_arp_or_ndp_target(task, self.inventory, planning_tools)
        {
            if matches!(
                proposed.action,
                crate::ActionType::Finish | crate::ActionType::AskHuman
            ) || is_duplicate_observe
            {
                return Some(format!(
                    "\nThe goal also requires checking `{missing_resource}` on {target_device}, which has not been observed yet. Do not finish, ask the user, or repeat completed observations. Call tool=\"get_state\", target=\"{target_device}\", parameters={{\"device\":\"{target_device}\",\"resource\":\"{missing_resource}\"}}."
                ));
            }
        }
        if let Some(target_device) =
            missing_ipv6_routing_target(task, self.inventory, planning_tools)
        {
            if matches!(
                proposed.action,
                crate::ActionType::Finish | crate::ActionType::AskHuman
            ) || is_duplicate_observe
            {
                return Some(format!(
                    "\nThe existing routing observation for {target_device} only contains IPv4 routes and lacks IPv6 routing information. Do not finish, ask the user, or repeat the same fetch_routing call yet. Inspect IPv6 routes on {target_device} using tool=\"network_show\", target=\"{target_device}\", parameters={{\"command\":\"show ipv6 route\"}} (or tool=\"fetch_config\" if needed)."
                ));
            }
        }
        if let Some(target_device) =
            missing_system_state_after_network_show_error(task, self.inventory, planning_tools)
        {
            if matches!(
                proposed.action,
                crate::ActionType::Finish | crate::ActionType::AskHuman
            ) || proposed.tool.as_deref() == Some("network_show")
            {
                return Some(format!(
                    "\nThe previous network_show command failed on {target_device}. Do not guess another CLI command or give up yet. Use tool=\"get_state\", target=\"{target_device}\", parameters={{\"device\":\"{target_device}\",\"resource\":\"system\"}} for version, uptime, CPU, and memory (and resource=\"interfaces\" for interface link states)."
                ));
            }
        }
        if let Some(target_device) =
            missing_tunnel_endpoint_config_target(task, self.inventory, planning_tools)
        {
            if matches!(
                proposed.action,
                crate::ActionType::Finish | crate::ActionType::AskHuman
            ) || is_duplicate_observe
            {
                return Some(format!(
                    "\nThe observed tunnel state for {target_device} does not include peer endpoint (`dst`) addresses. Do not finish, ask the user, or repeat get_state yet. Inspect tunnel endpoint configuration on {target_device} using tool=\"fetch_config\", target=\"{target_device}\", parameters={{}}."
                ));
            }
        }
        let has_cli_error = task.evidence.iter().any(|item| {
            item.source.tool.as_deref() == Some("network_show")
                && is_cli_error_output(&item.content)
        });
        if (matches!(
            proposed.action,
            crate::ActionType::Finish | crate::ActionType::AskHuman
        ) || is_duplicate_observe
            || (has_cli_error && proposed.tool.as_deref() == Some("network_show")))
            && is_multi_section_compound_goal(&task.task.goal)
        {
            if let Some(PlanDecision::Observe { tool, target, args }) =
                missing_compound_readonly_target(task, self.inventory, planning_tools)
            {
                let same_network_show = proposed.tool.as_deref() == Some("network_show")
                    && tool == "network_show"
                    && proposed.parameters["command"]
                        .as_str()
                        .zip(args["command"].as_str())
                        .is_some_and(|(a, b)| a.trim().eq_ignore_ascii_case(b.trim()));
                if !same_network_show {
                    let target_str = target.as_deref().unwrap_or("the target device");
                    return Some(format!(
                        "\nThis compound request still has unobserved items on {target_str}. Do not finish, ask the user, or repeat invalid/completed observations yet. Call tool=\"{tool}\", target=\"{target_str}\", parameters={args}."
                    ));
                }
            }
        }
        if (matches!(
            proposed.action,
            crate::ActionType::Finish | crate::ActionType::AskHuman
        ) || is_duplicate_observe)
        {
            if let Some(gap) = missing_latency_investigation_observation(
                task,
                self.history,
                self.inventory,
                planning_tools,
            ) {
                return Some(gap.feedback);
            }
        }
        None
    }

    /// Resolves omitted/empty observation targets using parameters, goal, evidence,
    /// or disambiguation history so replanning and finalization see the same target.
    fn resolve_observe_target(
        &self,
        task: &TaskSnapshot,
        tool: &str,
        target: Option<&str>,
        parameters: &serde_json::Value,
    ) -> Option<String> {
        let mut resolved = target
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned);
        if resolved.is_none()
            && matches!(
                tool,
                "get_state" | "fetch_config" | "fetch_routing" | "fetch_arp" | "network_show"
            )
        {
            resolved = parameters
                .get("device")
                .or_else(|| parameters.get("target"))
                .and_then(serde_json::Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| resolve_registered_hostname(s, self.inventory));
            if resolved.is_none() {
                let goal_matches = matching_registered_devices(&task.task.goal, self.inventory);
                if goal_matches.len() == 1 {
                    resolved = Some(goal_matches[0].hostname.clone());
                } else {
                    resolved = unique_evidence_target(task, self.inventory, |_| true);
                }
                if resolved.is_none() && !self.history.trim().is_empty() {
                    let history_matches = matching_registered_devices(self.history, self.inventory);
                    if history_matches.len() == 1 {
                        resolved = Some(history_matches[0].hostname.clone());
                    }
                }
            }
        }
        resolved
    }

    async fn finalize_decision(
        &self,
        task: &TaskSnapshot,
        decision: PlannerDecision,
        analytics: Option<&dyn ObservationAnalyticsPort>,
        planning_tools: &[String],
        has_statistics_host: bool,
        answer_streaming: Option<crate::response::StreamingAnswerSink<'_>>,
    ) -> Result<PlanDecision, CoreError> {
        match decision.action {
            crate::ActionType::Finish => {
                let factual_brief = decision.final_answer.unwrap_or(decision.objective);
                let answer = crate::response::present_completion_with_analytics_streaming(
                    task,
                    &factual_brief,
                    self.history,
                    self.reference_material,
                    self.attachments,
                    self.inference,
                    analytics,
                    answer_streaming,
                )
                .await;
                Ok(PlanDecision::Complete { brief: answer })
            }
            crate::ActionType::AskHuman => Ok(PlanDecision::AskUser {
                message: decision.final_answer.unwrap_or(decision.objective),
            }),
            crate::ActionType::Observe | crate::ActionType::Verify => {
                let tool = decision
                    .tool
                    .ok_or_else(|| CoreError::validation("planner omitted a read-only tool"))?;
                let target = self.resolve_observe_target(
                    task,
                    &tool,
                    decision.target.as_deref(),
                    &decision.parameters,
                );
                if observed_request(
                    task,
                    &tool,
                    target.as_deref(),
                    &decision.parameters,
                    self.inventory,
                )
                .is_some_and(observation_succeeded)
                {
                    match try_fallback_or_finish_from_evidence(
                        task,
                        self.history,
                        self.inventory,
                        planning_tools,
                        has_statistics_host,
                    ) {
                        Some(ReplanOutcome::EarlyReturn(plan)) => return Ok(plan),
                        Some(ReplanOutcome::Decision(finish_decision)) => {
                            let factual_brief = finish_decision
                                .final_answer
                                .unwrap_or(finish_decision.objective);
                            let answer =
                                crate::response::present_completion_with_analytics_streaming(
                                    task,
                                    &factual_brief,
                                    self.history,
                                    self.reference_material,
                                    self.attachments,
                                    self.inference,
                                    analytics,
                                    answer_streaming,
                                )
                                .await;
                            return Ok(PlanDecision::Complete { brief: answer });
                        }
                        None => {
                            return Ok(PlanDecision::AskUser {
                                message: format!(
                                    "同じ確認の繰り返しを停止しました。依頼全体の完了はまだ確認できません。取得済みの結果:\n{}\n追加で確認する対象・条件を指定してください。",
                                    task.evidence
                                        .iter()
                                        .map(|item| item.content.as_str())
                                        .collect::<Vec<_>>()
                                        .join("\n")
                                ),
                            });
                        }
                    }
                }
                Ok(PlanDecision::Observe {
                    tool,
                    target,
                    args: decision.parameters,
                })
            }
            crate::ActionType::Configure | crate::ActionType::Rollback => {
                let target = decision.target.ok_or_else(|| {
                    CoreError::validation("configuration plan requires a registered target")
                })?;
                let tool_id = decision.tool.as_deref().unwrap_or("network_config");
                let commands = decision
                    .parameters
                    .get("commands")
                    .and_then(serde_json::Value::as_array);
                if tool_id == "network_config" {
                    let commands = commands.ok_or_else(|| {
                        CoreError::validation("configuration plan requires a commands array")
                    })?;
                    if commands.is_empty() {
                        return Err(CoreError::validation(
                            "configuration plan requires at least one command",
                        ));
                    }
                }
                let plan = self
                    .approval
                    .propose(&target, tool_id, &decision.parameters, &decision.objective)
                    .await?;
                Ok(PlanDecision::AwaitApproval {
                    plan,
                    message: "提案した操作内容を確認し、承認後に実行してください。".into(),
                })
            }
        }
    }
}

enum ReplanOutcome {
    EarlyReturn(PlanDecision),
    Decision(PlannerDecision),
}

fn first_fact_card_id(fact_cards: &str) -> Option<String> {
    let mut fallback = None;
    for line in fact_cards.lines() {
        let trimmed = line.trim().trim_start_matches('-').trim();
        let Some(rest) = trimmed.strip_prefix('[') else {
            continue;
        };
        let Some(end) = rest.find(']') else {
            continue;
        };
        let id = rest[..end].trim();
        if !id.starts_with("F-") {
            continue;
        }
        if !trimmed.contains("[EXPIRED") {
            return Some(id.to_string());
        }
        if fallback.is_none() {
            fallback = Some(id.to_string());
        }
    }
    fallback
}

fn is_retryable_planner_error(message: &str, has_statistics_host: bool) -> bool {
    message.starts_with("invalid planner decision:")
        || message.starts_with("invalid planner JSON:")
        || matches!(
            message,
            "planner did not return a JSON decision"
                | "network_show accepts one bounded read-only show command"
                | "interface state requires a target device"
                | "state observation requires a resource"
                | "device observation requires a target device"
                | "get_operation_plan requires an existing operation plan id"
                | "network_get_ip_info only inspects localhost; use get_state or fetch_config for remote devices"
                | "action Observe requires a tool"
                | "action Verify requires a tool"
        )
        || has_statistics_host
}

fn try_fallback_or_finish_from_evidence(
    task: &TaskSnapshot,
    history: &str,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
    has_statistics_host: bool,
) -> Option<ReplanOutcome> {
    if let Some(fallback) =
        deterministic_missing_observation_fallback(task, history, inventory, planning_tools)
    {
        return Some(ReplanOutcome::EarlyReturn(fallback));
    }
    if can_finish_from_evidence_on_duplicate(
        task,
        history,
        inventory,
        planning_tools,
        has_statistics_host,
    ) {
        return Some(ReplanOutcome::Decision(PlannerDecision {
            action: crate::ActionType::Finish,
            objective: task.task.goal.clone(),
            tool: None,
            target: None,
            parameters: serde_json::json!({}),
            reason: vec![],
            expected_observation: vec![],
            final_answer: None,
        }));
    }
    None
}

fn can_finish_from_evidence_on_duplicate(
    task: &TaskSnapshot,
    history: &str,
    inventory: &[RegisteredDevice],
    planning_tools: &[String],
    has_statistics_host: bool,
) -> bool {
    if has_statistics_host || crate::intent::is_configuration_change_request(&task.task.goal) {
        return false;
    }
    let has_valid_evidence = task
        .evidence
        .iter()
        .any(|item| observation_succeeded(item) && !is_cli_error_output(&item.content));
    if !has_valid_evidence
        || task
            .evidence
            .iter()
            .any(|item| !observation_succeeded(item))
    {
        return false;
    }
    let has_unrecovered_cli_error = task.evidence.iter().any(|item| {
        if !is_cli_error_output(&item.content) {
            return false;
        }
        if item.source.tool.as_deref() != Some("network_show") {
            return true;
        }
        let recovered_by_network_show = task.evidence.iter().any(|other| {
            observation_succeeded(other)
                && !is_cli_error_output(&other.content)
                && other.source.tool.as_deref() == Some("network_show")
        });
        let recovered_by_system_or_config = task.evidence.iter().any(|other| {
            observation_succeeded(other)
                && !is_cli_error_output(&other.content)
                && (other.source.tool.as_deref() == Some("fetch_config")
                    || (other.source.tool.as_deref() == Some("get_state")
                        && other.source.request.as_deref().is_some_and(|raw| {
                            serde_json::from_str::<serde_json::Value>(raw)
                                .ok()
                                .is_some_and(|v| v["resource"] == "system")
                        })
                        && missing_system_state_after_network_show_error(
                            task,
                            inventory,
                            planning_tools,
                        )
                        .is_none()))
        });
        !(recovered_by_network_show || recovered_by_system_or_config)
    });
    if has_unrecovered_cli_error
        || missing_compound_readonly_target(task, inventory, planning_tools).is_some()
        || missing_ipv6_routing_target(task, inventory, planning_tools).is_some()
        || missing_system_state_after_network_show_error(task, inventory, planning_tools).is_some()
        || missing_graph_impact_arp_or_ndp_target(task, inventory, planning_tools).is_some()
        || missing_arp_or_ndp_target(task, inventory, planning_tools).is_some()
        || missing_tunnel_endpoint_config_target(task, inventory, planning_tools).is_some()
        || missing_latency_investigation_observation(task, history, inventory, planning_tools)
            .is_some()
    {
        return false;
    }
    let has_probe_evidence = task.evidence.iter().any(|item| {
        matches!(
            item.source.tool.as_deref(),
            Some(
                "self_network_test_connection"
                    | "self_network_test_net_connection"
                    | "self_network_ping"
                    | "self_network_traceroute"
            )
        )
    });
    let goal_lower = task.task.goal.to_lowercase();
    let asks_l4_or_icmp_probe = ["tcp", "udp", "ping", "traceroute"]
        .iter()
        .any(|kw| contains_ascii_word(&goal_lower, kw))
        || [
            "ピング",
            "トレース",
            "疎通",
            "開放",
            "ポートスキャン",
            "待ち受け",
        ]
        .iter()
        .any(|kw| goal_lower.contains(kw));
    let mentions_port = contains_ascii_word(&goal_lower, "port") || goal_lower.contains("ポート");
    let is_physical_port_query = goal_asks_physical_port_status(&goal_lower)
        || [
            "コンソールポート",
            "シリアルポート",
            "リンク状態",
            "リンクアップ",
            "リンクダウン",
        ]
        .iter()
        .any(|kw| goal_lower.contains(kw));
    let asks_probe = asks_l4_or_icmp_probe || (mentions_port && !is_physical_port_query);
    if has_probe_evidence || asks_probe {
        return false;
    }
    matching_registered_devices(&task.task.goal, inventory).len() <= 1
}

fn should_finish_from_evidence_on_planner_error(
    task: &TaskSnapshot,
    error_message: &str,
    has_statistics_host: bool,
) -> bool {
    !has_statistics_host
        && !crate::intent::is_configuration_change_request(&task.task.goal)
        && (error_message == "planner did not return a JSON decision"
            || error_message.starts_with("invalid planner JSON:")
            || error_message.starts_with("invalid planner decision:"))
        && task
            .evidence
            .iter()
            .any(|item| observation_succeeded(item) && !is_cli_error_output(&item.content))
}

// ---------------------------------------------------------------------------
// DB-driven CardPlanner (1-serial local SLM planner over IndexCard views)
// ---------------------------------------------------------------------------

pub use guards::{guard_planner_action, guard_planner_action_with_history};
pub use prompt::{
    build_card_planner_prompt, select_hot_and_cold_cards, summarize_intent_params,
    HotColdPromptContext, IntentExecutionSummary, MAX_COLD_CARDS, PLANNER_SYSTEM_PREFIX,
};
pub use shortcuts::{try_build_shortcut_choice, try_build_shortcut_intents};

/// Extracts and parses a `PlannerAction` JSON object from raw LLM output
/// (tolerating optional markdown code fences).
pub fn parse_planner_action(
    raw: &str,
) -> Result<crate::domain::planner_action::PlannerAction, CoreError> {
    let trimmed = raw.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix("```json") {
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else if let Some(rest) = trimmed.strip_prefix("```") {
        rest.trim().strip_suffix("```").unwrap_or(rest).trim()
    } else {
        trimmed
    };
    let start = stripped
        .find('{')
        .ok_or_else(|| CoreError::invalid_input("planner did not return a JSON action"))?;
    let end = stripped
        .rfind('}')
        .ok_or_else(|| CoreError::invalid_input("planner action JSON is incomplete"))?;
    if end < start {
        return Err(CoreError::invalid_input(
            "planner action JSON boundaries are invalid",
        ));
    }
    serde_json::from_str(&stripped[start..=end])
        .map_err(|e| CoreError::validation(format!("invalid PlannerAction JSON: {e}")))
}

pub struct CardPlanner<'a> {
    pub inference: &'a dyn InferencePort,
}

impl CardPlanner<'_> {
    /// Runs a single serial planning turn against the Hot/Cold index card prompt,
    /// enforcing deterministic guards with one retry on parse/guard errors.
    pub async fn plan_step(
        &self,
        ctx: &HotColdPromptContext<'_>,
        all_available_cards: &[crate::domain::index_card::IndexCard],
        coverage: &[(String, String, crate::domain::fact_intent::ObservationState)],
        require_evidence: bool,
    ) -> Result<crate::domain::planner_action::PlannerAction, CoreError> {
        let mut prompt = build_card_planner_prompt(ctx);
        let mut last_err = None;
        for attempt in 0..2 {
            let raw = self.inference.complete(&prompt).await?;
            match parse_planner_action(&raw).and_then(|action| {
                guard_planner_action_with_history(
                    &action,
                    all_available_cards,
                    coverage,
                    ctx.intent_summaries,
                    require_evidence,
                    ctx.goal,
                )?;
                Ok(action)
            }) {
                Ok(action) => return Ok(action),
                Err(err) => {
                    if attempt == 0 {
                        prompt.push_str("\n\nPrevious action rejected: ");
                        prompt.push_str(&err.message);
                        prompt.push_str("\nReturn ONLY one corrected JSON action.");
                    }
                    last_err = Some(err);
                }
            }
        }
        Err(last_err.unwrap_or_else(|| CoreError::internal("CardPlanner failed without error")))
    }
}

#[cfg(test)]
mod card_planner_tests {
    use super::*;
    use crate::domain::fact_intent::{
        CanonicalSnapshotRecord, ObservationState, SnapshotStatusKind,
    };
    use crate::domain::index_card::{CardKind, IndexCard};
    use crate::domain::planner_action::{IntentLaneSpec, PlannerAction};

    fn live_card(id: &str, anomalies: Vec<String>) -> IndexCard {
        IndexCard {
            card_id: id.into(),
            kind: CardKind::LiveFact,
            subject_id: "R1".into(),
            title: format!("[{id}] R1 | routing | 1件 | 0s ago"),
            anomaly_flags: anomalies,
            body: Some(r#"{"count":1}"#.into()),
            age_label: "0s ago".into(),
        }
    }

    fn past_card(id: &str) -> IndexCard {
        IndexCard {
            card_id: id.into(),
            kind: CardKind::PastContext,
            subject_id: "198.51.100.20".into(),
            title: format!("[{id}] PAST_CHAT | 198.51.100.20 | old | 10m ago"),
            anomaly_flags: Vec::new(),
            body: Some("old summary".into()),
            age_label: "10m ago".into(),
        }
    }

    #[test]
    fn hot_cold_projection_expands_anomalies_and_caps_cold_titles() {
        let live = vec![
            live_card("F-1", vec!["ipv6_default_missing".into()]),
            live_card("F-2", vec![]),
            live_card("F-3", vec![]),
        ];
        let past = vec![past_card("H-1"), past_card("H-2")];
        let (hot, cold) = select_hot_and_cold_cards(&live, &past, &["F-2".into()], &[], 2);
        assert_eq!(hot.len(), 2);
        assert!(hot.iter().any(|c| c.card_id == "F-1"));
        assert!(hot.iter().any(|c| c.card_id == "F-2"));
        assert_eq!(cold.len(), 2);
        assert!(cold.iter().all(|c| c.body.is_none()));
    }

    #[test]
    fn guard_rejects_unobserved_ipv6_and_past_context_evidence_but_allows_observed_empty() {
        let cards = vec![live_card("F-1", vec![]), past_card("H-1")];
        let bad_past = PlannerAction::FinalAnswer {
            answer: "ok".into(),
            supporting_fact_ids: vec!["H-1".into()],
        };
        assert!(guard_planner_action(&bad_past, &cards, &[], true, "check").is_err());

        let unobs = vec![(
            "R1".into(),
            "routing_v6".into(),
            ObservationState::Unobserved,
        )];
        let fin = PlannerAction::FinalAnswer {
            answer: "ok".into(),
            supporting_fact_ids: vec!["F-1".into()],
        };
        assert!(guard_planner_action(&fin, &cards, &unobs, true, "R1 の IPv6 経路を確認").is_err());

        let empty_v6 = vec![(
            "R1".into(),
            "routing_v6".into(),
            ObservationState::ObservedEmpty {
                snapshot: CanonicalSnapshotRecord {
                    snapshot_id: "s1".into(),
                    device_id: Some("R1".into()),
                    source_kind: "routing_v6".into(),
                    status: SnapshotStatusKind::ObservedEmpty,
                    content_hash: "h".into(),
                    payload_json: "[]".into(),
                    raw_command: None,
                    observed_at: "2026-12-30T10:00:00Z".into(),
                    ttl_sec: 300,
                    valid: true,
                },
            },
        )];
        assert!(
            guard_planner_action(&fin, &cards, &empty_v6, true, "R1 の IPv6 経路を確認").is_ok()
        );
    }

    #[test]
    fn shortcut_intents_bypass_planner_for_routing_and_mac_queries() {
        let inv = vec![RegisteredDevice {
            id: Some("r1".into()),
            hostname: "R1".into(),
            ip: Some("192.0.2.1".into()),
            device_type: Some("cisco_ios".into()),
        }];
        let intents =
            try_build_shortcut_intents("R1 のルーティングと MAC テーブルを確認して", &inv)
                .expect("shortcut should match");
        assert_eq!(intents.len(), 2);
        assert_eq!(intents[0].lane, IntentLaneSpec::SessionIo);
        assert_eq!(intents[0].tool_kind, "fetch_routing");
        assert_eq!(intents[1].tool_kind, "get_state");
        let mac_params: serde_json::Value =
            serde_json::from_str(&intents[1].params_json).unwrap();
        assert_eq!(mac_params["device"], "R1");
        assert_eq!(mac_params["resource"], "mac_entry");
    }

    #[test]
    fn parse_planner_action_handles_code_fences() {
        let raw = "```json\n{\"action\":\"search_cards\",\"query\":\"198.51.100.20\"}\n```";
        let action = parse_planner_action(raw).unwrap();
        assert_eq!(
            action,
            PlannerAction::SearchCards {
                query: "198.51.100.20".into()
            }
        );
    }

    #[test]
    fn guard_planner_action_with_history_blocks_unsupported_get_state_and_duplicates() {
        use crate::domain::planner_action::IntentSpec;

        let routing_via_get_state = PlannerAction::DispatchIntents {
            intents: vec![IntentSpec {
                lane: IntentLaneSpec::SessionIo,
                tool_kind: "get_state".into(),
                device_id: Some("R1".into()),
                params_json: r#"{"device":"R1","resource":"routing"}"#.into(),
            }],
        };
        let err = guard_planner_action_with_history(
            &routing_via_get_state,
            &[],
            &[],
            &[],
            false,
            "R1 の経路を確認",
        )
        .unwrap_err();
        assert!(err.message.contains("fetch_routing"));

        let history = vec![
            IntentExecutionSummary {
                intent_id: "int-1".into(),
                tool_kind: "get_state".into(),
                device_id: Some("R1".into()),
                params_summary: Some("resource=interfaces".into()),
                status: "succeeded".into(),
                error_summary: None,
            },
            IntentExecutionSummary {
                intent_id: "int-2".into(),
                tool_kind: "self_network_ping".into(),
                device_id: Some("R1".into()),
                params_summary: Some("host=192.0.2.1".into()),
                status: "failed".into(),
                error_summary: Some("timeout".into()),
            },
        ];

        let dup_succeeded = PlannerAction::DispatchIntents {
            intents: vec![IntentSpec {
                lane: IntentLaneSpec::SessionIo,
                tool_kind: "get_state".into(),
                device_id: Some("R1".into()),
                params_json: r#"{"device":"R1","resource":"interfaces"}"#.into(),
            }],
        };
        assert!(
            guard_planner_action_with_history(&dup_succeeded, &[], &[], &history, false, "check")
                .is_err()
        );

        let dup_failed = PlannerAction::DispatchIntents {
            intents: vec![IntentSpec {
                lane: IntentLaneSpec::StatelessIo,
                tool_kind: "self_network_ping".into(),
                device_id: Some("R1".into()),
                params_json: r#"{"host":"192.0.2.1"}"#.into(),
            }],
        };
        assert!(
            guard_planner_action_with_history(&dup_failed, &[], &[], &history, false, "check")
                .is_err()
        );

        let fresh_config = PlannerAction::DispatchIntents {
            intents: vec![IntentSpec {
                lane: IntentLaneSpec::SessionIo,
                tool_kind: "fetch_config".into(),
                device_id: Some("R1".into()),
                params_json: r#"{"device":"R1"}"#.into(),
            }],
        };
        assert!(
            guard_planner_action_with_history(&fresh_config, &[], &[], &history, false, "check")
                .is_ok()
        );
    }
}
