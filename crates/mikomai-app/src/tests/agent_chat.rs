use super::*;
use mikomai_core::agent::registered_arp_decision;
use mikomai_core::{port::PlanDecision, TaskSnapshot};
use std::sync::{Arc, Mutex};

#[test]
fn choice_resume_keeps_agent_task_and_continues_to_the_next_tool() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    let mut pending = mikomai_core::TaskSnapshot::new("DHCPRequestを実行");
    let task_id = pending.task.id;
    pending.status = mikomai_core::domain::TaskStatus::AwaitingInput;
    pending.evidence.push(mikomai_core::Evidence::from_tool(
        r#"__ASK_HUMAN__{"title":"送信確認","question":"DHCP要求を送信しますか？","options":["はい","いいえ"]}"#,
        None,
        Some("ask_user_choice".into()),
    ));
    crate::agent_chat::pending_agent_tasks_for(&test_engine.service)
        .lock()
        .unwrap()
        .insert(task_id, pending);

    let resumed = crate::agent_chat::resume_pending_agent_task_for(&test_engine.service, task_id, "はい".into()).unwrap();
    assert_eq!(resumed.task.id, task_id);
    assert_eq!(resumed.task.goal, "DHCPRequestを実行");
    assert_eq!(
        resumed.evidence.last().unwrap().content,
        "__USER_CHOICE__はい"
    );

    let planner = crate::agent_planner::FfiAgentPlanner {
        service: test_engine.service.clone(),
        inventory: Vec::new(),
        devices: Vec::new(),
        tools: vec!["network_packet_safety".into()],
        fact_cards: String::new(),
        history: String::new(),
        attachments: String::new(),
        reference_material: String::new(),
        proposal: None,
        stream_listener: None,
        answer_streamed: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    let decision = crate::runtime_support::portable_runtime_for(&test_engine.service)
        .unwrap()
        .block_on(mikomai_core::port::PlannerPort::plan(&planner, &resumed))
        .unwrap();
    assert!(
        matches!(decision, mikomai_core::port::PlanDecision::Observe { ref tool, ref args, .. }
        if tool == "network_packet_safety" && args["intent"] == "dhcp_request_probe")
    );

        })
}

#[test]
fn old_agent_events_are_rejected_while_native_audits_can_resume() {
    let test_engine = crate::api::test_engine();
    let root = test_engine.service.data_dir().unwrap().to_path_buf();
    test_engine.with_scope(|| {
        let id = uuid::Uuid::new_v4();
        let path = root.join("agent-events").join(format!("{id}.json"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"events":[{"event_type":"task_started"}]}"#).unwrap();
        assert!(crate::audit::read_agent_audit_for(&test_engine.service, id)
            .unwrap()
            .is_none());
        let mut snapshot = mikomai_core::TaskSnapshot::new("resume native investigation");
        snapshot.evidence.push(mikomai_core::Evidence::from_tool(
            "CPU usage 91%",
            Some("router".into()),
            Some("get_state".into()),
        ));
        crate::audit::persist_agent_audit_for(
            &test_engine.service,
            &snapshot,
            serde_json::json!({"event_type":"task_started"}),
        )
        .unwrap();
        let resumed =
            crate::audit::resume_saved_agent_task_for(&test_engine.service, snapshot.task.id)
                .unwrap();
        assert_ne!(resumed.task.id, snapshot.task.id);
        assert_eq!(resumed.evidence[0].content, "CPU usage 91%");
        crate::audit::delete_agent_audit_for(&test_engine.service, snapshot.task.id).unwrap();
    });
    drop(test_engine);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn agent_task_deletion_removes_single_and_all_audits() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        crate::audit::delete_all_agent_audits_for(&test_engine.service).unwrap();

        let id1 = uuid::Uuid::new_v4();
        let id2 = uuid::Uuid::new_v4();
        let mut snap1 = mikomai_core::TaskSnapshot::new("task 1");
        snap1.task.id = id1;
        let mut snap2 = mikomai_core::TaskSnapshot::new("task 2");
        snap2.task.id = id2;

        crate::audit::persist_agent_audit_for(
            &test_engine.service,
            &snap1,
            serde_json::json!({"event_type":"task_started"}),
        )
        .unwrap();
        crate::audit::persist_agent_audit_for(
            &test_engine.service,
            &snap2,
            serde_json::json!({"event_type":"task_started"}),
        )
        .unwrap();

        assert_eq!(
            crate::audit::list_agent_audits_for(&test_engine.service)
                .unwrap()
                .len(),
            2
        );

        let wait = |command| {
            let id = test_engine.submit(command).unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
            loop {
                let task = test_engine.query(&id).unwrap();
                if task.state.is_terminal() {
                    assert_eq!(task.state, crate::api::TaskState::Completed);
                    break;
                }
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        assert_eq!(
            test_engine
                .submit(crate::api::Command::DeleteAgentTask {
                    task_id: "bad-id".into()
                })
                .unwrap_err()
                .code,
            crate::error::ErrorCode::InvalidInput
        );
        let crate::queries::QueryResponse::AgentTasks { tasks } = test_engine
            .query_request(crate::queries::Query::AgentTasks)
            .unwrap()
        else {
            panic!("wrong query response")
        };
        assert_eq!(tasks.len(), 2);
        assert!(tasks
            .iter()
            .all(|t| t.status == crate::queries::AgentTaskStatus::Pending && t.event_count == 1));
        wait(crate::api::Command::DeleteAgentTask {
            task_id: id1.to_string(),
        });
        let listed = crate::audit::list_agent_audits_for(&test_engine.service).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].snapshot.task.id, id2);

        wait(crate::api::Command::DeleteAllAgentTasks);
        assert_eq!(
            crate::audit::list_agent_audits_for(&test_engine.service)
                .unwrap()
                .len(),
            0
        );
    })
}

