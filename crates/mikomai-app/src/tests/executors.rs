use super::*;
use mikomai_core::{port::PlanDecision, TaskSnapshot};
use std::sync::{Arc, Mutex};

#[test]
fn named_yamaha_manual_query_executes_filtered_rag_without_device_io() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use mikomai_core::port::ToolExecutorPort;
        struct FixedEmbedding;
        impl mikomai_adapters::rag::RagEmbedder for FixedEmbedding {
            fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, String> {
                Ok(inputs
                    .iter()
                    .map(|_| {
                        let mut vector =
                            vec![0.0; mikomai_adapters::embedding_gemma2::EMBEDDING_DIMENSION];
                        vector[0] = 1.0;
                        vector
                    })
                    .collect())
            }
        }
        let no_device_io: Arc<dyn CredentialedReadOnlyTransport> =
            Arc::new(FnTransport::new(|_, _, _| {
                Err(crate::error::AppError::internal("device I/O forbidden"))
            }));
        test_engine
            .service
            .llama
            .cancellation_flag()
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("mikomai-yamaha-manual-{}", uuid::Uuid::new_v4()));
        let runtime = crate::runtime_support::portable_runtime_for(&test_engine.service).unwrap();
        let graph = runtime
            .block_on(mikomai_adapters::graph::PortableGraph::initialize_at(&root))
            .unwrap();
        let registry = mikomai_adapters::device::ReadOnlyToolRegistry::from_json(
            r#"[{"hostname":"NakaokuGW","ip":"192.168.50.1","deviceType":"yamaha"}]"#,
        )
        .unwrap();
        let rag = std::sync::Arc::new(mikomai_adapters::rag::PortableRag::new(
            graph.clone(),
            std::sync::Arc::new(FixedEmbedding),
        ));
        let docs = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../nw-docs");
        runtime
            .block_on(rag.ingest_path(&docs.join("yamaha")))
            .unwrap();
        runtime
            .block_on(rag.ingest_path(&docs.join("cisco")))
            .unwrap();
        let (target, args) = mikomai_core::agent::registered_manual_query(
            "NakaokuGW で設定変更する方法を教えて",
            registry.devices(),
        )
        .unwrap();
        let executor = crate::agent_executor::AgentExecutor {
            service: test_engine.service.clone(),
            registry,
            transport: no_device_io,
            graph: crate::test_adapters::wrap_graph(graph),
            rag,
            rag_sources: vec![],
            canonical_inference: |_, _, _| unreachable!(),
            decision_port: None,
            allow_refresh: true,
        };
        let result = runtime
            .block_on(executor.execute(uuid::Uuid::new_v4(), "query_rag", Some(&target), &args))
            .unwrap();
        assert!(result.success);
        assert!(result.output.contains("show config"), "{}", result.output);
        assert!(result.output.contains("2-02_show_config.md"));
        assert!(!result.output.contains("configure terminal"));
        assert!(!result.output.contains("/cisco/"));
        assert_eq!(
            crate::chat::infer_rag_brand("Yamaha RTX1300 設定方法"),
            Some("yamaha")
        );
        drop(executor);
        // Remove isolated temporary directory after test completion.
        let _ = std::fs::remove_dir_all(root);
    })
}

