//! Agent tool execution and canonical network observations.
use crate::error::{AppError, AppResult};
use crate::operations::operation_plans_for;
use crate::runtime_support::rag_ingested_paths_for;
use crate::{debug_trace, llm_runtime};
use mikomai_core::device::CredentialedReadOnlyTransport;
use mikomai_core::port::{PortFuture, ToolExecutorPort, ToolResult};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub(super) struct AgentExecutor {
    pub(super) service: Arc<crate::MikomaiService>,
    pub(super) registry: mikomai_core::device::ReadOnlyToolRegistry,
    pub(super) transport: Arc<dyn CredentialedReadOnlyTransport>,
    pub(super) graph: Arc<dyn crate::graph_port::GraphPort>,
    pub(super) rag: Arc<dyn mikomai_core::port::RagPort>,
    pub(super) rag_sources: Vec<PathBuf>,
    pub(super) canonical_inference: fn(&crate::MikomaiService, &str, &str) -> AppResult<String>,
    pub(super) decision_port: Option<Arc<dyn mikomai_core::nev::DecisionPort + Send + Sync>>,
    /// True only when the user goal explicitly asks to re-fetch/refresh live state.
    pub(super) allow_refresh: bool,
}

impl ToolExecutorPort for AgentExecutor {
    fn execute<'a>(
        &'a self,
        _task_id: uuid::Uuid,
        tool: &'a str,
        target: Option<&'a str>,
        args: &'a serde_json::Value,
    ) -> PortFuture<'a, ToolResult> {
        self.execute_with_intent_recording(tool, target, args, true)
    }
}