#[test]
fn agent_reporter_streams_structured_phases_separately_from_answer() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use mikomai_core::port::{ReportEvent, ReporterPort};
        let (listener, chunks) = capture_listener();
        let reporter = crate::agent_reporter::AgentReporter {
            service: test_engine.service.clone(),
            listener: Some(listener),
            snapshots: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            answer_streamed: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        let task_id = uuid::Uuid::new_v4();
        reporter.report(ReportEvent::TaskStarted { task_id });
        reporter.report(ReportEvent::Status {
            task_id,
            status: serde_json::json!({"phase":"実行", "nextAction":"結果を確認", "detail":"get_state · sw1"}).to_string(),
        });
        reporter.report(ReportEvent::Completed {
            task_id,
            answer: "診断完了".into(),
        });
        let chunks = chunks.lock().unwrap();
        let prefix = "__MIKOMAI_AGENT_PROGRESS__";
        let start: serde_json::Value =
            serde_json::from_str(chunks[0].0.strip_prefix(prefix).unwrap()).unwrap();
        let executing: serde_json::Value =
            serde_json::from_str(chunks[1].0.strip_prefix(prefix).unwrap()).unwrap();
        assert_eq!(start["phase"], "開始");
        assert_eq!(executing["detail"], "get_state · sw1");
        assert_eq!(chunks[2].0, "診断完了");
    })
}

#[test]
fn agent_reporter_skips_duplicate_completed_chunk_when_answer_was_streamed() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use mikomai_core::port::{ReportEvent, ReporterPort};
        let (listener, chunks) = capture_listener();
        let reporter = crate::agent_reporter::AgentReporter {
            service: test_engine.service.clone(),
            listener: Some(listener),
            snapshots: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            answer_streamed: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
        };
        let task_id = uuid::Uuid::new_v4();
        reporter.report(ReportEvent::Completed {
            task_id,
            answer: "すでにストリーミング済み".into(),
        });
        assert!(chunks.lock().unwrap().is_empty());
    })
}