#[test]
fn plotter_validation_and_renderer_errors_remain_observations_for_repair() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use mikomai_core::port::ToolExecutorPort;
        use std::sync::atomic::{AtomicUsize, Ordering};
        test_engine
            .service
            .llama
            .cancellation_flag()
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("mikomai-plotter-errors-{}", uuid::Uuid::new_v4()));
        let runtime = crate::runtime_support::portable_runtime_for(&test_engine.service).unwrap();
        let graph = runtime
            .block_on(mikomai_adapters::graph::PortableGraph::initialize_at(&root))
            .unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let recorded_calls = calls.clone();
        let transport: Arc<dyn CredentialedReadOnlyTransport> =
            Arc::new(FnTransport::new(move |_, _, _| {
                recorded_calls.fetch_add(1, Ordering::SeqCst);
                Err(crate::error::AppError::internal("nwdiag syntax error"))
            }));
        let executor = crate::agent_executor::AgentExecutor {
            service: test_engine.service.clone(),
            registry: mikomai_adapters::device::ReadOnlyToolRegistry::new(vec![]).unwrap(),
            transport,
            rag: std::sync::Arc::new(mikomai_adapters::rag::PortableRag::new(
                graph.clone(),
                std::sync::Arc::new(mikomai_adapters::embedding_gemma2::EmbeddingGemma2::new()),
            )),
            graph: crate::test_adapters::wrap_graph(graph),
            rag_sources: vec![],
            canonical_inference: |_, _, _| unreachable!(),
            decision_port: None,
            allow_refresh: true,
        };
        let invalid = serde_json::json!({"schema":"invalid"});
        let result = runtime
            .block_on(executor.execute(uuid::Uuid::new_v4(), "self_network_nwdiag", None, &invalid))
            .unwrap();
        assert!(!result.success);
        assert!(result.output.contains("validation failed"));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        let valid = serde_json::json!({"schema":"nwdiag {\n network lan {\n router;\n }\n}"});
        let result = runtime
            .block_on(executor.execute(uuid::Uuid::new_v4(), "self_network_nwdiag", None, &valid))
            .unwrap();
        assert!(!result.success);
        assert!(result.output.contains("syntax error"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        drop(executor);
        let _ = std::fs::remove_dir_all(root);
    })
}

#[test]
fn stored_state_executor_uses_no_transport_or_inference() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    use mikomai_core::port::ToolExecutorPort;
    test_engine
        .service
        .llama
        .cancellation_flag()
        .store(false, std::sync::atomic::Ordering::Relaxed);
    let forbidden: Arc<dyn CredentialedReadOnlyTransport> =
        Arc::new(FnTransport::new(|_, _, _| panic!("transport forbidden")));
    let root =
        std::env::temp_dir().join(format!("mikomai-state-executor-{}", uuid::Uuid::new_v4()));
    let runtime = crate::runtime_support::portable_runtime_for(&test_engine.service).unwrap();
    let graph = runtime
        .block_on(mikomai_adapters::graph::PortableGraph::initialize_at(&root))
        .unwrap();
    runtime.block_on(graph.ingest(mikomai_adapters::graph::GraphIngestInput {
        source_id:"get_state.interfaces:all".into(),device_name:"R1".into(),kind:mikomai_adapters::graph::GraphDataKind::Interfaces,
        collected_at:chrono::Utc::now(),raw:"fixture".into(),normalized:None,evidence:None,normalizer_version:"interface-constrained-index-v1".into(),
        canonical:Some(serde_json::json!({"version":"1.0","metadata":{"source_device":"R1","generated_at":"2026-10-08T00:00:00Z","os_type":"fixture"},"interfaces":[{"name":"eth1","status":"up","ipv4_addresses":[],"prefix_len":null}]})),
    })).unwrap();
    let executor = crate::agent_executor::AgentExecutor {
        service: test_engine.service.clone(),
        registry: mikomai_adapters::device::ReadOnlyToolRegistry::default(),
        transport: forbidden,
        rag: std::sync::Arc::new(mikomai_adapters::rag::PortableRag::new(
            graph.clone(),
            std::sync::Arc::new(mikomai_adapters::embedding_gemma2::EmbeddingGemma2::new()),
        )),
        graph: crate::test_adapters::wrap_graph(graph),
        rag_sources: vec![],
        canonical_inference: |_, _, _| panic!("inference forbidden"),
        decision_port: None,
        allow_refresh: true,
    };
    let args =
        serde_json::json!({"snapshot_id":"latest","resource":"interfaces","fields":["status"]});
    let result = runtime
        .block_on(executor.execute(uuid::Uuid::new_v4(), "query_state", Some("R1"), &args))
        .unwrap();
    assert!(result.success);
    let result: serde_json::Value = serde_json::from_str(&result.output).unwrap();
    assert_eq!(result["results"], serde_json::json!([{"status":"up"}]));
    let diff = serde_json::json!({"before":"latest","after":"latest","resource":"interfaces"});
    let result = runtime
        .block_on(executor.execute(uuid::Uuid::new_v4(), "diff_state", Some("R1"), &diff))
        .unwrap();
    assert!(result.success);
    let bad = serde_json::json!({"snapshot_id":"missing","resource":"interfaces"});
    assert!(
        !runtime
            .block_on(executor.execute(uuid::Uuid::new_v4(), "query_state", Some("R1"), &bad))
            .unwrap()
            .success
    );

        })
}

