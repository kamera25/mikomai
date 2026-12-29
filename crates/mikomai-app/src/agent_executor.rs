//! Agent tool execution and canonical network observations.
use crate::error::{AppError, AppResult};
use crate::operations::operation_plans_for;
use crate::runtime_support::{portable_graph, portable_runtime, rag_ingested_paths};
use crate::{debug_trace, llm_runtime};
use mikomai_adapters::device::CredentialedReadOnlyTransport;
use mikomai_core::port::{PortFuture, ToolExecutorPort, ToolResult};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub(super) struct AgentExecutor {
    pub(super) service: Arc<crate::MikomaiService>,
    pub(super) registry: mikomai_adapters::device::ReadOnlyToolRegistry,
    pub(super) transport: Arc<dyn CredentialedReadOnlyTransport>,
    pub(super) graph: mikomai_adapters::graph::PortableGraph,
    pub(super) rag: mikomai_adapters::rag::PortableRag,
    pub(super) rag_sources: Vec<PathBuf>,
    pub(super) canonical_inference: fn(&crate::MikomaiService, &str, &str) -> AppResult<String>,
    pub(super) decision_port: Option<Arc<dyn mikomai_core::nev::DecisionPort + Send + Sync>>,
}

impl ToolExecutorPort for AgentExecutor {
    fn execute<'a>(
        &'a self,
        _task_id: uuid::Uuid,
        tool: &'a str,
        target: Option<&'a str>,
        args: &'a serde_json::Value,
    ) -> PortFuture<'a, ToolResult> {
        Box::pin(async move {
            let result: AppResult<ToolResult> = async {
            if self
                .service
                .llama
                .cancellation_flag()
                .load(Ordering::Relaxed)
            {
                return Err(AppError::internal("生成を停止しました。"));
            }
            if matches!(tool, "query_state" | "diff_state") {
                let mut args = args.clone();
                if args.get("device").is_none() {
                    if let Some(target) = target {
                        args["device"] = serde_json::json!(target);
                    }
                }
                return Ok(
                    match mikomai_adapters::state::execute(&self.graph, tool, &args).await {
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
                let state = mikomai_adapters::arp_state::GraphArpState {
                    graph: &self.graph,
                    collect: &collector,
                    infer: &infer,
                    os_type,
                    decision: self.decision_port.as_deref(),
                    policy: mikomai_core::nev::NevPolicy::from_env(),
                };
                return Ok(
                    match mikomai_core::network::arp_state::get_state(&state, device).await {
                        Ok(table) => ToolResult {
                            success: true,
                            output: table.to_string(),
                        },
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
                let collector = |name: &str| self.collect_resource(name, args).map_err(AppError::into_core);
                let state = mikomai_adapters::interface_state::GraphInterfaceState {
                    graph: &self.graph,
                    collect: &collector,
                    infer: &|prompt, grammar| {
                        (self.canonical_inference)(&self.service, prompt, grammar).map_err(AppError::into_core)
                    },
                    os_type,
                };
                return Ok(
                    match mikomai_core::network::interface_state::get_state(
                        &state,
                        &device.hostname,
                        args["interface"].as_str().unwrap_or("all"),
                        args["refresh"].as_bool().unwrap_or(false),
                    )
                    .await
                    {
                        Ok(table) => {
                            debug_trace::emit(
                                "interface_graph_state",
                                serde_json::json!({"device":device.hostname,"scope":args["interface"],"canonical":table}),
                            );
                            ToolResult {
                                success: true,
                                output: table.to_string(),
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
                if let Some(resource) = args["resource"].as_str().filter(|resource| {
                    mikomai_adapters::router_schema::resource_schema(resource).is_ok()
                }) {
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
                        let collector =
                            |name: &str, _resource: &str| self.collect_resource(name, args).map_err(AppError::into_adapter);
                        let state = mikomai_adapters::router_state::GraphRouterState {
                            graph: &self.graph,
                            collect: &collector,
                            infer: &|prompt, grammar| {
                                (self.canonical_inference)(&self.service, prompt, grammar).map_err(AppError::into_adapter)
                            },
                            os_type: device.device_type.as_deref().unwrap_or("unknown"),
                        };
                        debug_trace::emit(
                            "router_state_request",
                            serde_json::json!({"device":device.hostname,"resource":resource}),
                        );
                        return Ok(
                            match state
                                .get_state(
                                    &device.hostname,
                                    resource,
                                    args["refresh"].as_bool().unwrap_or(false),
                                )
                                .await
                            {
                                Ok(table) => {
                                    debug_trace::emit(
                                        "router_graph_state",
                                        serde_json::json!({"device":device.hostname,"resource":resource,"canonical":table}),
                                    );
                                    ToolResult {
                                        success: true,
                                        output: table.to_string(),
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
                let schema = args
                    .get("schema")
                    .or_else(|| args.get("nwdiag"))
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| AppError::invalid_input("nwdiag schema is required"))?;
                if let Err(error) = mikomai_core::nwdiag::validate_nwdiag_schema(schema) {
                    return Ok(ToolResult {
                        success: false,
                        output: error.to_llm_feedback_string(),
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
                return Ok(mikomai_adapters::graph::require_host_registered());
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
                use mikomai_adapters::graph::GraphQuery;
                let query = GraphQuery {
                    query: args
                        .get("query")
                        .or_else(|| args.get("userMessage"))
                        .or_else(|| args.get("user_message"))
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    device_name: args
                        .get("deviceName")
                        .or_else(|| args.get("device_name"))
                        .or_else(|| args.get("device"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string),
                    ip_address: args
                        .get("ipAddress")
                        .or_else(|| args.get("ip_address"))
                        .or_else(|| args.get("ip"))
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string),
                    vlan: args
                        .get("vlan")
                        .and_then(serde_json::Value::as_u64)
                        .and_then(|value| u32::try_from(value).ok()),
                    acl: args
                        .get("acl")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string),
                };
                let output = portable_runtime()?.block_on(self.graph.query_network(query))?;
                return Ok(ToolResult {
                    success: true,
                    output: serde_json::to_string(&output).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if tool == "get_subgraph" {
                let request = serde_json::from_value(args.clone())
                    .map_err(|e| AppError::internal(format!("Invalid get_subgraph arguments: {e}")))?;
                let output = portable_runtime()?.block_on(self.graph.get_subgraph(request))?;
                return Ok(ToolResult {
                    success: true,
                    output: serde_json::to_string(&output).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if tool == "graph_neighbors" {
                let request: mikomai_adapters::graph::NeighborsRequest =
                    serde_json::from_value(args.clone()).map_err(|e| {
                        AppError::invalid_input(format!("Invalid graph_neighbors arguments: {e}"))
                    })?;
                let output = portable_runtime()?.block_on(self.graph.graph_neighbors(request))?;
                return Ok(ToolResult {
                    success: true,
                    output: serde_json::to_string(&output).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if tool == "graph_path" {
                let request: mikomai_adapters::graph::PathRequest =
                    serde_json::from_value(args.clone()).map_err(|e| {
                        AppError::invalid_input(format!("Invalid graph_path arguments: {e}"))
                    })?;
                let output = portable_runtime()?.block_on(self.graph.graph_path(request))?;
                return Ok(ToolResult {
                    success: true,
                    output: serde_json::to_string(&output).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if tool == "graph_impact" {
                let request: mikomai_adapters::graph::ImpactRequest =
                    serde_json::from_value(args.clone()).map_err(|e| {
                        AppError::invalid_input(format!("Invalid graph_impact arguments: {e}"))
                    })?;
                let output = portable_runtime()?.block_on(self.graph.graph_impact(request))?;
                return Ok(ToolResult {
                    success: true,
                    output: serde_json::to_string(&output).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if tool == "locate_endpoint" {
                let request: mikomai_adapters::graph::LocateEndpointRequest =
                    serde_json::from_value(args.clone()).map_err(|e| {
                        AppError::invalid_input(format!("Invalid locate_endpoint arguments: {e}"))
                    })?;
                let output = portable_runtime()?.block_on(self.graph.locate_endpoint(request))?;
                return Ok(ToolResult {
                    success: true,
                    output: serde_json::to_string(&output).map_err(|e| AppError::internal(e.to_string()))?,
                });
            }
            if matches!(
                tool,
                "find_ip_by_mac" | "find_mac_by_ip" | "find_interface_by_mac"
            ) {
                use mikomai_adapters::graph::EndpointLookup;
                let lookup = match tool {
                    "find_ip_by_mac" => EndpointLookup::IpByMac,
                    "find_mac_by_ip" => EndpointLookup::MacByIp,
                    _ => EndpointLookup::InterfaceByMac,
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
                let output = portable_runtime()?
                    .block_on(self.graph.find_endpoint(lookup, value, device))?;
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
                let output = mikomai_adapters::doc_ingest::inspect_openconfig_tree_json(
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
                    let should_ingest = rag_ingested_paths()
                        .lock()
                        .map_err(|_| AppError::internal("RAG index state is unavailable"))?
                        .insert(source.clone());
                    if should_ingest {
                        if let Err(error) = self.rag.ingest_path(source).await {
                            rag_ingested_paths()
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
                None if mikomai_adapters::device::is_local_tool_id(tool) => "localhost",
                None => return Err(AppError::internal("device observation requires a registered target")),
            };
            let credentials = mikomai_adapters::device::DeviceCredentials {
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
            if decoded.success {
                if let Some(device) = target_id.and_then(|target| {
                    self.registry.devices().iter().find(|device| {
                        target == device.hostname
                            || device.id.as_deref() == Some(target)
                            || device.ip.as_deref() == Some(target)
                    })
                }) {
                    if let Some((kind, mut normalized, mut canonical)) =
                        graph_observation(tool, args, &decoded.output)
                    {
                        let router_table = match kind {
                            mikomai_adapters::graph::GraphDataKind::Lldp => Some("lldp"),
                            mikomai_adapters::graph::GraphDataKind::MacTable => Some("mac_entry"),
                            mikomai_adapters::graph::GraphDataKind::Bgp => Some("bgp"),
                            mikomai_adapters::graph::GraphDataKind::Ospf => Some("ospf"),
                            _ => None,
                        };
                        let mut normalizer_version = "portable-agent-v1".to_string();
                        if normalized.is_none() {
                            if let Some(table) = router_table {
                                let os_type = device.device_type.as_deref().unwrap_or("unknown");
                                let infer = |prompt: &str, grammar: &str| {
                                    (self.canonical_inference)(&self.service, prompt, grammar)
                                        .map_err(AppError::into_adapter)
                                };
                                if let Ok(result) =
                                    mikomai_adapters::router_canonicalization::canonicalize(
                                        &raw_observation,
                                        table,
                                        &device.hostname,
                                        os_type,
                                        chrono::Utc::now(),
                                        infer,
                                    )
                                {
                                    normalized = Some(result.normalized);
                                    canonical = Some(result.canonical);
                                    normalizer_version =
                                        mikomai_adapters::router_canonicalization::VERSION.into();
                                }
                            }
                        }
                        self.graph
                            .ingest(mikomai_adapters::graph::GraphIngestInput {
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
                    }
                }
            }
            Ok(decoded)
            }
            .await;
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
        let credentials = mikomai_adapters::device::DeviceCredentials {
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
        let credentials = mikomai_adapters::device::DeviceCredentials {
            username: String::new(),
            password: None,
            enable_password: None,
            private_key: None,
            passphrase: None,
        };
        let raw = if device == "localhost" {
            let local = mikomai_adapters::device::RegisteredDevice {
                id: None,
                hostname: device.into(),
                ip: None,
                device_type: Some("local".into()),
            };
            mikomai_adapters::device::CredentialedReadOnlyTransport::execute_read_only(
                &self.transport,
                &local,
                &credentials,
                mikomai_adapters::device::ReadOnlyDeviceTool::GetState,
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
pub fn local_arp_state() -> AppResult<serde_json::Value> {
    let graph = portable_graph()?;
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
    let service = crate::api::current_engine().service.clone();
    let decision = llm_runtime::ServiceDecisionPort(service.clone());
    let state = mikomai_adapters::arp_state::GraphArpState {
        graph: &graph,
        collect: &collector,
        infer: &|prompt: &str, grammar: &str| {
            llm_runtime::infer_constrained_for(&service, prompt, grammar)
                .map_err(AppError::into_core)
        },
        os_type: std::env::consts::OS,
        decision: Some(&decision),
        policy: mikomai_core::nev::NevPolicy::from_env(),
    };
    portable_runtime()?
        .block_on(mikomai_core::network::arp_state::get_state(
            &state,
            "localhost",
        ))
        .map_err(AppError::from)
}

fn graph_observation(
    tool: &str,
    args: &serde_json::Value,
    output: &str,
) -> Option<(
    mikomai_adapters::graph::GraphDataKind,
    Option<serde_json::Value>,
    Option<serde_json::Value>,
)> {
    use mikomai_adapters::graph::GraphDataKind;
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
            if mikomai_adapters::router_canonicalization::is_cli_error(output) {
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
            Some((GraphDataKind::System, None, Some(parsed.to_canonical_json())))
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