#[test]
fn named_port_check_reaches_native_callback_with_registered_ip() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let transport: Arc<dyn CredentialedReadOnlyTransport> =
            Arc::new(FnTransport::new(|_target, tool, args| {
                assert_eq!(tool, ReadOnlyDeviceTool::SelfNetworkTestConnection);
                assert_eq!(args["host"], "192.168.50.1");
                assert_eq!(args["port"], 22);
                Ok(r#"{"success":true,"output":"TCP observed"}"#.into())
            }));
        let mut request = agent_request(
            "NakaokuGW の22/tcpが空いているかチェック",
            vec![chat_device("", "NakaokuGW", "192.168.50.1", "")],
        );
        request.documents_dir = "/nonexistent-mikomai-port-check".into();
        request.knowledge_dir = "/nonexistent-mikomai-port-check".into();
        let (listener, events) = capture_listener();
        let response = crate::agent_chat::run_agent_chat(
            test_engine.service.clone(),
            &request,
            Some(listener),
            transport,
            None,
        )
        .unwrap();
        assert_eq!(response, "TCP observed");
        let events = events.lock().unwrap();
        let debug: Vec<serde_json::Value> = events
            .iter()
            .filter_map(|(text, _)| text.strip_prefix("__MIKOMAI_DEBUG__"))
            .map(|json| serde_json::from_str(json).unwrap())
            .collect();
        assert!(debug.iter().any(
            |event| event["kind"] == "fast_route_result" && event["payload"]["success"] == true
        ));
        assert!(!debug.iter().any(|event| event["kind"] == "llm_request"));
    })
}

#[test]
fn fast_router_streams_exact_tool_output_without_agent_or_rag() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let transport: Arc<dyn CredentialedReadOnlyTransport> =
            Arc::new(FnTransport::new(|target, tool, args| {
                assert!(matches!(
                    tool,
                    ReadOnlyDeviceTool::SelfNetworkTraceroute | ReadOnlyDeviceTool::SelfNetworkPing
                ));
                assert_eq!(target.hostname, "localhost");
                assert_eq!(args["host"], "8.8.8.8");
                Ok(
                    "{\"success\":true,\"output\":\"1 192.0.2.1 2 ms\\n2 8.8.8.8 12 ms\\n\"}"
                        .into(),
                )
            }));
        for command in [
            "traceroute 8.8.8.8",
            "trace -m 5 8.8.8.8",
            "ping -df 5000 8.8.8.8",
        ] {
            let mut request = agent_request(command, vec![]);
            // Invalid directories ensure success cannot depend on reference search.
            request.documents_dir = "/nonexistent-mikomai-fast-route".into();
            request.knowledge_dir = "/nonexistent-mikomai-fast-route".into();
            let (listener, events) = capture_listener();
            let response = crate::agent_chat::run_agent_chat(
                test_engine.service.clone(),
                &request,
                Some(listener),
                transport.clone(),
                None,
            )
            .unwrap();
            let expected = "1 192.0.2.1 2 ms\n2 8.8.8.8 12 ms";
            assert_eq!(response, expected);
            let events = events.lock().unwrap();
            let visible: Vec<_> = events
                .iter()
                .filter(|(text, _)| !text.starts_with("__MIKOMAI_DEBUG__"))
                .cloned()
                .collect();
            assert_eq!(
                visible,
                vec![(expected.into(), false), (String::new(), true)]
            );
            let debug: Vec<serde_json::Value> = events
                .iter()
                .filter_map(|(text, _)| text.strip_prefix("__MIKOMAI_DEBUG__"))
                .map(|json| serde_json::from_str(json).unwrap())
                .collect();
            assert!(debug.iter().any(|event| event["kind"] == "fast_route"));
            assert!(debug
                .iter()
                .any(|event| event["kind"] == "fast_route_result"
                    && event["payload"]["success"] == true));
            assert!(!debug.iter().any(|event| matches!(
                event["kind"].as_str(),
                Some("agent_event" | "agent_query" | "llm_request")
            )));
        }
    })
}