#[test]
fn interface_executor_canonicalizes_with_llm_and_reads_saved_graph_state() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    use mikomai_core::port::ToolExecutorPort;
    test_engine
        .service
        .llama
        .cancellation_flag()
        .store(false, std::sync::atomic::Ordering::Relaxed);
    let read_lan: Arc<dyn CredentialedReadOnlyTransport> =
        Arc::new(FnTransport::new(|target, tool, args| {
            assert_eq!(tool, ReadOnlyDeviceTool::GetState);
            assert_eq!(target.hostname, "gw");
            assert_eq!(args["interface"], "lan1");
            Ok(serde_json::json!({
                "success": true,
                "output": "LAN1\nPORT1: 1000BASE-T Full Duplex\nPORT2: Link down",
            })
            .to_string())
        }));
    let root = std::env::temp_dir().join(format!("mikomai-interface-{}", uuid::Uuid::new_v4()));
    let runtime = crate::runtime_support::portable_runtime_for(&test_engine.service).unwrap();
    let graph = runtime
        .block_on(mikomai_adapters::graph::PortableGraph::initialize_at(&root))
        .unwrap();
    let mut executor = crate::agent_executor::AgentExecutor {
        service: test_engine.service.clone(),
        registry: mikomai_adapters::device::ReadOnlyToolRegistry::from_json(
            r#"[{"hostname":"gw","deviceType":"yamaha"}]"#,
        )
        .unwrap(),
        transport: read_lan,
        rag: std::sync::Arc::new(mikomai_adapters::rag::PortableRag::new(
            graph.clone(),
            std::sync::Arc::new(mikomai_adapters::embedding_gemma2::EmbeddingGemma2::new()),
        )),
        graph: crate::test_adapters::wrap_graph(graph.clone()),
        rag_sources: vec![],
        decision_port: None,
        allow_refresh: true,
        canonical_inference: |_, prompt, grammar| {
            assert!(prompt.contains("PORT1") && grammar.contains("name ::="));
            Ok(r#"{"entries":[{"line_idx":0,"name_idx":0,"status":"up","ip_idxs":[],"prefix_len":null,"speed_idx":0,"duplex":"full"}]}"#.into())
        },
    };
    let args = serde_json::json!({"device":"gw","resource":"interfaces","interface":"lan1"});
    let result = runtime
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("gw"), &args))
        .unwrap();
    assert!(result.success, "{}", result.output);
    let value: serde_json::Value = serde_json::from_str(&result.output).unwrap();
    assert_eq!(value["interfaces"][0]["status"], "up");
    assert_eq!(value["interfaces"][0]["speed"], "1000BASE-T");
    assert_eq!(value["interfaces"][0]["duplex"], "full");
    let saved = runtime
        .block_on(graph.latest_interface_observation("gw", "lan1"))
        .unwrap()
        .unwrap();
    let saved_canonical = saved.canonical.unwrap();
    assert_eq!(saved_canonical["interfaces"][0]["status"], "up");
    assert_eq!(saved_canonical["interfaces"][0]["speed"], "1000BASE-T");
    assert_eq!(saved_canonical["interfaces"][0]["duplex"], "full");
    let subgraph = runtime
        .block_on(
            graph.get_subgraph(mikomai_adapters::graph::SubgraphRequest {
                roots: vec!["gw".into()],
                depth: 1,
                relations: vec![mikomai_adapters::graph::SubgraphRelation::Interface],
            }),
        )
        .unwrap();
    assert!(!subgraph.edges.is_empty());
    assert!(subgraph
        .nodes
        .iter()
        .any(|node| node["record"]["data"]["status"] == "up"));
    executor.canonical_inference = |_, _, _| panic!("fresh graph state must not infer again");
    let cached = runtime
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("gw"), &args))
        .unwrap();
    assert_eq!(cached.output, result.output);
    executor.canonical_inference = |_, _, _| Err(crate::error::AppError::invalid_state("model unavailable"));
    let mut refresh = args.clone();
    refresh["refresh"] = true.into();
    let failed = runtime
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("gw"), &refresh))
        .unwrap();
    assert!(!failed.success && failed.output.contains("model unavailable"));
    let latest = runtime
        .block_on(graph.latest_interface_observation("gw", "lan1"))
        .unwrap()
        .unwrap();
    assert!(
        latest.canonical.is_none(),
        "failed refresh must not reuse older canonical state"
    );
    // RocksDB background shutdown is asynchronous; keep its temporary
    // directory intact until the process has finished closing the store.

        })
}