impl AgentExecutor {
    pub(super) fn execute_with_intent_recording<'a>(
        &'a self,
        tool: &'a str,
        target: Option<&'a str>,
        args: &'a serde_json::Value,
        record_intent: bool,
    ) -> PortFuture<'a, ToolResult> {
        Box::pin(async move {
            let run_id_for_intent = record_intent.then(crate::api::current_task_id).flatten();
            let intent_id = run_id_for_intent.as_ref().map(|run_id| {
                let id = format!("int-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
                let lane = crate::intent_dispatcher::classify_tool_lane(tool);
                let device_id = target
                    .or_else(|| args.get("device").and_then(serde_json::Value::as_str))
                    .or_else(|| args.get("host").and_then(serde_json::Value::as_str))
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                self.service.record_intent_start(
                    &id,
                    run_id,
                    lane,
                    tool,
                    device_id,
                    &args.to_string(),
                );
                id
            });
            let produced_fact_ids = std::sync::Mutex::new(Vec::<String>::new());
            let cache_hit = std::sync::atomic::AtomicBool::new(false);
            let record_fact = |tool_kind: &str,
                               device_id: Option<&str>,
                               raw_command: Option<&str>,
                               payload_json: &str| {
                let ids = record_fact_observation_best_effort(
                    self.graph.as_ref(),
                    tool_kind,
                    device_id,
                    raw_command,
                    payload_json,
                );
                if !ids.is_empty() {
                    crate::sync::lock_recover(&produced_fact_ids).extend(ids);
                }
            };
            let result: AppResult<ToolResult> = async {
            if self
                .service
                .llama
                .cancellation_flag()
                .load(Ordering::Relaxed)
            {
                return Err(AppError::internal("生成を停止しました。"));
            }
            if record_intent {
                if let Some(run_id) = crate::api::current_task_id() {
                    self.service.record_run_step(&run_id);
                }
            }
            if matches!(tool, "query_state" | "diff_state") {
                let mut args = args.clone();
                if args.get("device").is_none() {
                    if let Some(target) = target {
                        args["device"] = serde_json::json!(target);
                    }
                }
                return Ok(
                    match self.graph.execute_state(tool, &args).await {
                        Ok(output) => ToolResult {
                            output: output.to_string(),
                            success: true,
                        },
                        Err(error) => ToolResult {
                            output: error.to_string(),
                            success: false,
                        },
                    },
                );
            }
            if tool == "fetch_arp"
                || (tool == "get_state" && args["resource"] == "arp")
                || (tool == "network_show"
                    && args["command"]
                        .as_str()
                        .is_some_and(|command| command.to_ascii_lowercase().contains("arp")))
            {
                let requested = target
                    .or_else(|| args["device"].as_str())
                    .ok_or_else(|| AppError::invalid_input("ARP requires a target"))?;
                let device = if requested == "localhost" {
                    "localhost"
                } else {
                    self.registry
                        .devices()
                        .iter()
                        .find(|device| {
                            requested == device.hostname
                                || device.id.as_deref() == Some(requested)
                                || device.ip.as_deref() == Some(requested)
                        })
                        .map(|device| device.hostname.as_str())
                        .ok_or_else(|| AppError::invalid_input("ARP target is not registered"))?
                };
                let collector = |device: &str| self.collect_arp(device).map_err(AppError::into_core);
                let os_type = self
                    .registry
                    .devices()
                    .iter()
                    .find(|item| item.hostname == device)
                    .and_then(|item| item.device_type.as_deref())
                    .unwrap_or("local");
                let infer = |prompt: &str, grammar: &str| {
                    (self.canonical_inference)(&self.service, prompt, grammar).map_err(AppError::into_core)
                };
                let decision = self.decision_port.as_deref();
                return Ok(
                    match self
                        .graph
                        .get_arp_state(device, os_type, &collector, &infer, decision)
                        .await
                    {
                        Ok(table) => {
                            let output = table.to_string();
                            record_fact("arp", Some(device), None, &output);
                            ToolResult {
                                success: true,
                                output,
                            }
                        }
                        Err(error) => ToolResult {
                            success: false,
                            output: error.to_string(),
                        },
                    },
                );
            }
            if tool == "get_state" && args["resource"] == "interfaces" {
                debug_trace::emit(
                    "interface_state_request",
                    serde_json::json!({"target":target,"args":args}),
                );
                let requested = target
                    .or_else(|| args["device"].as_str())
                    .ok_or_else(|| AppError::invalid_input("Interface observation requires a target"))?;
                let device = self
                    .registry
                    .devices()
                    .iter()
                    .find(|device| {
                        requested == device.hostname
                            || device.id.as_deref() == Some(requested)
                            || device.ip.as_deref() == Some(requested)
                    })
                    .ok_or_else(|| AppError::invalid_input("Interface target is not registered"))?;
                let os_type = device.device_type.as_deref().unwrap_or("unknown");
                if let Err(error) = mikomai_vendors::driver_for_device_type(os_type)
                    .interface_commands(args["interface"].as_str())
                {
                    return Err(AppError::invalid_input(error));
                }
                let requested_refresh = args["refresh"].as_bool().unwrap_or(false);
                let effective_refresh = requested_refresh && self.allow_refresh;
                if !effective_refresh {
                    if let Some(snap) = fresh_canonical_snapshot_hit(
                        self.graph.as_ref(),
                        &device.hostname,
                        "interfaces",
                        args["interface"].as_str(),
                        chrono::Utc::now(),
                    ) {
                        cache_hit.store(true, std::sync::atomic::Ordering::Relaxed);
                        let linked = link_cached_snapshot_facts_best_effort(
                            self.graph.as_ref(),
                            &snap.snapshot_id,
                        );
                        crate::sync::lock_recover(&produced_fact_ids).extend(linked.clone());
                        debug_trace::emit(
                            "interface_state_cache_hit",
                            serde_json::json!({
                                "device": device.hostname,
                                "scope": args["interface"],
                                "snapshot_id": snap.snapshot_id,
                                "fact_ids": linked,
                                "requested_refresh": requested_refresh,
                            }),
                        );
                        if let Ok(canonical) =
                            serde_json::from_str::<serde_json::Value>(&snap.payload_json)
                        {
                            debug_trace::emit(
                                "interface_graph_state",
                                serde_json::json!({
                                    "device": device.hostname,
                                    "scope": args["interface"],
                                    "canonical": canonical,
                                }),
                            );
                        }
                        return Ok(ToolResult {
                            success: true,
                            output: snap.payload_json,
                        });
                    }
                }
                let collector = |name: &str| self.collect_resource(name, args).map_err(AppError::into_core);
                let infer = |prompt: &str, grammar: &str| {
                    (self.canonical_inference)(&self.service, prompt, grammar)
                        .map_err(AppError::into_core)
                };
                return Ok(
                    match self
                        .graph
                        .get_interface_state(
                            &device.hostname,
                            args["interface"].as_str().unwrap_or("all"),
                            effective_refresh,
                            os_type,
                            &collector,
                            &infer,
                        )
                        .await
                    {
                        Ok(table) => {
                            debug_trace::emit(
                                "interface_graph_state",
                                serde_json::json!({"device":device.hostname,"scope":args["interface"],"canonical":table}),
                            );
                            let output = table.to_string();
                            record_fact("interfaces", Some(&device.hostname), None, &output);
                            ToolResult {
                                success: true,
                                output,
                            }
                        }
                        Err(error) => ToolResult {
                            success: false,
                            output: error.to_string(),
                        },
                    },
                );
            }
            if tool == "get_state" {
                if let Some(resource) = args["resource"]
                    .as_str()
                    .filter(|resource| self.service.canonicalizer().supports_resource(resource))
                {
                    let requested = target
                        .or_else(|| args["device"].as_str())
                        .ok_or_else(|| AppError::invalid_input("Router observation requires a target"))?;
                    // Local NDP has its own deterministic observation path.
                    if !(resource == "ndp" && requested == "localhost") {
                        let device = self
                            .registry
                            .devices()
                            .iter()
                            .find(|device| {
                                requested == device.hostname
                                    || device.id.as_deref() == Some(requested)
                                    || device.ip.as_deref() == Some(requested)
                            })
                            .ok_or_else(|| AppError::invalid_input("Router observation target is not registered"))?;
                        let requested_refresh = args["refresh"].as_bool().unwrap_or(false);
                        let effective_refresh = requested_refresh && self.allow_refresh;
                        if !effective_refresh {
                            if let Some(snap) = fresh_canonical_snapshot_hit(
                                self.graph.as_ref(),
                                &device.hostname,
                                resource,
                                None,
                                chrono::Utc::now(),
                            ) {
                                cache_hit.store(true, std::sync::atomic::Ordering::Relaxed);
                                let linked = link_cached_snapshot_facts_best_effort(
                                    self.graph.as_ref(),
                                    &snap.snapshot_id,
                                );
                                crate::sync::lock_recover(&produced_fact_ids)
                                    .extend(linked.clone());
                                debug_trace::emit(
                                    "router_state_cache_hit",
                                    serde_json::json!({
                                        "device": device.hostname,
                                        "resource": resource,
                                        "snapshot_id": snap.snapshot_id,
                                        "fact_ids": linked,
                                        "requested_refresh": requested_refresh,
                                    }),
                                );
                                return Ok(ToolResult {
                                    success: true,
                                    output: snap.payload_json,
                                });
                            }
                        }
                        let collector = |name: &str| {
                            self.collect_resource(name, args).map_err(AppError::into_core)
                        };
                        let infer = |prompt: &str, grammar: &str| {
                            (self.canonical_inference)(&self.service, prompt, grammar)
                                .map_err(AppError::into_core)
                        };
                        let os_type = device.device_type.as_deref().unwrap_or("unknown");
                        debug_trace::emit(
                            "router_state_request",
                            serde_json::json!({"device":device.hostname,"resource":resource}),
                        );
                        return Ok(
                            match self
                                .graph
                                .get_router_state(
                                    &device.hostname,
                                    resource,
                                    effective_refresh,
                                    os_type,
                                    &collector,
                                    &infer,
                                )
                                .await
                            {
                                Ok(table) => {
                                    debug_trace::emit(
                                        "router_graph_state",
                                        serde_json::json!({"device":device.hostname,"resource":resource,"canonical":table}),
                                    );
                                    let output = table.to_string();
                                    let raw_cmd = (resource == "dhcp_relay")
                                        .then_some("show_config | local section interface");
                                    record_fact(resource, Some(&device.hostname), raw_cmd, &output);
                                    ToolResult {
                                        success: true,
                                        output,
                                    }
                                }
                                Err(error) => ToolResult {
                                    success: false,
                                    output: error.to_string(),
                                },
                            },
                        );
                    }
                }
            }
            if tool == "self_network_nwdiag" {
                let use_graph = args["source"].as_str() == Some("network_graph")
                    || args["from_graph"].as_bool() == Some(true);
                if use_graph {
                    let title = args["title"].as_str();
                    if let Some(svg) = self.graph.render_topology_svg(title)? {
                        return Ok(ToolResult {
                            success: true,
                            output: svg,
                        });
                    }
                    return Ok(ToolResult {
                        success: false,
                        output: "NetworkGraph に描画可能なデバイス・インターフェース情報がありません。".into(),
                    });
                }
                let schema = args
                    .get("schema")
                    .or_else(|| args.get("nwdiag"))
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| AppError::invalid_input("nwdiag schema is required"))?;
                if let Err(error) = mikomai_topology::validate_nwdiag(schema) {
                    return Ok(ToolResult {
                        success: false,
                        output: format!(
                            "nwdiag validation failed: {}\nPlease fix the syntax and call `self_network_nwdiag` again.",
                            error.message
                        ),
                    });
                }
            }
            if matches!(tool, "network_packet_analyze" | "network_packet_prepare") {
                if tool == "network_packet_prepare" {
                    let request: mikomai_core::network::packet::DhcpRequestPreviewInput =
                        serde_json::from_value(args.clone()).map_err(|e| AppError::internal(e.to_string()))?;
                    return Ok(ToolResult {
                        success: true,
                        output: mikomai_core::network::packet::prepare_dhcp_request_preview(
                            request,
                        )?,
                    });
                }
                let frame = args
                    .get("frame_hex")
                    .or_else(|| args.get("frameHex"))
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| AppError::invalid_input("network_packet_analyze requires frame_hex"))?;
                return Ok(ToolResult {
                    success: true,
                    output: mikomai_core::network::packet::analyze_ethernet_frame_hex(frame)?,
                });
            }
            if tool == "network_packet_safety" {
                let request: mikomai_core::network::packet::PacketSafetyRequest =
                    serde_json::from_value(args.clone()).map_err(|e| AppError::internal(e.to_string()))?;
                let outcome = mikomai_core::network::packet::run_packet_safety(request);
                let success = !matches!(
                    outcome,
                    mikomai_core::network::packet::PacketSafetyOutcome::Failed { .. }
                );
                return Ok(ToolResult {
                    success,
                    output: serde_json::to_string(&outcome).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if tool == "require_host_registered" {
                return Ok(ToolResult {
                    success: false,
                    output: "ホスト名の登録が必要です。IPアドレスおよびFQDNを直接指定したリモート接続は行えません。".into(),
                });
            }
            if matches!(
                tool,
                "ask_user_choice" | "ask_interface_choice" | "ask_ipaddress_choice"
            ) {
                let question = args
                    .get("question")
                    .or_else(|| args.get("message"))
                    .or_else(|| args.get("prompt"))
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("選択内容を指定してください。")
                    .trim();
                if question.is_empty() || question.len() > 2_000 {
                    return Err(AppError::internal("choice question must contain 1–2,000 characters"));
                }
                let options = args
                    .get("options")
                    .and_then(serde_json::Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(serde_json::Value::as_str)
                            .map(str::to_owned)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                if options.len() > 64 || options.iter().any(|item| item.len() > 256) {
                    return Err(AppError::internal("choice options exceed the portable limits"));
                }
                let label = match tool {
                    "ask_interface_choice" => "インターフェース選択",
                    "ask_ipaddress_choice" => "IPアドレス選択",
                    _ => "選択",
                };
                return Ok(ToolResult {
                    success: true,
                    output: format!(
                        "__ASK_HUMAN__{}",
                        serde_json::json!({"title":label,"question":question,"options":options})
                    ),
                });
            }
            if tool == "get_operation_plan" {
                let id = args
                    .get("id")
                    .or_else(|| args.get("plan_id"))
                    .or_else(|| args.get("planId"))
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| AppError::invalid_input("operation plan id is required"))?;
                let plans_owner = operation_plans_for(&self.service)?;
                let plans = plans_owner
                    .lock()
                    .map_err(|_| AppError::internal("operation plan store lock is poisoned"))?;
                let Some(plan) = plans.get(id) else {
                    return Ok(ToolResult {
                        success: false,
                        output: format!("operation plan `{id}` was not found"),
                    });
                };
                return Ok(ToolResult {
                    success: true,
                    output: serde_json::to_string(plan).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if tool == "query_network_graph" {
                let query = serde_json::json!({
                    "query": args
                        .get("query")
                        .or_else(|| args.get("userMessage"))
                        .or_else(|| args.get("user_message"))
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default(),
                    "device_name": args
                        .get("deviceName")
                        .or_else(|| args.get("device_name"))
                        .or_else(|| args.get("device"))
                        .and_then(serde_json::Value::as_str),
                    "ip_address": args
                        .get("ipAddress")
                        .or_else(|| args.get("ip_address"))
                        .or_else(|| args.get("ip"))
                        .and_then(serde_json::Value::as_str),
                    "vlan": args
                        .get("vlan")
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|value| u32::try_from(value).ok()),
                    "acl": args
                        .get("acl")
                        .and_then(serde_json::Value::as_str),
                });
                let output = self.graph.query_network(query).await?;
                return Ok(ToolResult {
                    success: true,
                    output: serde_json::to_string(&output).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if tool == "get_subgraph" {
                let output = self.graph.get_subgraph(args.clone()).await?;
                return Ok(ToolResult {
                    success: true,
                    output: serde_json::to_string(&output).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if tool == "graph_neighbors" {
                let output = self.graph.graph_neighbors(args.clone()).await?;
                let rendered = serde_json::to_string(&output)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                record_fact(
                    tool,
                    args.get("device").and_then(|v| v.as_str()).or(target),
                    None,
                    &rendered,
                );
                return Ok(ToolResult {
                    success: true,
                    output: rendered,
                });
            }
            if tool == "graph_path" {
                let output = self.graph.graph_path(args.clone()).await?;
                let rendered = serde_json::to_string(&output)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                record_fact(
                    tool,
                    args.get("src").and_then(|v| v.as_str()).or(target),
                    None,
                    &rendered,
                );
                return Ok(ToolResult {
                    success: true,
                    output: rendered,
                });
            }
            if tool == "graph_impact" {
                let output = self.graph.graph_impact(args.clone()).await?;
                let rendered = serde_json::to_string(&output)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                record_fact(
                    tool,
                    args.get("device").and_then(|v| v.as_str()).or(target),
                    None,
                    &rendered,
                );
                return Ok(ToolResult {
                    success: true,
                    output: rendered,
                });
            }
            if tool == "graph_route_impact" {
                let output = self.graph.graph_route_impact(args.clone()).await?;
                let rendered = serde_json::to_string(&output)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                record_fact(
                    tool,
                    args.get("device")
                        .or_else(|| args.get("prefix"))
                        .and_then(|v| v.as_str())
                        .or(target),
                    None,
                    &rendered,
                );
                return Ok(ToolResult {
                    success: true,
                    output: rendered,
                });
            }
            if tool == "graph_common_transit" {
                let output = self.graph.graph_common_transit(args.clone()).await?;
                let rendered = serde_json::to_string(&output)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                record_fact(tool, target, None, &rendered);
                return Ok(ToolResult {
                    success: true,
                    output: rendered,
                });
            }
            if tool == "graph_vlan_continuity" {
                let output = self.graph.graph_vlan_continuity(args.clone()).await?;
                let rendered = serde_json::to_string(&output)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                record_fact(
                    tool,
                    args.get("src_device").and_then(|v| v.as_str()).or(target),
                    None,
                    &rendered,
                );
                return Ok(ToolResult {
                    success: true,
                    output: rendered,
                });
            }
            if tool == "locate_endpoint" {
                let output = self.graph.locate_endpoint(args.clone()).await?;
                let rendered = serde_json::to_string(&output)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                record_fact(
                    tool,
                    args.get("ip")
                        .or_else(|| args.get("mac"))
                        .and_then(|v| v.as_str())
                        .or(target),
                    None,
                    &rendered,
                );
                return Ok(ToolResult {
                    success: true,
                    output: rendered,
                });
            }
            if tool == "read_fact" {
                let fact_id = args
                    .get("fact_id")
                    .or_else(|| args.get("id"))
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| AppError::invalid_input("fact_id is required"))?;
                let Some(port) = self.graph.fact_intent() else {
                    return Ok(ToolResult {
                        success: false,
                        output: "Fact store is unavailable".into(),
                    });
                };
                let now = chrono::Utc::now().to_rfc3339();
                let Some(mut detail) = port
                    .get_fact_detail(fact_id, &now)
                    .map_err(|e| AppError::storage(e.message))?
                else {
                    return Ok(ToolResult {
                        success: false,
                        output: format!("Fact `{fact_id}` was not found"),
                    });
                };
                for snap in &mut detail.snapshots {
                    if snap.payload_json.chars().count() > 4000 {
                        let truncated: String = snap.payload_json.chars().take(4000).collect();
                        snap.payload_json = format!("{truncated}\n...[truncated]");
                    }
                }
                let output = serde_json::to_string(&detail)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                crate::sync::lock_recover(&produced_fact_ids).push(detail.fact.fact_id);
                return Ok(ToolResult {
                    success: true,
                    output,
                });
            }
            if tool == "search_facts" {
                let query = args
                    .get("query")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .trim();
                let limit = args
                    .get("limit")
                    .and_then(serde_json::Value::as_u64)
                    .map(|v| (v as usize).clamp(1, 30))
                    .unwrap_or(10);
                let Some(port) = self.graph.fact_intent() else {
                    return Ok(ToolResult {
                        success: true,
                        output: "[]".into(),
                    });
                };
                let mut seen = std::collections::BTreeSet::<String>::new();
                let mut ordered_ids = Vec::<String>::new();
                if !query.is_empty() {
                    if let Ok(hits) = port.search_cards_fts(query, limit) {
                        for hit in hits {
                            if seen.insert(hit.card_id.clone()) {
                                ordered_ids.push(hit.card_id);
                            }
                        }
                    }
                }
                let lower_query = query.to_ascii_lowercase();
                if let Ok(snapshot) = port.load_fact_intent_graph(false, 100) {
                    for fact in mikomai_core::domain::fact_intent::filter_live_head_facts(
                        &snapshot.facts,
                        &snapshot.supersedes_edges,
                    ) {
                        let matches = lower_query.is_empty()
                            || fact.subject_id.to_ascii_lowercase().contains(&lower_query)
                            || fact.fact_type.to_ascii_lowercase().contains(&lower_query)
                            || fact.title.to_ascii_lowercase().contains(&lower_query);
                        if matches && seen.insert(fact.fact_id.clone()) {
                            ordered_ids.push(fact.fact_id.clone());
                        }
                    }
                }
                let now = chrono::Utc::now().to_rfc3339();
                let mut items = Vec::new();
                for fact_id in ordered_ids.into_iter().take(limit) {
                    if let Ok(Some(detail)) = port.get_fact_detail(&fact_id, &now) {
                        items.push(serde_json::json!({
                            "fact_id": detail.fact.fact_id,
                            "subject_id": detail.fact.subject_id,
                            "fact_type": detail.fact.fact_type,
                            "title": detail.fact.title,
                            "expired": detail.expired,
                            "age_sec": detail.age_sec,
                            "ttl_sec": detail.ttl_sec,
                            "recommended_tool": detail.recommended_tool,
                        }));
                    }
                }
                let output = serde_json::to_string(&items)
                    .map_err(|e| AppError::internal(e.to_string()))?;
                return Ok(ToolResult {
                    success: true,
                    output,
                });
            }
            if matches!(
                tool,
                "find_ip_by_mac" | "find_mac_by_ip" | "find_interface_by_mac"
            ) {
                let lookup = match tool {
                    "find_ip_by_mac" => "ip_by_mac",
                    "find_mac_by_ip" => "mac_by_ip",
                    _ => "interface_by_mac",
                };
                let key = if tool == "find_mac_by_ip" {
                    "ip"
                } else {
                    "mac"
                };
                let value = args
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| AppError::invalid_input(format!("{key} is required")))?;
                let device = args
                    .get("device")
                    .or_else(|| args.get("device_name"))
                    .or_else(|| args.get("deviceName"))
                    .and_then(serde_json::Value::as_str);
                let output = self.graph.find_endpoint(lookup, value, device).await?;
                return Ok(ToolResult {
                    success: true,
                    output: serde_json::to_string(&output).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if tool == "query_openconfig_tree" {
                let domain = args.get("domain").and_then(serde_json::Value::as_str);
                let query = args.get("query").and_then(serde_json::Value::as_str);
                let vendor_hint = args
                    .get("vendor")
                    .or_else(|| args.get("brand"))
                    .and_then(serde_json::Value::as_str);
                let root = self
                    .rag_sources
                    .iter()
                    .map(|p| p.join("openconfig"))
                    .find(|p| p.is_dir());
                let output = self.service.doc_ingest().inspect_openconfig_tree_json(
                    root.as_deref(),
                    domain,
                    vendor_hint,
                    query,
                )?;
                return Ok(ToolResult {
                    success: true,
                    output,
                });
            }
            if matches!(tool, "query_nw_db" | "network_query_nw_db" | "query_rag") {
                let query = args
                    .get("query")
                    .or_else(|| args.get("userMessage"))
                    .and_then(serde_json::Value::as_str)
                    .filter(|query| !query.trim().is_empty())
                    .ok_or_else(|| AppError::invalid_input("knowledge query is required"))?;
                let brand = args
                    .get("brand")
                    .or_else(|| args.get("vendor"))
                    .or_else(|| args.get("device_vendor"))
                    .and_then(serde_json::Value::as_str)
                    .or_else(|| {
                        target
                            .and_then(|target| {
                                self.registry.devices().iter().find(|device| {
                                    target == device.hostname
                                        || device.id.as_deref() == Some(target)
                                        || device.ip.as_deref() == Some(target)
                                })
                            })
                            .and_then(|device| device.device_type.as_deref())
                            .and_then(mikomai_core::agent::rag_brand_for_device_type)
                    });
                for source in &self.rag_sources {
                    if !source.is_dir() {
                        continue;
                    }
                    let should_ingest = rag_ingested_paths_for(&self.service)
                        .lock()
                        .map_err(|_| AppError::internal("RAG index state is unavailable"))?
                        .insert(source.clone());
                    if should_ingest {
                        if let Err(error) = self.rag.ingest_path(source).await {
                            rag_ingested_paths_for(&self.service)
                                .lock()
                                .ok()
                                .map(|mut paths| paths.remove(source));
                            return Err(error.into());
                        }
                    }
                }
                let hits = self.rag.search(query, brand).await?;
                let output = if args["expand_documents"] == true && !hits.citations.is_empty() {
                    let paths = hits
                        .citations
                        .iter()
                        .take(3)
                        .map(|citation| citation.source_path.clone())
                        .collect::<Vec<_>>();
                    let documents = self
                        .rag
                        .expand_selected_documents_for_brand(&paths, brand)
                        .await?;
                    mikomai_core::reference_context::deduplicate_selected_references(&documents)
                } else {
                    hits.output
                };
                if hits.success && (!output.trim().is_empty() || !hits.citations.is_empty()) {
                    let excerpt: String = output.chars().take(1500).collect();
                    let payload = serde_json::json!({
                        "query": query,
                        "brand": brand,
                        "citations": hits.citations,
                        "output": excerpt,
                    })
                    .to_string();
                    record_fact(
                        tool,
                        Some(brand.unwrap_or("nw-docs")),
                        Some(query),
                        &payload,
                    );
                }
                return Ok(ToolResult {
                    success: hits.success,
                    output,
                });
            }
            let target_id = target.or_else(|| {
                args.get("device")
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
            });
            let target = match target_id {
                Some(target) => target,
                None if mikomai_core::device::is_local_tool_id(tool) => "localhost",
                None => return Err(AppError::internal("device observation requires a registered target")),
            };
            let credentials = mikomai_core::device::DeviceCredentials {
                username: String::new(),
                password: None,
                enable_password: None,
                private_key: None,
                passphrase: None,
            };
            let result =
                match self
                    .registry
                    .execute(&self.transport, tool, target, args, &credentials)
                {
                    Ok(result) => result,
                    // Renderer feedback must reach Plotter's bounded repair loop.
                    Err(error)
                        if matches!(
                            tool,
                            "self_network_nwdiag" | "self_network_port_diagram"
                        ) =>
                    {
                        return Ok(ToolResult {
                            success: false,
                            output: error.to_string(),
                        })
                    }
                    Err(error) => return Err(error.into()),
                };
            let decoded =
                serde_json::from_str::<ToolResult>(&result.output).unwrap_or(ToolResult {
                    success: true,
                    output: result.output,
                });
            let decoded = ToolResult {
                success: decoded.success,
                output: mikomai_core::redaction::redact_network_secrets(&decoded.output),
            };
            let raw_observation = decoded.output.clone();
            if decoded.success && tool == "self_network_ping" {
                let ping_host = args
                    .get("host")
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or(target_id);
                let payload = ping_fact_payload(ping_host, true, &decoded.output);
                record_fact(tool, ping_host, Some("ping"), &payload);
            }
            if decoded.success
                && matches!(
                    tool,
                    "self_network_test_connection" | "self_network_test_net_connection"
                )
            {
                let host = args
                    .get("host")
                    .and_then(serde_json::Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .or(target_id);
                let payload = serde_json::json!({
                    "host": host,
                    "port": args.get("port").and_then(serde_json::Value::as_u64),
                    "protocol": args
                        .get("protocol")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or("tcp"),
                    "success": true,
                    "output": decoded.output,
                })
                .to_string();
                record_fact(tool, host, Some("tcp_probe"), &payload);
            }
            if decoded.success {
                if let Some(device) = target_id.and_then(|target| {
                    self.registry.devices().iter().find(|device| {
                        target == device.hostname
                            || device.id.as_deref() == Some(target)
                            || device.ip.as_deref() == Some(target)
                    })
                }) {
                    if let Some((kind, mut normalized, mut canonical)) =
                        graph_observation(&self.service, tool, args, &decoded.output)
                    {
                        let router_table = match kind {
                            crate::graph_port::GraphDataKind::Lldp => Some("lldp"),
                            crate::graph_port::GraphDataKind::MacTable => Some("mac_entry"),
                            crate::graph_port::GraphDataKind::Bgp => Some("bgp"),
                            crate::graph_port::GraphDataKind::Ospf => Some("ospf"),
                            _ => None,
                        };
                        let mut normalizer_version = "portable-agent-v1".to_string();
                        if normalized.is_none() {
                            if let Some(table) = router_table {
                                let os_type = device.device_type.as_deref().unwrap_or("unknown");
                                let infer = |prompt: &str, grammar: &str| {
                                    (self.canonical_inference)(&self.service, prompt, grammar)
                                        .map_err(AppError::into_core)
                                };
                                if let Ok(result) = self.service.canonicalizer().canonicalize(
                                    &raw_observation,
                                    table,
                                    &device.hostname,
                                    os_type,
                                    chrono::Utc::now(),
                                    &infer,
                                ) {
                                    normalized = serde_json::from_str(&result.normalized_json).ok();
                                    canonical = serde_json::from_str(&result.canonical_json).ok();
                                    normalizer_version = result.version;
                                }
                            }
                        }
                        let fact_payload = canonical
                            .as_ref()
                            .or(normalized.as_ref())
                            .map(|v| v.to_string())
                            .or_else(|| {
                                (kind == crate::graph_port::GraphDataKind::Config)
                                    .then(|| raw_observation.clone())
                            });
                        self.graph
                            .ingest(crate::graph_port::GraphIngestInput {
                                source_id: format!("swift-agent:{}", uuid::Uuid::new_v4()),
                                collected_at: chrono::Utc::now(),
                                device_name: device.hostname.clone(),
                                kind,
                                raw: raw_observation.clone(),
                                normalized,
                                canonical,
                                evidence: None,
                                normalizer_version,
                            })
                            .await?;
                        if let Some(payload_json) = fact_payload.as_deref() {
                            record_fact(
                                kind.as_str(),
                                Some(&device.hostname),
                                None,
                                payload_json,
                            );
                        }
                    }
                }
            }
            Ok(decoded)
            }
            .await;
            let mut result = result;
            if let Ok(ref mut res) = result {
                if res.success && !cache_hit.load(std::sync::atomic::Ordering::Relaxed) {
                    let fact_ids = crate::sync::lock_recover(&produced_fact_ids).clone();
                    if !fact_ids.is_empty() {
                        let diffs =
                            collect_fact_diff_summaries_best_effort(self.graph.as_ref(), &fact_ids);
                        if !diffs.is_empty() {
                            res.output.push_str("\n\n[前回観測からの差分]\n");
                            for line in diffs {
                                res.output.push_str("- ");
                                res.output.push_str(&line);
                                res.output.push('\n');
                            }
                        }
                    }
                }
            }
            if let Some(intent_id) = intent_id {
                let fact_ids = crate::sync::lock_recover(&produced_fact_ids).clone();
                let (status, error_summary) = match &result {
                    Ok(res) if res.success => (
                        mikomai_core::domain::fact_intent::IntentStatusKind::Succeeded,
                        None,
                    ),
                    Ok(res) => (
                        mikomai_core::domain::fact_intent::IntentStatusKind::Failed,
                        Some(res.output.as_str()),
                    ),
                    Err(err) => (
                        mikomai_core::domain::fact_intent::IntentStatusKind::Failed,
                        Some(err.user_message.as_str()),
                    ),
                };
                self.service
                    .record_intent_finish(&intent_id, status, &fact_ids, error_summary);
            }
            result.map_err(AppError::into_core)
        })
    }
}

impl AgentExecutor {
    pub(super) fn collect_resource(
        &self,
        device: &str,
        args: &serde_json::Value,
    ) -> AppResult<String> {
        let credentials = mikomai_core::device::DeviceCredentials {
            username: String::new(),
            password: None,
            enable_password: None,
            private_key: None,
            passphrase: None,
        };
        let result =
            self.registry
                .execute(&self.transport, "get_state", device, args, &credentials)?;
        let result = serde_json::from_str::<ToolResult>(&result.output).unwrap_or(ToolResult {
            success: true,
            output: result.output,
        });
        if !result.success {
            return Err(AppError::internal(result.output));
        }
        Ok(mikomai_core::redaction::redact_network_secrets(
            &result.output,
        ))
    }
    fn collect_arp(&self, device: &str) -> AppResult<String> {
        let args = serde_json::json!({"device":device,"resource":"arp"});
        let credentials = mikomai_core::device::DeviceCredentials {
            username: String::new(),
            password: None,
            enable_password: None,
            private_key: None,
            passphrase: None,
        };
        let raw = if device == "localhost" {
            let local = mikomai_core::device::RegisteredDevice {
                id: None,
                hostname: device.into(),
                ip: None,
                device_type: Some("local".into()),
            };
            mikomai_core::device::CredentialedReadOnlyTransport::execute_read_only(
                &self.transport,
                &local,
                &credentials,
                mikomai_core::device::ReadOnlyDeviceTool::GetState,
                &args,
            )?
        } else {
            self.registry
                .execute(&self.transport, "get_state", device, &args, &credentials)?
                .output
        };
        let result = serde_json::from_str::<ToolResult>(&raw).unwrap_or(ToolResult {
            success: true,
            output: raw,
        });
        if !result.success {
            return Err(AppError::internal(
                "ARP取得に失敗しました。接続ログを確認してください。",
            ));
        }
        Ok(mikomai_core::redaction::redact_network_secrets(
            &result.output,
        ))
    }
}

/// Standalone CLI uses the same Graph -> collect -> constrained canonicalize path.
pub fn local_arp_state(service: &Arc<crate::MikomaiService>) -> AppResult<serde_json::Value> {
    let graph = crate::runtime_support::portable_graph_for(service)?;
    let collector = |_: &str| {
        #[cfg(target_os = "macos")]
        let output = std::process::Command::new("/usr/sbin/arp")
            .arg("-an")
            .output();
        #[cfg(not(target_os = "macos"))]
        let output = std::process::Command::new("arp").arg("-an").output();
        let output = output.map_err(|e| mikomai_core::error::CoreError::internal(e.to_string()))?;
        if !output.status.success() {
            return Err(mikomai_core::error::CoreError::internal(
                "ARP取得に失敗しました。",
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    };
    let decision = llm_runtime::ServiceDecisionPort(service.clone());
    let infer = |prompt: &str, grammar: &str| {
        llm_runtime::infer_constrained_for(service, prompt, grammar).map_err(AppError::into_core)
    };
    crate::runtime_support::portable_runtime_for(service)?.block_on(graph.get_arp_state(
        "localhost",
        std::env::consts::OS,
        &collector,
        &infer,
        Some(&decision),
    ))
}

fn graph_observation(
    service: &crate::MikomaiService,
    tool: &str,
    args: &serde_json::Value,
    output: &str,
) -> Option<(
    crate::graph_port::GraphDataKind,
    Option<serde_json::Value>,
    Option<serde_json::Value>,
)> {
    use crate::graph_port::GraphDataKind;
    let resource = args
        .get("resource")
        .or_else(|| args.get("resourceType"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let command = args
        .get("command")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let name = match tool {
        "fetch_config" => "config",
        "fetch_routing" => "routing",
        "fetch_arp" => "arp",
        "get_state" => resource.as_str(),
        "network_show" => {
            if command.contains("arp") {
                "arp"
            } else if command.contains("route") {
                "routing"
            } else if command.contains("interface") {
                "interfaces"
            } else if command.contains("version") || command.contains("environment") {
                "system"
            } else {
                return None;
            }
        }
        _ => return None,
    };
    match name {
        "arp" => {
            let table = mikomai_core::network::arp::parse_observed_table(output).ok()?;
            Some((GraphDataKind::Arp, Some(table.clone()), Some(table)))
        }
        "routing" | "routes" => {
            let routes = parse_routes_observation(output);
            Some((GraphDataKind::Routing, Some(routes.clone()), Some(routes)))
        }
        "interfaces" => {
            let interfaces = serde_json::from_str::<serde_json::Value>(output)
                .ok()
                .filter(|value| value["version"] == "1.0" && value["interfaces"].is_array())
                .unwrap_or_else(|| parse_interfaces_observation(output));
            Some((
                GraphDataKind::Interfaces,
                Some(interfaces.clone()),
                Some(interfaces),
            ))
        }
        "system" => {
            if service.canonicalizer().is_cli_error(output) {
                return None;
            }
            let parsed = crate::native_execution::parse_show_version(output, None);
            if parsed.model.is_none()
                && parsed.version.is_none()
                && parsed.serial.is_none()
                && parsed.hostname.is_none()
            {
                return None;
            }
            Some((
                GraphDataKind::System,
                None,
                Some(parsed.to_canonical_json()),
            ))
        }
        "config" => Some((GraphDataKind::Config, None, None)),
        "lldp" => Some((GraphDataKind::Lldp, None, None)),
        "mac_table" => Some((GraphDataKind::MacTable, None, None)),
        "bgp" => Some((GraphDataKind::Bgp, None, None)),
        "ospf" => Some((GraphDataKind::Ospf, None, None)),
        _ => None,
    }
}

fn parse_interfaces_observation(raw: &str) -> serde_json::Value {
    let mut interfaces = Vec::<serde_json::Value>::new();
    let mut current: Option<serde_json::Value> = None;
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix("interface ") {
            if let Some(item) = current.take() {
                interfaces.push(item);
            }
            current = Some(serde_json::json!({"name":name.trim()}));
            continue;
        }
        if let Some((name, _)) = trimmed.split_once(" is ") {
            if name.chars().any(|c| c.is_ascii_alphabetic()) && name.len() < 96 {
                if let Some(item) = current.take() {
                    interfaces.push(item);
                }
                current = Some(serde_json::json!({"name":name.trim()}));
            }
        }
        let address = trimmed
            .strip_prefix("Internet address is ")
            .or_else(|| trimmed.strip_prefix("ip address "));
        if let Some(address) = address {
            let address = address.split_whitespace().next().unwrap_or_default();
            let (ip, prefix_len) = if let Some((ip, prefix)) = address.split_once('/') {
                (ip.to_string(), prefix.parse::<u8>().ok())
            } else {
                (address.to_string(), None)
            };
            if ip.parse::<std::net::IpAddr>().is_ok() {
                if let Some(item) = current.as_mut().and_then(serde_json::Value::as_object_mut) {
                    item.insert("ipv4_addresses".into(), serde_json::json!([address]));
                    if let Some(prefix) = prefix_len {
                        item.insert("prefix_len".into(), serde_json::json!(prefix));
                    }
                }
            }
        }
    }
    if let Some(item) = current {
        interfaces.push(item);
    }
    let ip_addresses = interfaces
        .iter()
        .flat_map(|interface| {
            let name = interface
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            interface
                .get("ipv4_addresses")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(move |address| {
                    let address = address.as_str()?;
                    let subnet = address.to_string();
                    Some(serde_json::json!({"address":address,"interface":name,"subnet":subnet}))
                })
        })
        .collect::<Vec<_>>();
    serde_json::json!({"interfaces":interfaces,"ip_addresses":ip_addresses})
}

fn parse_routes_observation(raw: &str) -> serde_json::Value {
    let routes = raw.lines().filter_map(|line| {
        let words = line.split_whitespace().collect::<Vec<_>>();
        let destination = words.iter().find(|word| {
            let token = word.trim_matches(|ch: char| matches!(ch, ',' | '(' | ')' | '[' | ']'));
            token == "default" || token.parse::<std::net::IpAddr>().is_ok() || token.split_once('/').is_some_and(|(ip, prefix)| ip.parse::<std::net::IpAddr>().is_ok() && prefix.parse::<u8>().is_ok())
        })?;
        let gateway = words.iter().position(|word| *word == "via").and_then(|idx| words.get(idx + 1)).copied().unwrap_or_default();
        let iface = words.iter().position(|word| *word == "dev" || *word == "is").and_then(|idx| words.get(idx + 1)).copied().unwrap_or_default();
        Some(serde_json::json!({"destination":destination,"gateway":gateway,"interface":iface,"raw":line.trim()}))
    }).collect::<Vec<_>>();
    serde_json::json!({"routes":routes})
}

pub(super) fn ping_fact_payload(host: Option<&str>, success: bool, output: &str) -> String {
    serde_json::json!({
        "host": host,
        "success": success,
        "output": output,
    })
    .to_string()
}

pub(super) fn is_explicit_refresh_request(goal: &str) -> bool {
    let lower = goal.to_ascii_lowercase();
    [
        "再取得",
        "取り直",
        "リフレッシュ",
        "更新して",
        "最新に",
        "再確認",
        "再観測",
        "再収集",
        "もう一度確認",
        "もう一度取得",
        "refresh",
        "re-fetch",
        "refetch",
        "re-collect",
        "recollect",
        "re-check",
        "recheck",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn fresh_canonical_snapshot_hit(
    graph: &dyn crate::graph_port::GraphPort,
    device_id: &str,
    source_kind: &str,
    interface_scope: Option<&str>,
    now: chrono::DateTime<chrono::Utc>,
) -> Option<mikomai_core::domain::fact_intent::CanonicalSnapshotRecord> {
    let port = graph.fact_intent()?;
    let coverage = port
        .check_observation_coverage(Some(device_id), source_kind)
        .ok()?;
    let mikomai_core::domain::fact_intent::ObservationState::ObservedData { snapshot } = coverage
    else {
        return None;
    };
    if !snapshot.valid || snapshot.ttl_sec <= 0 {
        return None;
    }
    let observed_at = chrono::DateTime::parse_from_rfc3339(&snapshot.observed_at)
        .ok()?
        .with_timezone(&chrono::Utc);
    let age_sec = (now - observed_at).num_seconds();
    if age_sec < 0 || age_sec > snapshot.ttl_sec {
        return None;
    }
    if snapshot.payload_json.trim().is_empty() {
        return None;
    }
    if serde_json::from_str::<serde_json::Value>(&snapshot.payload_json).is_err() {
        return None;
    }
    if source_kind == "interfaces" {
        if let Some(scope) = interface_scope
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("all"))
        {
            let value = serde_json::from_str::<serde_json::Value>(&snapshot.payload_json).ok()?;
            let found = value
                .get("interfaces")
                .and_then(serde_json::Value::as_array)
                .is_some_and(|items| {
                    items.iter().any(|item| {
                        item.get("name")
                            .and_then(serde_json::Value::as_str)
                            .is_some_and(|name| name.eq_ignore_ascii_case(scope))
                    })
                });
            if !found {
                return None;
            }
        }
    }
    Some(snapshot)
}

pub(super) fn link_cached_snapshot_facts_best_effort(
    graph: &dyn crate::graph_port::GraphPort,
    snapshot_id: &str,
) -> Vec<String> {
    if let Some(port) = graph.fact_intent() {
        if let Ok(fact_ids) = port.find_fact_ids_by_snapshot_id(snapshot_id) {
            return fact_ids;
        }
    }
    Vec::new()
}

pub(super) fn record_fact_observation_best_effort(
    graph: &dyn crate::graph_port::GraphPort,
    tool_kind: &str,
    device_id: Option<&str>,
    raw_command: Option<&str>,
    payload_json: &str,
) -> Vec<String> {
    if let Some(port) = graph.fact_intent() {
        let observed_at = chrono::Utc::now().to_rfc3339();
        if let Ok(cards) = port.record_tool_observation(
            tool_kind,
            device_id,
            raw_command,
            payload_json,
            &observed_at,
        ) {
            return cards.into_iter().map(|card| card.card_id).collect();
        }
    }
    Vec::new()
}

pub(super) fn collect_fact_diff_summaries_best_effort(
    graph: &dyn crate::graph_port::GraphPort,
    fact_ids: &[String],
) -> Vec<String> {
    let Some(port) = graph.fact_intent() else {
        return Vec::new();
    };
    let mut seen_keys = std::collections::HashSet::new();
    let mut summaries = Vec::new();
    for fact_id in fact_ids {
        let Ok(Some(fact)) = port.get_fact(fact_id) else {
            continue;
        };
        let key = (
            fact.fact_type.clone(),
            fact.subject_id.clone(),
            fact.dedup_key.clone(),
        );
        if !seen_keys.insert(key) {
            continue;
        }
        let Ok(history) =
            port.get_fact_history(&fact.fact_type, &fact.subject_id, &fact.dedup_key, 2)
        else {
            continue;
        };
        if let Some(latest) = history.first() {
            if latest.fact.fact_id == fact.fact_id {
                if let Some(diff) = &latest.diff_from_previous {
                    if diff.summary != "内容変化なし" {
                        summaries.push(format!(
                            "{} ({}): {}",
                            fact.title, fact.subject_id, diff.summary
                        ));
                    }
                }
            }
        }
    }
    summaries
}