#[test]
fn local_routing_streams_observed_result_without_model_or_rag() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let transport: Arc<dyn CredentialedReadOnlyTransport> =
            Arc::new(FnTransport::new(|target, tool, args| {
                assert_eq!(tool, ReadOnlyDeviceTool::SelfNetworkRoute);
                assert_eq!(target.hostname, "localhost");
                assert!(matches!(args["scope"].as_str(), Some("default" | "table")));
                Ok(
                    "{\"success\":true,\"output\":\"gateway: 192.0.2.1\\ninterface: en0\\n\"}"
                        .into(),
                )
            }));
        for goal in [
            "localhost のデフォルトルートはどこ？",
            "自機のルーティングを確認して",
        ] {
            let mut request = agent_request(goal, vec![]);
            // Invalid directories ensure success cannot depend on reference search.
            request.documents_dir = "/nonexistent-mikomai-fast-route".into();
            request.knowledge_dir = "/nonexistent-mikomai-fast-route".into();
            let (listener, events) = capture_listener();
            let response = crate::agent_chat::run_agent_chat(
                test_engine.service.clone(),
                &request,
                Some(listener),
                transport.clone(),
                None,
            )
            .unwrap();
            let expected = mikomai_core::network::route::local_route_answer(
                if goal.contains("デフォルト") {
                    "default"
                } else {
                    "table"
                },
                "gateway: 192.0.2.1\ninterface: en0",
            );
            assert_eq!(response, expected);
            let events = events.lock().unwrap();
            let visible: Vec<_> = events
                .iter()
                .filter(|(text, _)| !text.starts_with("__MIKOMAI_DEBUG__"))
                .cloned()
                .collect();
            assert_eq!(visible, vec![(expected, false), (String::new(), true)]);
            let debug: Vec<serde_json::Value> = events
                .iter()
                .filter_map(|(text, _)| text.strip_prefix("__MIKOMAI_DEBUG__"))
                .map(|json| serde_json::from_str(json).unwrap())
                .collect();
            assert!(debug.iter().any(|event| event["kind"] == "fast_route"));
            assert!(debug
                .iter()
                .any(|event| event["kind"] == "fast_route_result"
                    && event["payload"]["success"] == true));
            assert!(!debug.iter().any(|event| matches!(
                event["kind"].as_str(),
                Some("agent_event" | "agent_query" | "llm_request")
            )));
        }
    })
}

#[test]
fn local_routing_failure_never_generates_an_answer() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let transport: Arc<dyn CredentialedReadOnlyTransport> =
            Arc::new(FnTransport::new(|_, _, _| {
                Ok(r#"{"success":false,"output":"route: not in table"}"#.into())
            }));
        let request = agent_request("localhost のデフォルトルートはどこ？", vec![]);
        let (listener, events) = capture_listener();
        let error = crate::agent_chat::run_agent_chat(
            test_engine.service.clone(),
            &request,
            Some(listener),
            transport,
            None,
        )
        .unwrap_err();
        assert!(
            error.user_message.contains("route: not in table"),
            "{error}"
        );
        let events = events.lock().unwrap();
        assert!(events
            .iter()
            .all(|(text, _)| text.starts_with("__MIKOMAI_DEBUG__")));
        assert!(!events.iter().any(|(text, _)| text.contains("llm_request")));
    })
}

#[test]
fn agent_greetings_preserve_legacy_reply_without_progress_or_model() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        for greeting in [
            "やっほー",
            "やっほー！",
            "こんにちは！",
            "こんにちは",
            "おはようございます",
            "こんばんは",
            "hello",
            "hi",
            "自己紹介",
        ] {
            let request = agent_request(greeting, vec![]);
            let (listener, events) = capture_listener();
            let answer = crate::agent_chat::run_agent_chat(
                test_engine.service.clone(),
                &request,
                Some(listener),
                fake_watch_transport(),
                None,
            )
            .unwrap();
            let expected = mikomai_core::dispatch::legacy_shortcut(greeting)
                .unwrap()
                .reply
                .unwrap();
            assert_eq!(answer, expected);
            assert_eq!(
                *events.lock().unwrap(),
                vec![(expected, false), (String::new(), true)]
            );
        }
    })
}

#[test]
fn registered_arp_resolves_name_or_unique_model_and_asks_on_ambiguity() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    let task = TaskSnapshot::new("F220 のARPを確認して");
    for inventory in [arp_inventory(&["F220"]), arp_inventory(&["branch-router"])] {
        let decision = registered_arp_decision(&task, &inventory).unwrap();
        assert!(
            matches!(decision, PlanDecision::Observe { tool, target, args }
            if tool == "get_state" && target == Some(inventory[0].hostname.clone())
            && args["device"] == inventory[0].hostname && args["resource"] == "arp")
        );
    }
    let inventory = arp_inventory(&["branch-a", "branch-b"]);
    assert!(matches!(
        registered_arp_decision(&task, &inventory),
        Some(PlanDecision::AskUser { .. })
    ));
    assert!(matches!(
        registered_arp_decision(&task, &[]),
        Some(PlanDecision::AskUser { .. })
    ));
    let mut resumed = task.clone();
    resumed.evidence.push(mikomai_core::Evidence::from_tool(
        "__USER_CHOICE__2",
        None,
        None,
    ));
    assert!(
        matches!(registered_arp_decision(&resumed, &inventory), Some(PlanDecision::Observe { target, .. }) if target.as_deref() == Some("branch-b"))
    );
    assert!(
        registered_arp_decision(&TaskSnapshot::new("F220 のARP確認方法を教えて"), &inventory)
            .is_none()
    );

        })
}