#[test]
fn router_state_executor_canonicalizes_registered_target_and_reuses_graph() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    use mikomai_core::port::ToolExecutorPort;
    use std::sync::atomic::{AtomicUsize, Ordering};
    test_engine
        .service
        .llama
        .cancellation_flag()
        .store(false, std::sync::atomic::Ordering::Relaxed);
    let calls = Arc::new(AtomicUsize::new(0));
    let recorded_calls = calls.clone();
    let read_dns: Arc<dyn CredentialedReadOnlyTransport> =
        Arc::new(FnTransport::new(move |target, tool, args| {
            recorded_calls.fetch_add(1, Ordering::SeqCst);
            assert_eq!(tool, ReadOnlyDeviceTool::GetState);
            assert_eq!(target.hostname, "gw");
            assert_eq!(args["resource"], "dns_server");
            Ok(serde_json::json!({
                "success": true,
                "output": "DNS resolver 192.0.2.53",
            })
            .to_string())
        }));
    let root = std::env::temp_dir().join(format!("mikomai-router-ffi-{}", uuid::Uuid::new_v4()));
    let runtime = crate::runtime_support::portable_runtime_for(&test_engine.service).unwrap();
    let graph = runtime
        .block_on(mikomai_adapters::graph::PortableGraph::initialize_at(&root))
        .unwrap();
    let mut executor = crate::agent_executor::AgentExecutor {
        service: test_engine.service.clone(),
        registry: mikomai_adapters::device::ReadOnlyToolRegistry::from_json(
            r#"[{"id":"router-id","hostname":"gw","deviceType":"cisco"}]"#,
        )
        .unwrap(),
        transport: read_dns,
        rag: std::sync::Arc::new(mikomai_adapters::rag::PortableRag::new(
            graph.clone(),
            std::sync::Arc::new(mikomai_adapters::embedding_gemma2::EmbeddingGemma2::new()),
        )),
        graph: crate::test_adapters::wrap_graph(graph.clone()),
        rag_sources: vec![],
        decision_port: None,
        allow_refresh: true,
        canonical_inference: |_, prompt, grammar| {
            assert!(prompt.contains("dns_server") && grammar.contains("field0 ::="));
            let candidates: Vec<serde_json::Value> = serde_json::from_str(
                prompt
                    .split("Candidates: ")
                    .nth(1)
                    .unwrap()
                    .split("\nRaw:")
                    .next()
                    .unwrap(),
            )
            .unwrap();
            let address = candidates
                .iter()
                .position(|c| c["value"] == "192.0.2.53")
                .unwrap();
            Ok(serde_json::json!({"complete":true,"empty_line":null,"entries":[{"start_line":1,"end_line":1,"address":address,"port":null,"source_address":null,"vrf":null}]}).to_string())
        },
    };
    let args = serde_json::json!({"device":"router-id","resource":"dns_server"});
    let result = runtime
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("router-id"), &args))
        .unwrap();
    assert!(result.success, "{}", result.output);
    let table: serde_json::Value = serde_json::from_str(&result.output).unwrap();
    assert_eq!(table["dns_server"][0]["address"], "192.0.2.53");
    assert_eq!(table["metadata"]["source_device"], "gw");
    assert!(!result.output.contains("DNS resolver"));
    assert_eq!(
        runtime
            .block_on(graph.router_facts("dns_server", "gw"))
            .unwrap()[0]["address"],
        "192.0.2.53"
    );
    executor.canonical_inference = |_, _, _| panic!("cached state must not infer");
    let cached = runtime
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("router-id"), &args))
        .unwrap();
    assert_eq!(cached.output, result.output);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    executor.canonical_inference = |_, _, _| Err(crate::error::AppError::invalid_state("model unavailable"));
    let mut refresh = args.clone();
    refresh["refresh"] = true.into();
    let failed = runtime
        .block_on(executor.execute(
            uuid::Uuid::new_v4(),
            "get_state",
            Some("router-id"),
            &refresh,
        ))
        .unwrap();
    assert!(!failed.success);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(runtime
        .block_on(graph.latest_router_observation("gw", "dns_server"))
        .unwrap()
        .unwrap()
        .canonical
        .is_none());

        })
}