#[test]
fn registered_arp_agent_runs_one_read_and_completes_without_llm() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let request = agent_request("F220 のARPを確認して", arp_chat_devices(&["branch-router"]));
        let calls: Arc<Mutex<Vec<ToolCallRecord>>> = Arc::new(Mutex::new(Vec::new()));
        let result = crate::agent_chat::run_agent_chat(
            test_engine.service.clone(),
            &request,
            None,
            fake_arp_transport(calls.clone()),
            None,
        );
        let answer = result.unwrap();
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "get_state");
        assert_eq!(calls[0].1["hostname"], "branch-router");
        assert_eq!(calls[0].2["resource"], "arp");
        assert!(answer.contains("branch-router のARP確認結果") && answer.contains("192.0.2.10"));
    })
}

#[test]
fn router_arp_mac_lookup_reads_canonical_cisco_table_through_callback() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let request = agent_request(
            "NakaokuGW のARPテーブルに62:4f:b0:f6:25:23は存在する？",
            vec![
                chat_device("", "other-router", "", "cisco_ios"),
                chat_device("", "NakaokuGW", "192.168.50.1", "Cisco IOS"),
            ],
        );
        let calls: Arc<Mutex<Vec<ToolCallRecord>>> = Arc::new(Mutex::new(Vec::new()));
        let result = crate::agent_chat::run_agent_chat(
            test_engine.service.clone(),
            &request,
            None,
            fake_arp_transport(calls.clone()),
            None,
        );
        let answer = result.unwrap();
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "get_state");
        assert_eq!(calls[0].1["hostname"], "NakaokuGW");
        assert_eq!(calls[0].2["resource"], "arp");
        assert!(
            answer.contains("見つかりました") && answer.contains("192.168.50.23"),
            "{answer}"
        );
    })
}

#[test]
fn router_arp_mac_lookup_reads_canonical_yamaha_table_through_callback() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let request = agent_request(
            "44:55:66:b3:37:22 が hogehogeGW のarpにある？",
            vec![
                chat_device("", "other-router", "", "cisco_ios"),
                chat_device("", "hogehogeGW", "192.168.50.1", "yamaha"),
            ],
        );
        let calls: Arc<Mutex<Vec<ToolCallRecord>>> = Arc::new(Mutex::new(Vec::new()));
        let result = crate::agent_chat::run_agent_chat(
            test_engine.service.clone(),
            &request,
            None,
            fake_arp_transport(calls.clone()),
            None,
        );
        let answer = result.unwrap();
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "get_state");
        assert_eq!(calls[0].1["hostname"], "hogehogeGW");
        assert_eq!(calls[0].2["resource"], "arp");
        assert!(
            answer.contains("見つかりました") && answer.contains("192.168.20.1"),
            "{answer}"
        );
    })
}

#[test]
fn agent_planner_stops_before_planning_another_tool() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let planner = crate::agent_planner::FfiAgentPlanner {
            service: test_engine.service.clone(),
            inventory: Vec::new(),
            devices: vec!["router-01".into()],
            tools: vec!["get_state".into()],
            fact_cards: String::new(),
            history: String::new(),
            attachments: String::new(),
            reference_material: String::new(),
            proposal: None,
            stream_listener: None,
            answer_streamed: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
        };
        let task = mikomai_core::TaskSnapshot::new("router-01 のARPを確認");
        let decision = crate::runtime_support::portable_runtime_for(&test_engine.service)
            .unwrap()
            .block_on(planner.plan_with_cancellation(&task, true));
        assert!(
            matches!(decision.unwrap(), mikomai_core::port::PlanDecision::Complete { brief }
        if brief == "生成を停止しました。")
        );
    })
}