#[test]
fn arp_executor_hides_raw_canonicalizes_and_reuses_graph() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    use mikomai_core::port::ToolExecutorPort;
    use std::sync::Arc;
    test_engine.service.llama.reset_cancellation();
    let root = std::env::temp_dir().join(format!("mikomai-arp-executor-{}", uuid::Uuid::new_v4()));
    let graph = crate::runtime_support::portable_runtime_for(&test_engine.service)
        .unwrap()
        .block_on(mikomai_adapters::graph::PortableGraph::initialize_at(&root))
        .unwrap();
    let registry = mikomai_adapters::device::ReadOnlyToolRegistry::new(vec![
        mikomai_adapters::device::RegisteredDevice {
            id: Some("id-router".into()),
            hostname: "router".into(),
            ip: Some("192.0.2.1".into()),
            device_type: Some("unknown".into()),
        },
    ])
    .unwrap();
    let calls: Arc<Mutex<Vec<ToolCallRecord>>> = Arc::new(Mutex::new(vec![]));
    let executor = crate::agent_executor::AgentExecutor {
        service: test_engine.service.clone(),
        registry,
        transport: fake_raw_arp_transport(calls.clone()),
        rag: std::sync::Arc::new(mikomai_adapters::rag::PortableRag::new(
            graph.clone(),
            Arc::new(mikomai_adapters::embedding_gemma2::EmbeddingGemma2::new()),
        )),
        graph: crate::test_adapters::wrap_graph(graph.clone()),
        rag_sources: vec![],
        decision_port: None,
        allow_refresh: true,
        canonical_inference: |_, prompt, grammar| {
            assert!(prompt.contains("unusual0"));
            assert!(grammar.contains("ip ::= \"0\""));
            Ok(r#"{"is_arp_table":true,"entries":[{"ip_idx":0,"mac_idx":0,"interface_idx":0,"type":"dynamic","age_seconds":50}]}"#.into())
        },
    };
    let args = serde_json::json!({"device":"id-router","resource":"arp"});
    let first = crate::runtime_support::portable_runtime_for(&test_engine.service)
        .unwrap()
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("id-router"), &args))
        .unwrap();
    assert!(first.success, "{}", first.output);
    let canonical: serde_json::Value = serde_json::from_str(&first.output).unwrap();
    assert_eq!(canonical["arp_table"][0]["interface"], "unusual0");
    assert!(!first.output.contains("unusual0 aa:bb"));
    let second = crate::runtime_support::portable_runtime_for(&test_engine.service)
        .unwrap()
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("router"), &args))
        .unwrap();
    assert_eq!(first.output, second.output);
    assert_eq!(calls.lock().unwrap().len(), 1);
    let raw = crate::runtime_support::portable_runtime_for(&test_engine.service)
        .unwrap()
        .block_on(graph.fresh_arp_observation("router"))
        .unwrap()
        .unwrap()
        .raw;
    assert!(raw.contains("unusual0 aa:bb"));
    drop(executor);
    drop(graph);
    let _ = std::fs::remove_dir_all(root);

        })
}

#[test]
fn local_arp_mac_planner_reads_native_observation_without_llm() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    let planner = crate::agent_planner::FfiAgentPlanner {
        service: test_engine.service.clone(),
        inventory: vec![],
        devices: vec![],
        tools: vec!["get_state".into()],
        fact_cards: String::new(),
        history: String::new(),
        attachments: String::new(),
        reference_material: String::new(),
        proposal: None,
        stream_listener: None,
        answer_streamed: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    let mut task = TaskSnapshot::new("localhost のARPテーブルにea:f1:92:50:7b:c3は存在する？");
    let decision = crate::runtime_support::portable_runtime_for(&test_engine.service)
        .unwrap()
        .block_on(planner.plan_with_cancellation(&task, false))
        .unwrap();
    assert!(
        matches!(decision, PlanDecision::Observe { tool, target, args } if tool == "get_state" && target.as_deref() == Some("localhost") && args["resource"] == "arp")
    );
    task.evidence.push(mikomai_core::Evidence::from_tool(
        "? (192.0.2.10) at ea:f1:92:50:7b:c3 on en0 ifscope [ethernet]",
        Some("localhost".into()),
        Some("get_state".into()),
    ));
    let decision = crate::runtime_support::portable_runtime_for(&test_engine.service)
        .unwrap()
        .block_on(planner.plan_with_cancellation(&task, false))
        .unwrap();
    assert!(
        matches!(decision, PlanDecision::Complete { brief } if brief.contains("見つかりました") && brief.contains("192.0.2.10"))
    );
    task.evidence.last_mut().unwrap().content.clear();
    let decision = crate::runtime_support::portable_runtime_for(&test_engine.service)
        .unwrap()
        .block_on(planner.plan_with_cancellation(&task, false))
        .unwrap();
    assert!(
        matches!(decision, PlanDecision::Complete { brief } if brief.contains("判定できません") && !brief.contains("存在しません"))
    );

        })
}

#[test]
fn device_observation_falls_back_to_args_device_when_target_is_omitted() {
    use mikomai_core::port::ToolExecutorPort;
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let root = std::env::temp_dir().join(format!("mikomai-target-fb-{}", uuid::Uuid::new_v4()));
        let graph = crate::runtime_support::portable_runtime_for(&test_engine.service)
            .unwrap()
            .block_on(mikomai_adapters::graph::PortableGraph::initialize_at(&root))
            .unwrap();
        let registry = mikomai_adapters::device::ReadOnlyToolRegistry::new(vec![
            mikomai_adapters::device::RegisteredDevice {
                id: Some("id-gw".into()),
                hostname: "NakaokuGW".into(),
                ip: Some("192.0.2.1".into()),
                device_type: Some("yamaha".into()),
            },
        ])
        .unwrap();
        let calls: Arc<Mutex<Vec<ToolCallRecord>>> = Arc::new(Mutex::new(vec![]));
        let executor = crate::agent_executor::AgentExecutor {
            service: test_engine.service.clone(),
            registry,
            transport: fake_raw_arp_transport(calls.clone()),
            rag: Arc::new(mikomai_adapters::rag::PortableRag::new(
                graph.clone(),
                Arc::new(mikomai_adapters::embedding_gemma2::EmbeddingGemma2::new()),
            )),
            graph: crate::test_adapters::wrap_graph(graph),
            rag_sources: vec![],
            decision_port: None,
            allow_refresh: true,
            canonical_inference: |_, _, _| Err(crate::error::AppError::internal("unused")),
        };
        let args = serde_json::json!({
            "device": "NakaokuGW",
            "command": "show status switching-hub macaddress"
        });
        let result = crate::runtime_support::portable_runtime_for(&test_engine.service)
            .unwrap()
            .block_on(executor.execute(uuid::Uuid::new_v4(), "network_show", None, &args))
            .unwrap();
        assert!(result.success, "{}", result.output);
        let recorded = calls.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0].0, "network_show");
        assert_eq!(recorded[0].1["hostname"], "NakaokuGW");
        let _ = std::fs::remove_dir_all(root);
    })
}

#[test]
fn explicit_refresh_detection_matches_only_refresh_intent() {
    assert!(!crate::agent_executor::is_explicit_refresh_request(
        "NakaokuGW のIPIPトンネル2の現在の稼働状態と対向エンドポイントを読み取り専用で確認してください。"
    ));
    assert!(!crate::agent_executor::is_explicit_refresh_request(
        "Show current tunnel status on gw"
    ));
    assert!(crate::agent_executor::is_explicit_refresh_request(
        "NakaokuGW のIPIPトンネルを再取得してください"
    ));
    assert!(crate::agent_executor::is_explicit_refresh_request(
        "最新に更新して状態を取り直して"
    ));
    assert!(crate::agent_executor::is_explicit_refresh_request(
        "Please refresh tunnel state on gw"
    ));
}