#[test]
fn agent_completion_returns_after_snapshot_update_and_can_run_again() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let (sender, receiver) = std::sync::mpsc::channel();
        let context = crate::api::TaskContext::current().unwrap();
        let service = test_engine.service.clone();
        std::thread::spawn(move || {
            context.scope_sync(|| {
                // Missing ARP target deterministically asks the user, exercising
                // post-loop snapshot updates without an LLM or a real device.
                for _ in 0..2 {
                    let request = agent_request("ARPでMAC 00:11:22:33:44:55を確認", vec![]);
                    let result = crate::agent_chat::run_agent_chat(
                        service.clone(),
                        &request,
                        None,
                        fake_watch_transport(),
                        None,
                    );
                    sender.send(result).unwrap();
                }
            })
        });
        for _ in 0..2 {
            let answer = receiver
                .recv_timeout(std::time::Duration::from_secs(60))
                .expect("agent completion must release its snapshot lock and return")
                .unwrap();
            assert!(answer.contains("登録機器がありません"), "{answer}");
        }
    })
}

#[test]
fn elliptical_followup_matches_fact_cards_from_history_context() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let graph = crate::runtime_support::portable_graph_for(&test_engine.service).unwrap();
        let payload = serde_json::json!({
            "metadata": {"source_device": "NakaokuGW", "resource": "tunnel", "os_type": "yamaha"},
            "tunnel": [
                {"name": "TUNNEL[1]", "encapsulation": "IPIP", "status": "up", "src": "2001:db8::cf00", "dst": "2001:db8::64"}
            ]
        })
        .to_string();
        let fact_ids = crate::agent_executor::record_fact_observation_best_effort(
            graph.as_ref(),
            "tunnel",
            Some("NakaokuGW"),
            Some("tunnel"),
            &payload,
        );
        assert!(!fact_ids.is_empty());

        let devices = vec![mikomai_core::device::RegisteredDevice {
            id: Some("dev-1".into()),
            hostname: "NakaokuGW".into(),
            ip: Some("192.0.2.1".into()),
            device_type: Some("yamaha".into()),
        }];
        let cards = crate::agent_chat::build_matched_fact_cards_context(
            "ソースIPは？",
            "直前のユーザー発話: NakaokuGW のIPIPトンネル1の現在の稼働状態と対向エンドポイントを読み取り専用で確認してください。",
            &devices,
            graph.as_ref(),
        );
        assert!(cards.contains(&fact_ids[0]), "expected fact card in {cards}");
        assert!(cards.contains("NakaokuGW"), "expected device name in {cards}");
    });
}

#[test]
fn last_mentioned_registered_device_scans_older_turns_for_elliptical_followup() {
    let devices = vec![mikomai_core::device::RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let request = crate::chat_input::ChatRequest {
        version: 1,
        message: "DownになってるTunnelを教えて".into(),
        history: vec![
            crate::chat_input::HistoryEntry {
                role: crate::chat_input::ChatRole::User,
                text: "NakaokuGW のIPIP Tunnelの情報を教えて".into(),
            },
            crate::chat_input::HistoryEntry {
                role: crate::chat_input::ChatRole::Assistant,
                text: "NakaokuGWには4つのIPIPトンネルが存在します。".into(),
            },
            crate::chat_input::HistoryEntry {
                role: crate::chat_input::ChatRole::User,
                text: "DownになってるTunnelを教えて".into(),
            },
            crate::chat_input::HistoryEntry {
                role: crate::chat_input::ChatRole::Assistant,
                text: "`TUNNEL[2]`, `TUNNEL[3]`, `TUNNEL[4]`".into(),
            },
        ],
        documents_dir: String::new(),
        knowledge_dir: String::new(),
        attachments: Vec::new(),
        devices: vec![crate::chat_input::RegisteredDevice {
            id: "dev-1".into(),
            hostname: "NakaokuGW".into(),
            ip: "192.0.2.1".into(),
            device_type: "yamaha".into(),
        }],
        agent: true,
    };
    let last_turn = request.last_turn_anaphora_hint().unwrap();
    assert!(!request.mentions_registered_device(&last_turn));
    assert_eq!(
        request
            .last_mentioned_registered_device(&devices)
            .as_deref(),
        Some("NakaokuGW")
    );
}