#[test]
fn get_state_reuses_fresh_canonical_snapshot_even_when_planner_sets_refresh() {
    use mikomai_core::domain::fact_intent::{
        CanonicalSnapshotRecord, ObservationState, SnapshotStatusKind,
    };
    use mikomai_core::port::ToolExecutorPort;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        test_engine.service.llama.reset_cancellation();
        let root =
            std::env::temp_dir().join(format!("mikomai-snap-reuse-{}", uuid::Uuid::new_v4()));
        let runtime = crate::runtime_support::portable_runtime_for(&test_engine.service).unwrap();
        let graph = runtime
            .block_on(mikomai_adapters::graph::PortableGraph::initialize_at(&root))
            .unwrap();
        let fact_port = graph.fact_intent_port();
        let now = chrono::Utc::now().to_rfc3339();
        let payload = serde_json::json!({
            "metadata": {
                "source_device": "gw",
                "resource": "tunnel",
                "os_type": "yamaha",
                "collected_at": now,
            },
            "tunnel": [
                {"name": "TUNNEL[1]", "status": "up", "src": "2001:db8::1", "dst": "2001:db8::2"},
                {"name": "TUNNEL[2]", "status": "down"}
            ]
        })
        .to_string();
        fact_port
            .append_canonical_snapshot(&CanonicalSnapshotRecord {
                snapshot_id: "snap-st-cached01".into(),
                device_id: Some("gw".into()),
                source_kind: "tunnel".into(),
                status: SnapshotStatusKind::ObservedData,
                content_hash: "abc123".into(),
                payload_json: payload.clone(),
                raw_command: None,
                observed_at: now,
                ttl_sec: 300,
                valid: true,
            })
            .unwrap();

        let calls = Arc::new(AtomicUsize::new(0));
        let recorded_calls = calls.clone();
        let transport: Arc<dyn CredentialedReadOnlyTransport> =
            Arc::new(FnTransport::new(move |_, _, _| {
                recorded_calls.fetch_add(1, Ordering::SeqCst);
                Ok(serde_json::json!({"success": true, "output": "should not run"}).to_string())
            }));
        let executor = crate::agent_executor::AgentExecutor {
            service: test_engine.service.clone(),
            registry: mikomai_adapters::device::ReadOnlyToolRegistry::from_json(
                r#"[{"id":"gw","hostname":"gw","deviceType":"yamaha"}]"#,
            )
            .unwrap(),
            transport,
            graph: crate::test_adapters::wrap_graph(graph.clone()),
            rag: Arc::new(mikomai_adapters::rag::PortableRag::new(
                graph,
                Arc::new(mikomai_adapters::embedding_gemma2::EmbeddingGemma2::new()),
            )),
            rag_sources: vec![],
            decision_port: None,
            canonical_inference: |_, _, _| panic!("fresh snapshot cache must not infer"),
            allow_refresh: false,
        };
        let args = serde_json::json!({
            "resource": "tunnel",
            "filter": {"id": "2"},
            "refresh": true,
        });
        let result = runtime
            .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("gw"), &args))
            .unwrap();
        assert!(result.success, "{}", result.output);
        assert_eq!(result.output, payload);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        // Must NOT create a new snapshot or invalidate snap-st-cached01.
        match fact_port
            .check_observation_coverage(Some("gw"), "tunnel")
            .unwrap()
        {
            ObservationState::ObservedData { snapshot } => {
                assert_eq!(snapshot.snapshot_id, "snap-st-cached01");
                assert!(snapshot.valid);
            }
            other => panic!("expected ObservedData, got {other:?}"),
        }
        let _ = std::fs::remove_dir_all(root);
    });
}

#[test]
fn router_state_cache_hit_links_existing_l1_fact_without_bumping_seen_count() {
    use mikomai_core::domain::fact_intent::{
        CanonicalSnapshotRecord, FactProvenanceKind, FactRefKindSpec, FactRefRecord, FactTierKind,
        NewFactRecord, SnapshotStatusKind,
    };
    use mikomai_core::port::ToolExecutorPort;

    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        test_engine.service.llama.reset_cancellation();
        let root =
            std::env::temp_dir().join(format!("mikomai-cache-link-{}", uuid::Uuid::new_v4()));
        let runtime = crate::runtime_support::portable_runtime_for(&test_engine.service).unwrap();
        let graph = runtime
            .block_on(mikomai_adapters::graph::PortableGraph::initialize_at(&root))
            .unwrap();
        let fact_port = graph.fact_intent_port();
        let now = chrono::Utc::now().to_rfc3339();
        let payload = serde_json::json!({
            "metadata": {
                "source_device": "gw",
                "resource": "tunnel",
                "os_type": "yamaha",
                "collected_at": now,
            },
            "tunnel": [
                {"name": "TUNNEL[1]", "status": "up", "src": "2001:db8::1", "dst": "2001:db8::2"},
                {"name": "TUNNEL[2]", "status": "down"}
            ]
        })
        .to_string();
        fact_port
            .append_canonical_snapshot(&CanonicalSnapshotRecord {
                snapshot_id: "snap-st-link01".into(),
                device_id: Some("gw".into()),
                source_kind: "tunnel".into(),
                status: SnapshotStatusKind::ObservedData,
                content_hash: "hash-link01".into(),
                payload_json: payload.clone(),
                raw_command: None,
                observed_at: now.clone(),
                ttl_sec: 300,
                valid: true,
            })
            .unwrap();
        fact_port
            .upsert_fact(
                &NewFactRecord {
                    fact_id: "F-link01".into(),
                    tier: FactTierKind::L1,
                    provenance: FactProvenanceKind::Deterministic,
                    fact_type: "tunnel_state".into(),
                    subject_id: "gw".into(),
                    dedup_key: "tunnel".into(),
                    title: "[F-link01] gw | tunnel | 1/2 up | 0s ago".into(),
                    body_json: payload.clone(),
                    anomaly_flags: Vec::new(),
                    observed_at: now,
                    fts_keywords: "gw tunnel".into(),
                },
                &[FactRefRecord {
                    parent_fact_id: "F-link01".into(),
                    ref_kind: FactRefKindSpec::Canonical,
                    ref_id: "snap-st-link01".into(),
                    ref_hash: "hash-link01".into(),
                }],
            )
            .unwrap();

        let wrapped = crate::test_adapters::wrap_graph(graph.clone());
        let linked = crate::agent_executor::link_cached_snapshot_facts_best_effort(
            wrapped.as_ref(),
            "snap-st-link01",
        );
        assert_eq!(linked, vec!["F-link01".to_owned()]);

        let executor = crate::agent_executor::AgentExecutor {
            service: test_engine.service.clone(),
            registry: mikomai_adapters::device::ReadOnlyToolRegistry::from_json(
                r#"[{"id":"gw","hostname":"gw","deviceType":"yamaha"}]"#,
            )
            .unwrap(),
            transport: Arc::new(FnTransport::new(|_, _, _| {
                panic!("cache hit must not touch device transport")
            })),
            graph: wrapped,
            rag: Arc::new(mikomai_adapters::rag::PortableRag::new(
                graph,
                Arc::new(mikomai_adapters::embedding_gemma2::EmbeddingGemma2::new()),
            )),
            rag_sources: vec![],
            decision_port: None,
            canonical_inference: |_, _, _| panic!("cache hit must not infer"),
            allow_refresh: false,
        };
        let args = serde_json::json!({ "resource": "tunnel" });
        let result = runtime
            .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("gw"), &args))
            .unwrap();
        assert!(result.success);
        assert_eq!(result.output, payload);
        assert!(!result.output.contains("[前回観測からの差分]"));
        let stored_fact = fact_port.get_fact("F-link01").unwrap().unwrap();
        assert_eq!(stored_fact.seen_count, 1);
        let _ = std::fs::remove_dir_all(root);
    });
}
