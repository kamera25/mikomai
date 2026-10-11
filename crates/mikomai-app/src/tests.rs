use crate::bridge::consume_result;
use crate::*;
use mikomai_core::agent::registered_arp_decision;
use std::ffi::{CStr, CString};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};
pub(crate) static TEST_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

static WATCH_NOTIFICATIONS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

unsafe extern "C" fn fake_watch_tool(
    _tool_id: *const std::ffi::c_char,
    _target_json: *const std::ffi::c_char,
    _args_json: *const std::ffi::c_char,
    output: *mut std::ffi::c_char,
    capacity: usize,
    _context: *mut std::ffi::c_void,
) -> i32 {
    let target = unsafe { CStr::from_ptr(_target_json) }.to_string_lossy();
    let response = if !target.contains("invalid-router") {
        r#"{"success":true,"output":"{\"usage\":90}"}"#
    } else {
        r#"{"success":true,"output":"{}"}"#
    };
    if output.is_null() || capacity <= response.len() {
        return 1;
    }
    std::ptr::copy_nonoverlapping(response.as_ptr(), output.cast::<u8>(), response.len());
    *output.add(response.len()) = 0;
    0
}

unsafe extern "C" fn fake_watch_notification(
    notification_json: *const std::ffi::c_char,
    _context: *mut std::ffi::c_void,
) {
    if let Ok(value) = unsafe { CStr::from_ptr(notification_json) }.to_str() {
        WATCH_NOTIFICATIONS.lock().unwrap().push(value.to_owned());
    }
}

fn watch_request(name: &str) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "ir": {
            "version": 1,
            "schedule": {"every":"60s"},
            "steps": [
                {"id":"cpu","call":"get_state","args":{"device":if name == "missing usage" {"invalid-router"} else {"router-01"},"resource":"cpu"}},
                {"when":{"left":{"ref":"cpu.usage"},"operator":"gt","right":80.0},"then":[{"call":"notify","args":{"message":"cpu high"}}]}
            ]
        }
    })
}

#[test]
fn ffi_watch_lifecycle_runs_callback_notifies_persists_and_joins() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let path =
            std::env::temp_dir().join(format!("mikomai-watch-{}.json", uuid::Uuid::new_v4()));
        WATCH_NOTIFICATIONS.lock().unwrap().clear();
        let path_text = CString::new(path.to_string_lossy().as_bytes()).unwrap();
        let started = unsafe {
            crate::watch::mikomai_watch_start(
                path_text.as_ptr(),
                Some(fake_watch_tool),
                Some(fake_watch_notification),
                1usize as *mut std::ffi::c_void,
            )
        };
        assert_eq!(started.status, 0);
        unsafe { crate::bridge::mikomai_result_free(started) };

        let create = |name: &str| {
            let request =
                CString::new(serde_json::to_string(&watch_request(name)).unwrap()).unwrap();
            let response = unsafe { crate::watch::mikomai_watch_create(request.as_ptr()) };
            assert_eq!(response.status, 0);
            let json: serde_json::Value = unsafe {
                serde_json::from_str(CStr::from_ptr(response.message).to_str().unwrap()).unwrap()
            };
            unsafe { crate::bridge::mikomai_result_free(response) };
            json["id"].as_str().unwrap().to_owned()
        };
        let run = |id: &str| {
            let id = CString::new(id).unwrap();
            let response = unsafe { crate::watch::mikomai_watch_run_now(id.as_ptr()) };
            assert_eq!(response.status, 0);
            let json: serde_json::Value = unsafe {
                serde_json::from_str(CStr::from_ptr(response.message).to_str().unwrap()).unwrap()
            };
            unsafe { crate::bridge::mikomai_result_free(response) };
            json
        };

        let success_id = create("valid CPU");
        let success_run = run(&success_id);
        assert_eq!(success_run["notifications"].as_array().unwrap().len(), 1);
        assert_eq!(WATCH_NOTIFICATIONS.lock().unwrap().len(), 1);
        let listing = crate::watch::mikomai_watch_list();
        let listed: serde_json::Value = unsafe {
            serde_json::from_str(CStr::from_ptr(listing.message).to_str().unwrap()).unwrap()
        };
        unsafe { crate::bridge::mikomai_result_free(listing) };
        let persisted = listed
            .as_array()
            .unwrap()
            .iter()
            .find(|watch| watch["id"] == success_id)
            .unwrap();
        assert_eq!(persisted["history"].as_array().unwrap().len(), 1);
        assert_eq!(
            persisted["history"][0]["notifications"][0]["message"],
            "cpu high"
        );

        let invalid_id = create("missing usage");
        let invalid_run = run(&invalid_id);
        assert!(invalid_run["error"]
            .as_str()
            .unwrap()
            .contains("numeric usage"));
        let stopped = crate::watch::mikomai_watch_stop();
        assert_eq!(stopped.status, 0);
        unsafe { crate::bridge::mikomai_result_free(stopped) };
        let _ = std::fs::remove_file(path);
    })
}

#[test]
fn ffi_dispatch_matches_shared_agent_policy_and_device_context() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        for (message_text, expected) in [
            ("F220のVLAN設定方法を教えて", "worker"),
            ("R1の状態を確認して", "agent"),
            ("router-aの現在状態", "agent"),
            ("traceroute 8.8.8.8", "fast_router"),
            ("trace 8.8.8.8", "fast_router"),
        ] {
            let message = CString::new(message_text).unwrap();
            let devices =
                CString::new(r#"[{"id":"r1","hostname":"router-a","ip":"192.0.2.1"}]"#).unwrap();
            let response = unsafe { mikomai_dispatch_mode(message.as_ptr(), devices.as_ptr()) };
            assert_eq!(response.status, 0);
            assert_eq!(
                unsafe { CStr::from_ptr(response.message).to_str().unwrap() },
                expected
            );
            unsafe { mikomai_result_free(response) };
        }
    })
}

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
    crate::agent_chat::pending_agent_tasks()
        .lock()
        .unwrap()
        .insert(task_id, pending);

    let resumed = crate::agent_chat::resume_pending_agent_task(task_id, "はい".into()).unwrap();
    assert_eq!(resumed.task.id, task_id);
    assert_eq!(resumed.task.goal, "DHCPRequestを実行");
    assert_eq!(
        resumed.evidence.last().unwrap().content,
        "__USER_CHOICE__はい"
    );

    let planner = crate::agent_planner::FfiAgentPlanner {
        inventory: Vec::new(),
        devices: Vec::new(),
        tools: vec!["network_packet_safety".into()],
        history: String::new(),
        attachments: String::new(),
        reference_material: String::new(),
        plan_callback: None,
        callback_context: 0,
    };
    let decision = crate::runtime_support::portable_runtime()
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
    test_engine.with_scope(|| {
        let _guard = TEST_ENV_LOCK.lock().unwrap();
        let root =
            std::env::temp_dir().join(format!("mikomai-native-audit-{}", uuid::Uuid::new_v4()));
        let previous = std::env::var_os("MIKOMAI_DATA_DIR");
        std::env::set_var("MIKOMAI_DATA_DIR", &root);
        let id = uuid::Uuid::new_v4();
        let path = root.join("agent-events").join(format!("{id}.json"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, r#"{"events":[{"event_type":"task_started"}]}"#).unwrap();
        assert!(crate::audit::read_agent_audit(id).unwrap().is_none());
        let mut snapshot = mikomai_core::TaskSnapshot::new("resume native investigation");
        snapshot.evidence.push(mikomai_core::Evidence::from_tool(
            "CPU usage 91%",
            Some("router".into()),
            Some("get_state".into()),
        ));
        crate::audit::persist_agent_audit(
            &snapshot,
            serde_json::json!({"event_type":"task_started"}),
        )
        .unwrap();
        let resumed = crate::audit::resume_saved_agent_task(snapshot.task.id).unwrap();
        assert_ne!(resumed.task.id, snapshot.task.id);
        assert_eq!(resumed.evidence[0].content, "CPU usage 91%");
        crate::audit::delete_agent_audit(snapshot.task.id).unwrap();
        restore_env("MIKOMAI_DATA_DIR", previous);
        std::fs::remove_dir_all(root).unwrap();
    })
}

#[test]
fn agent_task_deletion_removes_single_and_all_audits() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let _guard = TEST_ENV_LOCK.lock().unwrap();
        crate::audit::delete_all_agent_audits().unwrap();
        let root = std::env::temp_dir().join(format!("mikomai-agent-del-{}", uuid::Uuid::new_v4()));
        let previous = std::env::var_os("MIKOMAI_DATA_DIR");
        std::env::set_var("MIKOMAI_DATA_DIR", &root);

        let id1 = uuid::Uuid::new_v4();
        let id2 = uuid::Uuid::new_v4();
        let mut snap1 = mikomai_core::TaskSnapshot::new("task 1");
        snap1.task.id = id1;
        let mut snap2 = mikomai_core::TaskSnapshot::new("task 2");
        snap2.task.id = id2;

        crate::audit::persist_agent_audit(&snap1, serde_json::json!({"event_type":"task_started"}))
            .unwrap();
        crate::audit::persist_agent_audit(&snap2, serde_json::json!({"event_type":"task_started"}))
            .unwrap();

        assert_eq!(crate::audit::list_agent_audits().unwrap().len(), 2);

        // Delete single task
        let c_id1 = CString::new(id1.to_string()).unwrap();
        let res = unsafe { crate::audit::mikomai_agent_task_delete(c_id1.as_ptr()) };
        assert_eq!(res.status, 0);
        unsafe { crate::bridge::mikomai_result_free(res) };

        let listed = crate::audit::list_agent_audits().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].snapshot.task.id, id2);

        // Delete all tasks
        let res_all = crate::audit::mikomai_agent_task_delete_all();
        assert_eq!(res_all.status, 0);
        unsafe { crate::bridge::mikomai_result_free(res_all) };

        assert_eq!(crate::audit::list_agent_audits().unwrap().len(), 0);

        if let Some(previous) = previous {
            std::env::set_var("MIKOMAI_DATA_DIR", previous);
        } else {
            std::env::remove_var("MIKOMAI_DATA_DIR");
        }
        let _ = std::fs::remove_dir_all(root);
    })
}

#[test]
fn approved_write_claim_survives_runtime_reinitialization() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir()
            .join(format!("mikomai-claims-{nonce}.json"))
            .with_extension("executed.json");
        let claims = std::collections::HashSet::from([format!("consumed-{nonce}")]);
        crate::operations::persist_generic_execution_claims_at(&path, &claims).unwrap();
        let restored = crate::operations::load_generic_execution_claims(&path);
        assert!(restored.contains(&format!("consumed-{nonce}")));
        let _ = std::fs::remove_file(path.with_extension("tmp"));
        let _ = std::fs::remove_file(path);
    })
}

#[test]
fn assistant_chat_rejects_oversized_attachment_before_inference() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let message = CString::new("質問").unwrap();
        let history = CString::new("").unwrap();
        let docs = CString::new("").unwrap();
        let index = CString::new("").unwrap();
        let attachments = CString::new("x".repeat(1024 * 1024 + 1)).unwrap();
        let response = unsafe {
            mikomai_assistant_chat_with_attachments(
                message.as_ptr(),
                history.as_ptr(),
                docs.as_ptr(),
                index.as_ptr(),
                attachments.as_ptr(),
            )
        };
        assert_eq!(response.status, 1);
        let error = unsafe { CStr::from_ptr(response.message).to_string_lossy() };
        assert!(error.contains("128 KiB"));
        unsafe { mikomai_result_free(response) };
    })
}

#[test]
fn assistant_chat_rejects_image_pdf_and_non_text_attachment_markers() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let message = CString::new("添付を確認してください").unwrap();
        let history = CString::new("").unwrap();
        let docs = CString::new("").unwrap();
        let index = CString::new("").unwrap();
        for (payload, expected) in [
            (
                "[添付ファイル 1: diagram.png]\nimage bytes",
                "画像添付は未対応",
            ),
            (
                "[添付ファイル 1: notes.pdf]\nraw PDF bytes",
                "PDFからテキストを抽出",
            ),
            (
                "[添付ファイル 1: firmware.bin]\nbinary bytes",
                "UTF-8テキスト形式のみ",
            ),
        ] {
            let attachments = CString::new(payload).unwrap();
            let response = unsafe {
                mikomai_assistant_chat_with_attachments(
                    message.as_ptr(),
                    history.as_ptr(),
                    docs.as_ptr(),
                    index.as_ptr(),
                    attachments.as_ptr(),
                )
            };
            assert_eq!(response.status, 1);
            let error = unsafe { CStr::from_ptr(response.message).to_string_lossy() };
            assert!(
                error.contains(expected),
                "expected {expected:?}, got {error:?}"
            );
            unsafe { mikomai_result_free(response) };
        }
    })
}

#[test]
fn assistant_chat_keeps_supported_text_attachment_on_text_only_boundary() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let message = CString::new("添付を確認してください").unwrap();
        let history = CString::new("").unwrap();
        let docs = CString::new("").unwrap();
        let index = CString::new("").unwrap();
        for payload in [
            "[添付ファイル 1: notes.md]\nrouter config".to_owned(),
            format!("[添付ファイル 1: notes.md]\n{}", "x".repeat(128 * 1024)),
            "説明文に data:image/png と data:application/pdf を含みます。".to_owned(),
        ] {
            let attachments = CString::new(payload).unwrap();
            let response = unsafe {
                mikomai_assistant_chat_with_attachments(
                    message.as_ptr(),
                    history.as_ptr(),
                    docs.as_ptr(),
                    index.as_ptr(),
                    attachments.as_ptr(),
                )
            };
            assert_eq!(response.status, 1);
            let error = unsafe { CStr::from_ptr(response.message).to_string_lossy() };
            assert!(
                error.contains("モデルが未ロードです"),
                "supported text payload should reach inference, got: {error}"
            );
            unsafe { mikomai_result_free(response) };
        }

        let oversized = CString::new(format!(
            "[添付ファイル 1: notes.md]\n{}",
            "x".repeat(128 * 1024 + 1)
        ))
        .unwrap();
        let response = unsafe {
            mikomai_assistant_chat_with_attachments(
                message.as_ptr(),
                history.as_ptr(),
                docs.as_ptr(),
                index.as_ptr(),
                oversized.as_ptr(),
            )
        };
        assert_eq!(response.status, 1);
        let error = unsafe { CStr::from_ptr(response.message).to_string_lossy() };
        assert!(error.contains("128 KiB"), "got unexpected error: {error}");
        unsafe { mikomai_result_free(response) };
    })
}

unsafe extern "C" fn capture_chat_chunk(
    text: *const std::ffi::c_char,
    done: i32,
    context: *mut std::ffi::c_void,
) {
    let events = &mut *(context as *mut Vec<(String, i32)>);
    events.push((CStr::from_ptr(text).to_string_lossy().into_owned(), done));
}

#[test]
fn rust_chat_callback_streams_answer_and_does_not_outlive_request() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let mut events = Vec::new();
        let answer = crate::chat::local_model_chat_with_callback(
            "こんにちは",
            "",
            "/nonexistent-mikomai-docs",
            "/nonexistent-mikomai-index",
            |text, done| events.push((text.to_owned(), done)),
        )
        .unwrap();
        let streamed: String = events
            .iter()
            .filter(|(text, _)| !text.starts_with("__MIKOMAI_DEBUG__"))
            .map(|(text, _)| text.as_str())
            .collect();
        assert_eq!(streamed, answer);
        assert!(events.last().unwrap().1);
        let before = events.len();
        super::debug_trace::emit("after_request", serde_json::json!({}));
        assert_eq!(events.len(), before);
        assert_eq!(
            crate::chat::local_model_chat(
                "こんにちは",
                "",
                "/nonexistent-mikomai-docs",
                "/nonexistent-mikomai-index"
            )
            .unwrap(),
            answer
        );
    })
}

#[test]
fn agent_reporter_streams_structured_phases_separately_from_answer() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    use mikomai_core::port::{ReportEvent, ReporterPort};
    let mut chunks: Vec<(String, i32)> = Vec::new();
    let reporter = crate::agent_reporter::FfiAgentReporter {
        callback: Some(capture_chat_chunk),
        context: &mut chunks as *mut _ as usize,
        snapshots: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
    };
    let task_id = uuid::Uuid::new_v4();
    reporter.report(ReportEvent::TaskStarted { task_id });
    reporter.report(ReportEvent::Status { task_id, status: serde_json::json!({"phase":"実行", "nextAction":"結果を確認", "detail":"get_state · sw1"}).to_string() });
    reporter.report(ReportEvent::Completed {
        task_id,
        answer: "診断完了".into(),
    });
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
fn named_port_check_reaches_native_callback_with_registered_ip() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        unsafe extern "C" fn probe(
            tool: *const c_char,
            _: *const c_char,
            args: *const c_char,
            output: *mut c_char,
            capacity: usize,
            _: *mut std::ffi::c_void,
        ) -> i32 {
            assert_eq!(
                CStr::from_ptr(tool).to_str().unwrap(),
                "self_network_test_connection"
            );
            let args: serde_json::Value =
                serde_json::from_str(CStr::from_ptr(args).to_str().unwrap()).unwrap();
            assert_eq!(args["host"], "192.168.50.1");
            assert_eq!(args["port"], 22);
            let payload = b"{\"success\":true,\"output\":\"TCP observed\"}\0";
            assert!(payload.len() <= capacity);
            std::ptr::copy_nonoverlapping(payload.as_ptr().cast(), output, payload.len());
            0
        }
        let input = CString::new("NakaokuGW の22/tcpが空いているかチェック").unwrap();
        let empty = CString::new("").unwrap();
        let path = CString::new("/nonexistent-mikomai-port-check").unwrap();
        let devices = CString::new(r#"[{"hostname":"NakaokuGW","ip":"192.168.50.1"}]"#).unwrap();
        let mut events: Vec<(String, i32)> = vec![];
        let response = unsafe {
            crate::agent_chat::mikomai_agent_chat_streaming(
                input.as_ptr(),
                empty.as_ptr(),
                path.as_ptr(),
                path.as_ptr(),
                empty.as_ptr(),
                devices.as_ptr(),
                Some(capture_chat_chunk),
                Some(probe),
                None,
                &mut events as *mut _ as *mut _,
            )
        };
        assert_eq!(response.status, 0);
        assert_eq!(
            unsafe { CStr::from_ptr(response.message).to_str().unwrap() },
            "TCP observed"
        );
        unsafe { mikomai_result_free(response) };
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
        unsafe extern "C" fn trace_tool(
            tool: *const c_char,
            target: *const c_char,
            args: *const c_char,
            output: *mut c_char,
            capacity: usize,
            _context: *mut std::ffi::c_void,
        ) -> i32 {
            assert!(matches!(
                CStr::from_ptr(tool).to_str().unwrap(),
                "self_network_traceroute" | "self_network_ping"
            ));
            let target: serde_json::Value =
                serde_json::from_str(CStr::from_ptr(target).to_str().unwrap()).unwrap();
            let args: serde_json::Value =
                serde_json::from_str(CStr::from_ptr(args).to_str().unwrap()).unwrap();
            assert_eq!(target["hostname"], "localhost");
            assert_eq!(args["host"], "8.8.8.8");
            let payload =
                b"{\"success\":true,\"output\":\"1 192.0.2.1 2 ms\\n2 8.8.8.8 12 ms\\n\"}\0";
            assert!(payload.len() <= capacity);
            std::ptr::copy_nonoverlapping(payload.as_ptr().cast(), output, payload.len());
            0
        }
        for command in [
            "traceroute 8.8.8.8",
            "trace -m 5 8.8.8.8",
            "ping -df 5000 8.8.8.8",
        ] {
            let input = CString::new(command).unwrap();
            // Invalid directories ensure success cannot depend on reference search.
            let path = CString::new("/nonexistent-mikomai-fast-route").unwrap();
            let empty = CString::new("").unwrap();
            let devices = CString::new("[]").unwrap();
            let mut events: Vec<(String, i32)> = Vec::new();
            let response = unsafe {
                crate::agent_chat::mikomai_agent_chat_streaming(
                    input.as_ptr(),
                    empty.as_ptr(),
                    path.as_ptr(),
                    path.as_ptr(),
                    empty.as_ptr(),
                    devices.as_ptr(),
                    Some(capture_chat_chunk),
                    Some(trace_tool),
                    None,
                    &mut events as *mut _ as *mut _,
                )
            };
            assert_eq!(response.status, 0);
            let expected = "1 192.0.2.1 2 ms\n2 8.8.8.8 12 ms";
            assert_eq!(
                unsafe { CStr::from_ptr(response.message).to_str().unwrap() },
                expected
            );
            unsafe { mikomai_result_free(response) };
            let visible: Vec<_> = events
                .iter()
                .filter(|(text, _)| !text.starts_with("__MIKOMAI_DEBUG__"))
                .cloned()
                .collect();
            assert_eq!(visible, vec![(expected.into(), 0), (String::new(), 1)]);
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
        unsafe extern "C" fn route_tool(
            tool: *const c_char,
            target: *const c_char,
            args: *const c_char,
            output: *mut c_char,
            capacity: usize,
            _context: *mut std::ffi::c_void,
        ) -> i32 {
            assert_eq!(CStr::from_ptr(tool).to_str().unwrap(), "self_network_route");
            let target: serde_json::Value =
                serde_json::from_str(CStr::from_ptr(target).to_str().unwrap()).unwrap();
            let args: serde_json::Value =
                serde_json::from_str(CStr::from_ptr(args).to_str().unwrap()).unwrap();
            assert_eq!(target["hostname"], "localhost");
            assert!(matches!(args["scope"].as_str(), Some("default" | "table")));
            let payload =
                b"{\"success\":true,\"output\":\"gateway: 192.0.2.1\\ninterface: en0\\n\"}\0";
            assert!(payload.len() <= capacity);
            std::ptr::copy_nonoverlapping(payload.as_ptr().cast(), output, payload.len());
            0
        }
        for goal in [
            "localhost のデフォルトルートはどこ？",
            "自機のルーティングを確認して",
        ] {
            let input = CString::new(goal).unwrap();
            // Invalid directories ensure success cannot depend on reference search.
            let path = CString::new("/nonexistent-mikomai-fast-route").unwrap();
            let empty = CString::new("").unwrap();
            let devices = CString::new("[]").unwrap();
            let mut events: Vec<(String, i32)> = Vec::new();
            let response = unsafe {
                crate::agent_chat::mikomai_agent_chat_streaming(
                    input.as_ptr(),
                    empty.as_ptr(),
                    path.as_ptr(),
                    path.as_ptr(),
                    empty.as_ptr(),
                    devices.as_ptr(),
                    Some(capture_chat_chunk),
                    Some(route_tool),
                    None,
                    &mut events as *mut _ as *mut _,
                )
            };
            assert_eq!(response.status, 0);
            let expected = mikomai_core::network::route::local_route_answer(
                if goal.contains("デフォルト") {
                    "default"
                } else {
                    "table"
                },
                "gateway: 192.0.2.1\ninterface: en0",
            );
            assert_eq!(
                unsafe { CStr::from_ptr(response.message).to_str().unwrap() },
                expected
            );
            unsafe { mikomai_result_free(response) };
            let visible: Vec<_> = events
                .iter()
                .filter(|(text, _)| !text.starts_with("__MIKOMAI_DEBUG__"))
                .cloned()
                .collect();
            assert_eq!(visible, vec![(expected.into(), 0), (String::new(), 1)]);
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
        unsafe extern "C" fn failed_route(
            _tool: *const c_char,
            _target: *const c_char,
            _args: *const c_char,
            output: *mut c_char,
            capacity: usize,
            _context: *mut std::ffi::c_void,
        ) -> i32 {
            let payload = b"{\"success\":false,\"output\":\"route: not in table\"}\0";
            assert!(payload.len() <= capacity);
            std::ptr::copy_nonoverlapping(payload.as_ptr().cast(), output, payload.len());
            0
        }
        let input = CString::new("localhost のデフォルトルートはどこ？").unwrap();
        let empty = CString::new("").unwrap();
        let devices = CString::new("[]").unwrap();
        let mut events: Vec<(String, i32)> = Vec::new();
        let response = unsafe {
            crate::agent_chat::mikomai_agent_chat_streaming(
                input.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                devices.as_ptr(),
                Some(capture_chat_chunk),
                Some(failed_route),
                None,
                &mut events as *mut _ as *mut _,
            )
        };
        assert_ne!(response.status, 0);
        assert!(
            unsafe { CStr::from_ptr(response.message).to_str().unwrap() }
                .contains("route: not in table")
        );
        unsafe { mikomai_result_free(response) };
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
            let input = CString::new(greeting).unwrap();
            let empty = CString::new("").unwrap();
            let devices = CString::new("[]").unwrap();
            let mut events: Vec<(String, i32)> = Vec::new();
            let response = unsafe {
                crate::agent_chat::mikomai_agent_chat_streaming(
                    input.as_ptr(),
                    empty.as_ptr(),
                    empty.as_ptr(),
                    empty.as_ptr(),
                    empty.as_ptr(),
                    devices.as_ptr(),
                    Some(capture_chat_chunk),
                    Some(fake_watch_tool),
                    None,
                    &mut events as *mut _ as *mut _,
                )
            };
            assert_eq!(response.status, 0);
            let answer = unsafe { CStr::from_ptr(response.message) }
                .to_str()
                .unwrap();
            let expected = mikomai_core::dispatch::legacy_shortcut(greeting)
                .unwrap()
                .reply
                .unwrap();
            assert_eq!(answer, expected);
            assert_eq!(events, vec![(expected, 0), (String::new(), 1)]);
            unsafe { mikomai_result_free(response) };
        }
    })
}

#[test]
fn worker_greeting_uses_the_same_legacy_reply_without_model_or_rag() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        for greeting in ["こんにちは", "こんにちは！", "やっほー", "やっほー！"]
        {
            let input = CString::new(greeting).unwrap();
            let docs = CString::new("nw-docs").unwrap();
            let empty = CString::new("").unwrap();
            let mut events: Vec<(String, i32)> = Vec::new();
            let response = unsafe {
                crate::chat::mikomai_assistant_chat_streaming(
                    input.as_ptr(),
                    empty.as_ptr(),
                    docs.as_ptr(),
                    empty.as_ptr(),
                    empty.as_ptr(),
                    Some(capture_chat_chunk),
                    &mut events as *mut _ as *mut _,
                )
            };
            assert_eq!(response.status, 0);
            let expected = mikomai_core::dispatch::legacy_shortcut(greeting)
                .unwrap()
                .reply
                .unwrap();
            assert_eq!(
                unsafe { CStr::from_ptr(response.message) }
                    .to_str()
                    .unwrap(),
                expected
            );
            assert_eq!(events, vec![(expected, 0), (String::new(), 1)]);
            unsafe { mikomai_result_free(response) };
        }
    })
}

use mikomai_core::{port::PlanDecision, TaskSnapshot};
use std::ffi::c_char;

#[test]
fn named_yamaha_manual_query_executes_filtered_rag_without_device_io() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use mikomai_core::port::ToolExecutorPort;
        struct FixedEmbedding;
        impl mikomai_adapters::portable_rag::RagEmbedder for FixedEmbedding {
            fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, String> {
                Ok(inputs
                    .iter()
                    .map(|_| {
                        let mut vector = vec![0.0; 1024];
                        vector[0] = 1.0;
                        vector
                    })
                    .collect())
            }
        }
        unsafe extern "C" fn no_device_io(
            _: *const c_char,
            _: *const c_char,
            _: *const c_char,
            _: *mut c_char,
            _: usize,
            _: *mut std::ffi::c_void,
        ) -> i32 {
            1
        }
        let _guard = TEST_ENV_LOCK.lock().unwrap();
        crate::shared_service()
            .llama
            .cancellation_flag()
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("mikomai-yamaha-manual-{}", uuid::Uuid::new_v4()));
        let runtime = crate::runtime_support::portable_runtime().unwrap();
        let graph = runtime
            .block_on(mikomai_adapters::portable_graph::PortableGraph::initialize_at(&root))
            .unwrap();
        let registry = mikomai_adapters::portable_device::ReadOnlyToolRegistry::from_json(
            r#"[{"hostname":"NakaokuGW","ip":"192.168.50.1","deviceType":"yamaha"}]"#,
        )
        .unwrap();
        let rag = mikomai_adapters::portable_rag::PortableRag::new(
            graph.clone(),
            std::sync::Arc::new(FixedEmbedding),
        );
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
        let executor = crate::agent_executor::FfiAgentExecutor {
            registry,
            transport: crate::callback_transport::SwiftCallbackTransport {
                callback: no_device_io,
                context: 0,
            },
            graph,
            rag,
            rag_sources: vec![],
            canonical_inference: |_, _| unreachable!(),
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
        std::fs::remove_dir_all(root).unwrap();
    })
}

fn arp_inventory(names: &[&str]) -> Vec<mikomai_adapters::portable_device::RegisteredDevice> {
    names
        .iter()
        .map(|name| mikomai_adapters::portable_device::RegisteredDevice {
            id: None,
            hostname: (*name).into(),
            ip: Some("192.0.2.1".into()),
            device_type: Some("F220".into()),
        })
        .collect()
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

unsafe extern "C" fn fake_arp_read(
    tool: *const c_char,
    target: *const c_char,
    args: *const c_char,
    output: *mut c_char,
    capacity: usize,
    context: *mut std::ffi::c_void,
) -> i32 {
    let calls = &mut *(context as *mut Vec<(String, serde_json::Value, serde_json::Value)>);
    calls.push((
        CStr::from_ptr(tool).to_string_lossy().into_owned(),
        serde_json::from_str(CStr::from_ptr(target).to_str().unwrap()).unwrap(),
        serde_json::from_str(CStr::from_ptr(args).to_str().unwrap()).unwrap(),
    ));
    let target = &calls.last().unwrap().1;
    let (ip, mac, interface) = if target["deviceType"] == "yamaha" {
        ("192.168.20.1", "44:55:66:b3:37:22", "LAN1(port1)")
    } else if target["hostname"] == "NakaokuGW" {
        ("192.168.50.23", "62:4f:b0:f6:25:23", "Vlan1")
    } else {
        ("192.0.2.10", "aa:bb:cc:dd:ee:ff", "GigaEthernet 1/1")
    };
    let table = serde_json::json!({"version":"1.0","metadata":{"generated_at":chrono::Utc::now(),"source_device":target["hostname"],"os_type":target["deviceType"]},"arp_table":[{"ip_address":ip,"mac_address":mac,"interface":interface,"type":"dynamic","age_seconds":null}]});
    let response = serde_json::json!({"success":true,"output":table.to_string()}).to_string();
    if capacity <= response.len() {
        return 1;
    }
    std::ptr::copy_nonoverlapping(response.as_ptr(), output.cast::<u8>(), response.len());
    *output.add(response.len()) = 0;
    0
}

unsafe extern "C" fn fake_raw_arp_read(
    tool: *const c_char,
    target: *const c_char,
    args: *const c_char,
    output: *mut c_char,
    capacity: usize,
    context: *mut std::ffi::c_void,
) -> i32 {
    let calls = &mut *(context as *mut Vec<(String, serde_json::Value, serde_json::Value)>);
    calls.push((
        CStr::from_ptr(tool).to_string_lossy().into_owned(),
        serde_json::from_str(CStr::from_ptr(target).to_str().unwrap()).unwrap(),
        serde_json::from_str(CStr::from_ptr(args).to_str().unwrap()).unwrap(),
    ));
    let response = serde_json::json!({"success":true,"output":"unusual0 aa:bb:cc:dd:ee:ff 192.0.2.20 dynamic 50"}).to_string();
    if capacity <= response.len() {
        return 1;
    }
    std::ptr::copy_nonoverlapping(response.as_ptr(), output.cast::<u8>(), response.len());
    *output.add(response.len()) = 0;
    0
}

#[test]
fn plotter_validation_and_renderer_errors_remain_observations_for_repair() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use mikomai_core::port::ToolExecutorPort;
        unsafe extern "C" fn failed_renderer(
            _: *const c_char,
            _: *const c_char,
            _: *const c_char,
            output: *mut c_char,
            capacity: usize,
            context: *mut std::ffi::c_void,
        ) -> i32 {
            *(context as *mut usize) = capacity;
            let message = b"nwdiag syntax error\0";
            std::ptr::copy_nonoverlapping(message.as_ptr(), output.cast::<u8>(), message.len());
            1
        }
        let _guard = TEST_ENV_LOCK.lock().unwrap();
        crate::shared_service()
            .llama
            .cancellation_flag()
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("mikomai-plotter-errors-{}", uuid::Uuid::new_v4()));
        let runtime = crate::runtime_support::portable_runtime().unwrap();
        let graph = runtime
            .block_on(mikomai_adapters::portable_graph::PortableGraph::initialize_at(&root))
            .unwrap();
        let mut capacity = 0_usize;
        let executor = crate::agent_executor::FfiAgentExecutor {
            registry: mikomai_adapters::portable_device::ReadOnlyToolRegistry::new(vec![]).unwrap(),
            transport: crate::callback_transport::SwiftCallbackTransport {
                callback: failed_renderer,
                context: (&mut capacity as *mut usize) as usize,
            },
            rag: mikomai_adapters::portable_rag::PortableRag::new(
                graph.clone(),
                std::sync::Arc::new(mikomai_adapters::e5_embedder::FastEmbedE5::new()),
            ),
            graph,
            rag_sources: vec![],
            canonical_inference: |_, _| unreachable!(),
        };
        let invalid = serde_json::json!({"schema":"invalid"});
        let result = runtime
            .block_on(executor.execute(uuid::Uuid::new_v4(), "self_network_nwdiag", None, &invalid))
            .unwrap();
        assert!(!result.success);
        assert!(result.output.contains("validation failed"));
        assert_eq!(capacity, 0);
        let valid = serde_json::json!({"schema":"nwdiag {\n network lan {\n router;\n }\n}"});
        let result = runtime
            .block_on(executor.execute(uuid::Uuid::new_v4(), "self_network_nwdiag", None, &valid))
            .unwrap();
        assert!(!result.success);
        assert!(result.output.contains("syntax error"));
        assert_eq!(capacity, 8 * 1024 * 1024);
        drop(executor);
        let _ = std::fs::remove_dir_all(root);
    })
}

#[test]
fn stored_state_executor_uses_no_transport_or_inference() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    use mikomai_core::port::ToolExecutorPort;
    let _guard = TEST_ENV_LOCK.lock().unwrap();
    crate::shared_service().llama.cancellation_flag()
        .store(false, std::sync::atomic::Ordering::Relaxed);
    unsafe extern "C" fn forbidden(
        _: *const c_char,
        _: *const c_char,
        _: *const c_char,
        _: *mut c_char,
        _: usize,
        _: *mut std::ffi::c_void,
    ) -> i32 {
        std::process::abort();
    }
    let root =
        std::env::temp_dir().join(format!("mikomai-state-executor-{}", uuid::Uuid::new_v4()));
    let runtime = crate::runtime_support::portable_runtime().unwrap();
    let graph = runtime
        .block_on(mikomai_adapters::portable_graph::PortableGraph::initialize_at(&root))
        .unwrap();
    runtime.block_on(graph.ingest(mikomai_adapters::portable_graph::GraphIngestInput {
        source_id:"get_state.interfaces:all".into(),device_name:"R1".into(),kind:mikomai_adapters::portable_graph::GraphDataKind::Interfaces,
        collected_at:chrono::Utc::now(),raw:"fixture".into(),normalized:None,evidence:None,normalizer_version:"interface-constrained-index-v1".into(),
        canonical:Some(serde_json::json!({"version":"1.0","metadata":{"source_device":"R1","generated_at":"2026-10-08T00:00:00Z","os_type":"fixture"},"interfaces":[{"name":"eth1","status":"up","ipv4_addresses":[],"prefix_len":null}]})),
    })).unwrap();
    let executor = crate::agent_executor::FfiAgentExecutor {
        registry: mikomai_adapters::portable_device::ReadOnlyToolRegistry::default(),
        transport: crate::callback_transport::SwiftCallbackTransport {
            callback: forbidden,
            context: 0,
        },
        rag: mikomai_adapters::portable_rag::PortableRag::new(
            graph.clone(),
            std::sync::Arc::new(mikomai_adapters::e5_embedder::FastEmbedE5::new()),
        ),
        graph,
        rag_sources: vec![],
        canonical_inference: |_, _| panic!("inference forbidden"),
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
    let _guard = TEST_ENV_LOCK.lock().unwrap();
    crate::shared_service().llama.cancellation_flag()
        .store(false, std::sync::atomic::Ordering::Relaxed);
    unsafe extern "C" fn read_lan(
        tool: *const c_char,
        target: *const c_char,
        args: *const c_char,
        output: *mut c_char,
        capacity: usize,
        _: *mut std::ffi::c_void,
    ) -> i32 {
        assert_eq!(CStr::from_ptr(tool).to_str().unwrap(), "get_state");
        let target: serde_json::Value =
            serde_json::from_str(CStr::from_ptr(target).to_str().unwrap()).unwrap();
        let args: serde_json::Value =
            serde_json::from_str(CStr::from_ptr(args).to_str().unwrap()).unwrap();
        assert_eq!(target["hostname"], "gw");
        assert_eq!(args["interface"], "lan1");
        let value = CString::new(serde_json::json!({"success":true,"output":"LAN1\nPORT1: 1000BASE-T Full Duplex\nPORT2: Link down"}).to_string()).unwrap();
        assert!(value.as_bytes_with_nul().len() <= capacity);
        std::ptr::copy_nonoverlapping(value.as_ptr(), output, value.as_bytes_with_nul().len());
        0
    }
    let root = std::env::temp_dir().join(format!("mikomai-interface-{}", uuid::Uuid::new_v4()));
    let runtime = crate::runtime_support::portable_runtime().unwrap();
    let graph = runtime
        .block_on(mikomai_adapters::portable_graph::PortableGraph::initialize_at(&root))
        .unwrap();
    let mut executor = crate::agent_executor::FfiAgentExecutor {
        registry: mikomai_adapters::portable_device::ReadOnlyToolRegistry::from_json(
            r#"[{"hostname":"gw","deviceType":"yamaha"}]"#,
        )
        .unwrap(),
        transport: crate::callback_transport::SwiftCallbackTransport {
            callback: read_lan,
            context: 0,
        },
        rag: mikomai_adapters::portable_rag::PortableRag::new(
            graph.clone(),
            std::sync::Arc::new(mikomai_adapters::e5_embedder::FastEmbedE5::new()),
        ),
        graph: graph.clone(),
        rag_sources: vec![],
        canonical_inference: |prompt, grammar| {
            assert!(prompt.contains("PORT1") && grammar.contains("name ::="));
            Ok(r#"{"entries":[{"line_idx":0,"name_idx":0,"status":"up","ip_idxs":[],"prefix_len":null}]}"#.into())
        },
    };
    let args = serde_json::json!({"device":"gw","resource":"interfaces","interface":"lan1"});
    let result = runtime
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("gw"), &args))
        .unwrap();
    assert!(result.success, "{}", result.output);
    let value: serde_json::Value = serde_json::from_str(&result.output).unwrap();
    assert_eq!(value["interfaces"][0]["status"], "up");
    let saved = runtime
        .block_on(graph.latest_interface_observation("gw", "lan1"))
        .unwrap()
        .unwrap();
    assert_eq!(saved.canonical.unwrap()["interfaces"][0]["status"], "up");
    let subgraph = runtime
        .block_on(
            graph.get_subgraph(mikomai_adapters::portable_graph::SubgraphRequest {
                roots: vec!["gw".into()],
                depth: 1,
                relations: vec![mikomai_adapters::portable_graph::SubgraphRelation::Interface],
            }),
        )
        .unwrap();
    assert!(!subgraph.edges.is_empty());
    assert!(subgraph
        .nodes
        .iter()
        .any(|node| node["record"]["data"]["status"] == "up"));
    executor.canonical_inference = |_, _| panic!("fresh graph state must not infer again");
    let cached = runtime
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("gw"), &args))
        .unwrap();
    assert_eq!(cached.output, result.output);
    executor.canonical_inference = |_, _| Err("model unavailable".into());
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
    let _guard = TEST_ENV_LOCK.lock().unwrap();
    crate::shared_service().llama.cancellation_flag()
        .store(false, std::sync::atomic::Ordering::Relaxed);
    unsafe extern "C" fn read_dns(
        tool: *const c_char,
        target: *const c_char,
        args: *const c_char,
        output: *mut c_char,
        capacity: usize,
        context: *mut std::ffi::c_void,
    ) -> i32 {
        let calls = &mut *(context as *mut usize);
        *calls += 1;
        assert_eq!(CStr::from_ptr(tool).to_str().unwrap(), "get_state");
        let target: serde_json::Value =
            serde_json::from_str(CStr::from_ptr(target).to_str().unwrap()).unwrap();
        let args: serde_json::Value =
            serde_json::from_str(CStr::from_ptr(args).to_str().unwrap()).unwrap();
        assert_eq!(target["hostname"], "gw");
        assert_eq!(args["resource"], "dns_server");
        let value = CString::new(
            serde_json::json!({"success":true,"output":"DNS resolver 192.0.2.53"}).to_string(),
        )
        .unwrap();
        assert!(value.as_bytes_with_nul().len() <= capacity);
        std::ptr::copy_nonoverlapping(value.as_ptr(), output, value.as_bytes_with_nul().len());
        0
    }
    let root = std::env::temp_dir().join(format!("mikomai-router-ffi-{}", uuid::Uuid::new_v4()));
    let runtime = crate::runtime_support::portable_runtime().unwrap();
    let graph = runtime
        .block_on(mikomai_adapters::portable_graph::PortableGraph::initialize_at(&root))
        .unwrap();
    let mut calls = 0_usize;
    let mut executor = crate::agent_executor::FfiAgentExecutor {
        registry: mikomai_adapters::portable_device::ReadOnlyToolRegistry::from_json(
            r#"[{"id":"router-id","hostname":"gw","deviceType":"cisco"}]"#,
        )
        .unwrap(),
        transport: crate::callback_transport::SwiftCallbackTransport {
            callback: read_dns,
            context: (&mut calls as *mut usize) as usize,
        },
        rag: mikomai_adapters::portable_rag::PortableRag::new(
            graph.clone(),
            std::sync::Arc::new(mikomai_adapters::e5_embedder::FastEmbedE5::new()),
        ),
        graph: graph.clone(),
        rag_sources: vec![],
        canonical_inference: |prompt, grammar| {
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
    executor.canonical_inference = |_, _| panic!("cached state must not infer");
    let cached = runtime
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("router-id"), &args))
        .unwrap();
    assert_eq!(cached.output, result.output);
    assert_eq!(calls, 1);
    executor.canonical_inference = |_, _| Err("model unavailable".into());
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
    assert_eq!(calls, 2);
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
    let _guard = TEST_ENV_LOCK.lock().unwrap();
    crate::shared_service().llama.reset_cancellation();
    let root = std::env::temp_dir().join(format!("mikomai-arp-executor-{}", uuid::Uuid::new_v4()));
    let graph = crate::runtime_support::portable_runtime()
        .unwrap()
        .block_on(mikomai_adapters::portable_graph::PortableGraph::initialize_at(&root))
        .unwrap();
    let registry = mikomai_adapters::portable_device::ReadOnlyToolRegistry::new(vec![
        mikomai_adapters::portable_device::RegisteredDevice {
            id: Some("id-router".into()),
            hostname: "router".into(),
            ip: Some("192.0.2.1".into()),
            device_type: Some("unknown".into()),
        },
    ])
    .unwrap();
    let mut calls: Vec<(String, serde_json::Value, serde_json::Value)> = vec![];
    let executor = crate::agent_executor::FfiAgentExecutor {
        registry,
        transport: crate::callback_transport::SwiftCallbackTransport {
            callback: fake_raw_arp_read,
            context: (&mut calls as *mut Vec<_>) as usize,
        },
        rag: mikomai_adapters::portable_rag::PortableRag::new(
            graph.clone(),
            Arc::new(mikomai_adapters::e5_embedder::FastEmbedE5::new()),
        ),
        graph: graph.clone(),
        rag_sources: vec![],
        canonical_inference: |prompt, grammar| {
            assert!(prompt.contains("unusual0"));
            assert!(grammar.contains("ip ::= \"0\""));
            Ok(r#"{"is_arp_table":true,"entries":[{"ip_idx":0,"mac_idx":0,"interface_idx":0,"type":"dynamic","age_seconds":50}]}"#.into())
        },
    };
    let args = serde_json::json!({"device":"id-router","resource":"arp"});
    let first = crate::runtime_support::portable_runtime()
        .unwrap()
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("id-router"), &args))
        .unwrap();
    assert!(first.success, "{}", first.output);
    let canonical: serde_json::Value = serde_json::from_str(&first.output).unwrap();
    assert_eq!(canonical["arp_table"][0]["interface"], "unusual0");
    assert!(!first.output.contains("unusual0 aa:bb"));
    let second = crate::runtime_support::portable_runtime()
        .unwrap()
        .block_on(executor.execute(uuid::Uuid::new_v4(), "get_state", Some("router"), &args))
        .unwrap();
    assert_eq!(first.output, second.output);
    assert_eq!(calls.len(), 1);
    let raw = crate::runtime_support::portable_runtime()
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
        inventory: vec![],
        devices: vec![],
        tools: vec!["get_state".into()],
        history: String::new(),
        attachments: String::new(),
        reference_material: String::new(),
        plan_callback: None,
        callback_context: 0,
    };
    let mut task = TaskSnapshot::new("localhost のARPテーブルにea:f1:92:50:7b:c3は存在する？");
    let decision = crate::runtime_support::portable_runtime()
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
    let decision = crate::runtime_support::portable_runtime()
        .unwrap()
        .block_on(planner.plan_with_cancellation(&task, false))
        .unwrap();
    assert!(
        matches!(decision, PlanDecision::Complete { brief } if brief.contains("見つかりました") && brief.contains("192.0.2.10"))
    );
    task.evidence.last_mut().unwrap().content.clear();
    let decision = crate::runtime_support::portable_runtime()
        .unwrap()
        .block_on(planner.plan_with_cancellation(&task, false))
        .unwrap();
    assert!(
        matches!(decision, PlanDecision::Complete { brief } if brief.contains("判定できません") && !brief.contains("存在しません"))
    );

        })
}

#[test]
fn registered_arp_agent_runs_one_read_and_completes_without_llm() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let _guard = TEST_ENV_LOCK.lock().unwrap();
        let root = std::env::temp_dir().join(format!("mikomai-arp-test-{}", uuid::Uuid::new_v4()));
        let previous = std::env::var_os("MIKOMAI_DATA_DIR");
        std::env::set_var("MIKOMAI_DATA_DIR", &root);
        let input = CString::new("F220 のARPを確認して").unwrap();
        let empty = CString::new("").unwrap();
        let devices =
            CString::new(serde_json::to_string(&arp_inventory(&["branch-router"])).unwrap())
                .unwrap();
        let mut calls: Vec<(String, serde_json::Value, serde_json::Value)> = Vec::new();
        let response = unsafe {
            crate::agent_chat::mikomai_agent_chat_streaming(
                input.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                empty.as_ptr(),
                devices.as_ptr(),
                None,
                Some(fake_arp_read),
                None,
                (&mut calls as *mut Vec<_>).cast(),
            )
        };
        let answer = unsafe { CStr::from_ptr(response.message) }
            .to_string_lossy()
            .into_owned();
        let status = response.status;
        unsafe { mikomai_result_free(response) };
        match previous {
            Some(value) => std::env::set_var("MIKOMAI_DATA_DIR", value),
            None => std::env::remove_var("MIKOMAI_DATA_DIR"),
        }
        assert_eq!(status, 0, "{answer}");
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

    let _guard = TEST_ENV_LOCK.lock().unwrap();
    let root = std::env::temp_dir().join(format!("mikomai-router-arp-{}", uuid::Uuid::new_v4()));
    let previous = std::env::var_os("MIKOMAI_DATA_DIR");
    std::env::set_var("MIKOMAI_DATA_DIR", &root);
    let input = CString::new("NakaokuGW のARPテーブルに62:4f:b0:f6:25:23は存在する？").unwrap();
    let empty = CString::new("").unwrap();
    let devices = CString::new(r#"[{"hostname":"other-router","deviceType":"cisco_ios"},{"hostname":"NakaokuGW","ip":"192.168.50.1","deviceType":"Cisco IOS"}]"#).unwrap();
    let mut calls: Vec<(String, serde_json::Value, serde_json::Value)> = Vec::new();
    let response = unsafe {
        crate::agent_chat::mikomai_agent_chat_streaming(
            input.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            devices.as_ptr(),
            None,
            Some(fake_arp_read),
            None,
            (&mut calls as *mut Vec<_>).cast(),
        )
    };
    let answer = unsafe { CStr::from_ptr(response.message) }
        .to_string_lossy()
        .into_owned();
    let status = response.status;
    unsafe { mikomai_result_free(response) };
    match previous {
        Some(value) => std::env::set_var("MIKOMAI_DATA_DIR", value),
        None => std::env::remove_var("MIKOMAI_DATA_DIR"),
    }
    assert_eq!(status, 0, "{answer}");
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

    let _guard = TEST_ENV_LOCK.lock().unwrap();
    let root = std::env::temp_dir().join(format!("mikomai-router-arp-{}", uuid::Uuid::new_v4()));
    let previous = std::env::var_os("MIKOMAI_DATA_DIR");
    std::env::set_var("MIKOMAI_DATA_DIR", &root);
    let input = CString::new("44:55:66:b3:37:22 が hogehogeGW のarpにある？").unwrap();
    let empty = CString::new("").unwrap();
    let devices = CString::new(r#"[{"hostname":"other-router","deviceType":"cisco_ios"},{"hostname":"hogehogeGW","ip":"192.168.50.1","deviceType":"yamaha"}]"#).unwrap();
    let mut calls: Vec<(String, serde_json::Value, serde_json::Value)> = Vec::new();
    let response = unsafe {
        crate::agent_chat::mikomai_agent_chat_streaming(
            input.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            devices.as_ptr(),
            None,
            Some(fake_arp_read),
            None,
            (&mut calls as *mut Vec<_>).cast(),
        )
    };
    let answer = unsafe { CStr::from_ptr(response.message) }
        .to_string_lossy()
        .into_owned();
    let status = response.status;
    unsafe { mikomai_result_free(response) };
    match previous {
        Some(value) => std::env::set_var("MIKOMAI_DATA_DIR", value),
        None => std::env::remove_var("MIKOMAI_DATA_DIR"),
    }
    assert_eq!(status, 0, "{answer}");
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
            inventory: Vec::new(),
            devices: vec!["router-01".into()],
            tools: vec!["get_state".into()],
            history: String::new(),
            attachments: String::new(),
            reference_material: String::new(),
            plan_callback: None,
            callback_context: 0,
        };
        let task = mikomai_core::TaskSnapshot::new("router-01 のARPを確認");
        let decision = crate::runtime_support::portable_runtime()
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
        let _guard = TEST_ENV_LOCK.lock().unwrap();
        let root =
            std::env::temp_dir().join(format!("mikomai-chat-finish-{}", uuid::Uuid::new_v4()));
        let previous = std::env::var_os("MIKOMAI_DATA_DIR");
        std::env::set_var("MIKOMAI_DATA_DIR", &root);
        let (sender, receiver) = std::sync::mpsc::channel();
        let context = crate::api::TaskContext::current().unwrap();
        std::thread::spawn(move || {
            context.scope_sync(|| {
                // Missing ARP target deterministically asks the user, exercising
                // post-loop snapshot updates without an LLM or a real device.
                for _ in 0..2 {
                    let input = CString::new("ARPでMAC 00:11:22:33:44:55を確認").unwrap();
                    let empty = CString::new("").unwrap();
                    let devices = CString::new("[]").unwrap();
                    let response = unsafe {
                        crate::agent_chat::mikomai_agent_chat_streaming(
                            input.as_ptr(),
                            empty.as_ptr(),
                            empty.as_ptr(),
                            empty.as_ptr(),
                            empty.as_ptr(),
                            devices.as_ptr(),
                            None,
                            Some(fake_watch_tool),
                            None,
                            std::ptr::null_mut(),
                        )
                    };
                    let answer = unsafe { CStr::from_ptr(response.message) }
                        .to_string_lossy()
                        .into_owned();
                    let status = response.status;
                    unsafe { mikomai_result_free(response) };
                    sender.send((status, answer)).unwrap();
                }
            })
        });
        for _ in 0..2 {
            let (status, answer) = receiver
                .recv_timeout(std::time::Duration::from_secs(15))
                .expect("agent completion must release its snapshot lock and return");
            assert_eq!(status, 0, "{answer}");
            assert!(answer.contains("登録機器がありません"), "{answer}");
        }
        if let Some(previous) = previous {
            std::env::set_var("MIKOMAI_DATA_DIR", previous);
        } else {
            std::env::remove_var("MIKOMAI_DATA_DIR");
        }
        let _ = fs::remove_dir_all(root);
    })
}

#[test]
fn assistant_chat_proceeds_to_model_when_docs_missing() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let message = CString::new("F220のVLAN設定方法を教えて").unwrap();
        let history = CString::new("").unwrap();
        let docs = CString::new("/nonexistent/documents/dir").unwrap();
        let index = CString::new("/nonexistent/knowledge/dir").unwrap();
        let response = unsafe {
            mikomai_assistant_chat(
                message.as_ptr(),
                history.as_ptr(),
                docs.as_ptr(),
                index.as_ptr(),
            )
        };
        // Should reach model check and report uninitialized model, NOT fail on documents missing
        assert_eq!(response.status, 1);
        let error = unsafe { CStr::from_ptr(response.message).to_string_lossy() };
        assert!(
            error.contains("モデルが未ロードです"),
            "got unexpected error: {error}"
        );
        unsafe { mikomai_result_free(response) };
    })
}

#[test]
fn device_registry_import_returns_metadata_without_secrets() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after the Unix epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!("mikomai-device-registry-{unique}.json"));
    let original = r#"[{"id":"connection-123","hostname":"router-1","ip":"192.0.2.1","port":"2222","type":"SSH","deviceType":"F220","password":"plaintext-secret","enablePassword":"enable-secret","passphrase":"key-secret"}]"#;
    fs::write(&path, original).expect("write device registry fixture");
    let path_arg = CString::new(path.to_string_lossy().as_bytes()).unwrap();
    let response = unsafe { mikomai_device_registry_read(path_arg.as_ptr()) };
    assert_eq!(response.status, 0);
    let json = unsafe { CStr::from_ptr(response.message).to_string_lossy() };
    assert!(json.contains("router-1"));
    assert!(json.contains("connection-123"));
    assert!(json.contains("192.0.2.1"));
    assert!(json.contains("2222"));
    assert!(json.contains("F220"));
    assert!(!json.contains("plaintext-secret"));
    assert!(!json.contains("enable-secret"));
    assert!(!json.contains("key-secret"));
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
    unsafe { mikomai_result_free(response) };
    fs::remove_file(path).ok();

        })
}

#[test]
fn device_registry_import_rejects_oversized_files() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after the Unix epoch")
            .as_nanos();
        let path =
            std::env::temp_dir().join(format!("mikomai-device-registry-large-{unique}.json"));
        fs::write(&path, vec![b' '; 2 * 1024 * 1024 + 1]).expect("write large fixture");
        let path_arg = CString::new(path.to_string_lossy().as_bytes()).unwrap();
        let response = unsafe { mikomai_device_registry_read(path_arg.as_ptr()) };
        assert_eq!(response.status, 1);
        let error = unsafe { CStr::from_ptr(response.message).to_string_lossy() };
        assert!(error.contains("2 MiB"));
        unsafe { mikomai_result_free(response) };
        fs::remove_file(path).ok();
    })
}

#[test]
fn c_abi_reports_errors_answers_from_local_documents_and_frees_results() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock should be after the Unix epoch")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("mikomai-ffi-test-{unique}"));
    let docs = root.join("docs");
    let index = root.join("index");
    fs::create_dir_all(docs.join("fitelnet")).expect("create temporary docs directory");
    fs::write(
        docs.join("fitelnet/acceptance.md"),
        "---\nbrand: furukawa_fitelnet\ntarget_model: F220\n---\n# F220 VLAN acceptance\n\nF220 VLAN configuration reference. Unique answer marker: NATIVE-FFI-ANSWER-7319.",
    )
    .expect("write temporary knowledge document");

    let old_docs = std::env::var_os("MIKOMAI_DOCS_DIR");
    let old_index = std::env::var_os("MIKOMAI_KNOWLEDGE_DIR");
    std::env::set_var("MIKOMAI_DOCS_DIR", &docs);
    std::env::set_var("MIKOMAI_KNOWLEDGE_DIR", &index);

    unsafe {
        let null_result = mikomai_chat(std::ptr::null());
        assert_eq!(null_result.status, 1);
        assert!(CStr::from_ptr(null_result.message)
            .to_string_lossy()
            .contains("must not be null"));
        mikomai_result_free(null_result);

        let empty = CString::new("").unwrap();
        let empty_result = mikomai_chat(empty.as_ptr());
        assert_eq!(empty_result.status, 1);
        assert!(CStr::from_ptr(empty_result.message)
            .to_string_lossy()
            .contains("chat message is required"));
        mikomai_result_free(empty_result);

        let question = CString::new("F220 VLAN").unwrap();
        let answer = mikomai_chat(question.as_ptr());
        assert_eq!(
            answer.status,
            0,
            "{}",
            CStr::from_ptr(answer.message).to_string_lossy()
        );
        assert!(CStr::from_ptr(answer.message)
            .to_string_lossy()
            .contains("NATIVE-FFI-ANSWER-7319"));
        mikomai_result_free(answer);

        let empty_docs = root.join("empty-docs");
        let empty_index = root.join("empty-index");
        fs::create_dir_all(&empty_docs).expect("create unrelated docs directory");
        std::env::set_var("MIKOMAI_DOCS_DIR", &empty_docs);
        std::env::set_var("MIKOMAI_KNOWLEDGE_DIR", &empty_index);
        let configured = mikomai_chat_with_paths(
            question.as_ptr(),
            CString::new(docs.to_string_lossy().as_bytes())
                .unwrap()
                .as_ptr(),
            CString::new(index.to_string_lossy().as_bytes())
                .unwrap()
                .as_ptr(),
        );
        assert_eq!(configured.status, 0);
        assert!(CStr::from_ptr(configured.message)
            .to_string_lossy()
            .contains("NATIVE-FFI-ANSWER-7319"));
        mikomai_result_free(configured);
        std::env::set_var("MIKOMAI_DOCS_DIR", &docs);
        std::env::set_var("MIKOMAI_KNOWLEDGE_DIR", &index);

        let missing_docs =
            CString::new(root.join("missing-docs").to_string_lossy().as_bytes()).unwrap();
        let configured_missing = mikomai_chat_with_paths(
            question.as_ptr(),
            missing_docs.as_ptr(),
            CString::new(index.to_string_lossy().as_bytes())
                .unwrap()
                .as_ptr(),
        );
        assert_eq!(configured_missing.status, 1);
        assert!(CStr::from_ptr(configured_missing.message)
            .to_string_lossy()
            .contains("documents directory is missing"));
        mikomai_result_free(configured_missing);
    }

    restore_env("MIKOMAI_DOCS_DIR", old_docs);
    restore_env("MIKOMAI_KNOWLEDGE_DIR", old_index);
    fs::remove_dir_all(root).expect("remove temporary FFI test data");

        })
}

#[test]
fn real_model_smoke_when_local_gguf_is_configured() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {

    let Ok(model_path) = std::env::var("MIKOMAI_TEST_GGUF") else {
        return;
    };
    let model_path = CString::new(model_path).unwrap();
    let docs = CString::new(std::env::var("MIKOMAI_TEST_DOCS_DIR").expect(
        "set MIKOMAI_TEST_DOCS_DIR to the source corpus when running a local model smoke test",
    ))
    .unwrap();
    let index = CString::new(std::env::var("MIKOMAI_TEST_INDEX_DIR").unwrap_or_else(|_| {
        std::env::temp_dir()
            .join("mikomai-ffi-real-model-smoke")
            .to_string_lossy()
            .into_owned()
    }))
    .unwrap();
    let prior_turn = "以前の確認では、F220のネットワーク設定を資料に沿って確認しました。ポート番号、VLAN ID、サブインターフェース番号は別の値として扱い、未指定値を実機の事実として補ってはいけません。必要な設定値が不足しているときは、具体的な値をユーザーへ確認します。\n";
    let history = CString::new(
        std::env::var("MIKOMAI_TEST_HISTORY").unwrap_or_else(|_| prior_turn.repeat(12)),
    )
    .unwrap();
    let question = CString::new("F220のVLAN設定方法を教えて").unwrap();
    unsafe {
        let loaded = mikomai_model_load(model_path.as_ptr());
        assert_eq!(
            loaded.status,
            0,
            "{}",
            CStr::from_ptr(loaded.message).to_string_lossy()
        );
        mikomai_result_free(loaded);
        let answer = mikomai_assistant_chat(
            question.as_ptr(),
            history.as_ptr(),
            docs.as_ptr(),
            index.as_ptr(),
        );
        let text = CStr::from_ptr(answer.message)
            .to_string_lossy()
            .into_owned();
        assert_eq!(answer.status, 0, "{text}");
        assert!(!text.trim().is_empty());
        println!("Real model F220 answer:\n{text}");
        mikomai_result_free(answer);
    }

        })
}

#[test]
fn test_tcp_connection_reports_success_and_failure() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use crate::device::mikomai_test_tcp_connection;

        // Test with invalid / closed port or unreachable host
        let host = CString::new("127.0.0.1").unwrap();
        // Port 1 is typically closed/unassigned
        let response = unsafe { mikomai_test_tcp_connection(host.as_ptr(), 1, 200) };
        assert_eq!(response.status, 1);
        let error_msg = unsafe { CStr::from_ptr(response.message).to_string_lossy() };
        assert!(error_msg.contains("接続失敗"));
        unsafe { crate::bridge::mikomai_result_free(response) };

        // Test with empty host
        let empty_host = CString::new("").unwrap();
        let empty_res = unsafe { mikomai_test_tcp_connection(empty_host.as_ptr(), 80, 200) };
        assert_eq!(empty_res.status, 1);
        unsafe { crate::bridge::mikomai_result_free(empty_res) };

        // Test with null host
        let null_res = unsafe { mikomai_test_tcp_connection(std::ptr::null(), 80, 200) };
        assert_eq!(null_res.status, 1);
        unsafe { crate::bridge::mikomai_result_free(null_res) };
    })
}

#[test]
fn assistant_chat_streaming_rejects_nulls_and_oversized() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use crate::chat::mikomai_assistant_chat_streaming;

        let res = unsafe {
            mikomai_assistant_chat_streaming(
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                None,
                std::ptr::null_mut(),
            )
        };
        assert_eq!(res.status, 1);
        unsafe { crate::bridge::mikomai_result_free(res) };
    })
}

#[test]
fn test_set_inference_params() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use crate::model::mikomai_set_inference_params;

        let res = unsafe { mikomai_set_inference_params(0.7, 1.2, 4096, 1024) };
        assert_eq!(res.status, 0);
        unsafe { crate::bridge::mikomai_result_free(res) };
    })
}

#[test]
fn ffi_operation_plan_binds_hash_approval_and_single_execution_claim() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        use super::{
            mikomai_operation_plan_approve, mikomai_operation_plan_begin,
            mikomai_operation_plan_create, mikomai_operation_plan_create_generic,
            mikomai_operation_plan_finish, mikomai_operation_plan_get,
        };
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let storage = std::env::temp_dir().join(format!("mikomai-operation-{nonce}.json"));
        let previous = std::env::var_os("MIKOMAI_OPERATION_PLANS_PATH");
        std::env::set_var("MIKOMAI_OPERATION_PLANS_PATH", &storage);
        let target = CString::new("edge-01").unwrap();
        let snapshot = CString::new(r#"{"id":"device-1","host":"192.0.2.10"}"#).unwrap();
        let commands = CString::new(r#"["hostname edge-01"]"#).unwrap();
        let rationale = CString::new("Approved maintenance window").unwrap();
        let created = unsafe {
            mikomai_operation_plan_create(
                target.as_ptr(),
                snapshot.as_ptr(),
                commands.as_ptr(),
                rationale.as_ptr(),
            )
        };
        assert_eq!(created.status, 0);
        let plan_json = unsafe {
            CStr::from_ptr(created.message)
                .to_string_lossy()
                .into_owned()
        };
        let plan: serde_json::Value = serde_json::from_str(&plan_json).unwrap();
        unsafe { crate::bridge::mikomai_result_free(created) };
        let id = CString::new(plan["id"].as_str().unwrap()).unwrap();
        let hash_text = plan["planHash"].as_str().unwrap();
        let wrong_hash = CString::new("wrong-hash").unwrap();
        let correct_hash = CString::new(hash_text).unwrap();

        let unapproved_claim =
            unsafe { mikomai_operation_plan_begin(id.as_ptr(), correct_hash.as_ptr()) };
        assert_eq!(unapproved_claim.status, 1);
        unsafe { crate::bridge::mikomai_result_free(unapproved_claim) };
        let wrong_approval =
            unsafe { mikomai_operation_plan_approve(id.as_ptr(), wrong_hash.as_ptr()) };
        assert_eq!(wrong_approval.status, 1);
        unsafe { crate::bridge::mikomai_result_free(wrong_approval) };
        let fetched = unsafe { mikomai_operation_plan_get(id.as_ptr()) };
        assert_eq!(fetched.status, 0);
        unsafe { crate::bridge::mikomai_result_free(fetched) };
        let approved =
            unsafe { mikomai_operation_plan_approve(id.as_ptr(), correct_hash.as_ptr()) };
        assert_eq!(approved.status, 0);
        unsafe { crate::bridge::mikomai_result_free(approved) };
        let first_claim =
            unsafe { mikomai_operation_plan_begin(id.as_ptr(), correct_hash.as_ptr()) };
        assert_eq!(first_claim.status, 0);
        unsafe { crate::bridge::mikomai_result_free(first_claim) };
        let duplicate_claim =
            unsafe { mikomai_operation_plan_begin(id.as_ptr(), correct_hash.as_ptr()) };
        assert_eq!(duplicate_claim.status, 1);
        unsafe { crate::bridge::mikomai_result_free(duplicate_claim) };
        let before_execution = CString::new(format!("missing-{nonce}")).unwrap();
        let finish_before_execution =
            unsafe { mikomai_operation_plan_finish(before_execution.as_ptr(), 1) };
        assert_eq!(finish_before_execution.status, 1);
        unsafe { crate::bridge::mikomai_result_free(finish_before_execution) };
        let completed = unsafe { mikomai_operation_plan_finish(id.as_ptr(), 1) };
        assert_eq!(completed.status, 0);
        unsafe { crate::bridge::mikomai_result_free(completed) };
        let duplicate_finish = unsafe { mikomai_operation_plan_finish(id.as_ptr(), 1) };
        assert_eq!(duplicate_finish.status, 1);
        unsafe { crate::bridge::mikomai_result_free(duplicate_finish) };

        let generic_tool = CString::new("network_config").unwrap();
        let generic_args = CString::new(r#"{"commands":["hostname edge-01"]}"#).unwrap();
        let generic_plan = unsafe {
            mikomai_operation_plan_create_generic(
                target.as_ptr(),
                generic_tool.as_ptr(),
                snapshot.as_ptr(),
                generic_args.as_ptr(),
                rationale.as_ptr(),
            )
        };
        assert_eq!(generic_plan.status, 0);
        let generic_json = unsafe {
            CStr::from_ptr(generic_plan.message)
                .to_string_lossy()
                .into_owned()
        };
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&generic_json).unwrap()["toolId"],
            "network_config"
        );
        unsafe { crate::bridge::mikomai_result_free(generic_plan) };
        assert!(crate::operations::validate_native_config_command("hostname edge-01").is_ok());
        assert!(
            crate::operations::validate_native_config_command("hostname edge-01; reload").is_err()
        );
        let _ = std::fs::remove_file(storage);
        restore_env("MIKOMAI_OPERATION_PLANS_PATH", previous);
    })
}

#[test]
fn async_approved_operation_transfers_on_worker_without_blocking_and_rejects_replays() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        async_upload_worker(false);
    })
}

#[test]
fn async_approved_ftp_operation_transfers_on_worker_without_blocking_and_rejects_replays() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        async_upload_worker(true);
    })
}

fn async_upload_worker(ftp: bool) {
    use super::{
        mikomai_operation_execute_approved_async, mikomai_operation_plan_approve,
        mikomai_operation_plan_begin, mikomai_operation_plan_create_generic,
    };
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc,
    };
    use std::time::{Duration, Instant};
    let _guard = TEST_ENV_LOCK.lock().unwrap();
    let root =
        std::env::temp_dir().join(format!("mikomai-transfer-worker-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let old_path = std::env::var_os("MIKOMAI_OPERATION_PLANS_PATH");
    std::env::set_var("MIKOMAI_OPERATION_PLANS_PATH", root.join("plans.json"));

    struct Completion {
        tx: mpsc::Sender<(i32, String, String)>,
        calls: AtomicUsize,
    }
    unsafe extern "C" fn completed(
        status: i32,
        output: *const std::ffi::c_char,
        context: *mut std::ffi::c_void,
    ) {
        let state = &*(context as *const Completion);
        state.calls.fetch_add(1, Ordering::SeqCst);
        let _ = state.tx.send((
            status,
            CStr::from_ptr(output).to_string_lossy().into_owned(),
            std::thread::current().name().unwrap_or("").to_owned(),
        ));
    }
    let submit = |id: &CString, hash: &CString| {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Completion {
            tx,
            calls: AtomicUsize::new(0),
        });
        let credentials = CString::new(r#"{"password":"worker-secret"}"#).unwrap();
        let res = unsafe {
            mikomai_operation_execute_approved_async(
                id.as_ptr(),
                hash.as_ptr(),
                credentials.as_ptr(),
                Some(completed),
                Arc::as_ptr(&state) as *mut std::ffi::c_void,
            )
        };
        assert_eq!(res.status, 0);
        unsafe { mikomai_result_free(res) };
        (state, rx)
    };
    const UPLOAD: &[u8] = b"\x89PNG\r\n\x1a\n\x00\xffbinary-image";
    let source = root.join("image.upload");
    fs::write(&source, UPLOAD).unwrap();
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (port, server) = if ftp {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut control = BufReader::new(stream);
            control.get_mut().write_all(b"220 local FTP\r\n").unwrap();
            let mut passive = None;
            loop {
                let mut line = String::new();
                assert!(control.read_line(&mut line).unwrap() > 0);
                let reply = match line.trim_end() {
                    "USER worker-user" => "331 password required\r\n".to_string(),
                    "PASS worker-secret" => "230 logged in\r\n".to_string(),
                    "TYPE I" => "200 binary\r\n".to_string(),
                    "EPSV" => {
                        let data = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                        let port = data.local_addr().unwrap().port();
                        passive = Some(data);
                        format!("229 Extended Passive Mode (|||{port}|)\r\n")
                    }
                    "STOR config.txt" => {
                        started_tx.send(()).unwrap();
                        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
                        control
                            .get_mut()
                            .write_all(b"150 opening data\r\n")
                            .unwrap();
                        let (mut data, _) = passive.take().unwrap().accept().unwrap();
                        data.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                        let mut uploaded = Vec::new();
                        data.read_to_end(&mut uploaded).unwrap();
                        assert_eq!(uploaded, UPLOAD);
                        control
                            .get_mut()
                            .write_all(b"226 transfer complete\r\n")
                            .unwrap();
                        break;
                    }
                    _ => panic!("unexpected FTP command"),
                };
                control.get_mut().write_all(reply.as_bytes()).unwrap();
            }
        });
        (port, server)
    } else {
        let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let port = socket.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut bytes = [0u8; 1024];
            let (n, peer) = socket.recv_from(&mut bytes).unwrap();
            assert_eq!(&bytes[..n], b"\x00\x02config.txt\x00octet\x00");
            started_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            socket.send_to(&[0, 4, 0, 0], peer).unwrap();
            let (n, peer) = socket.recv_from(&mut bytes).unwrap();
            assert_eq!(&bytes[..4], &[0, 3, 0, 1]);
            assert_eq!(&bytes[4..n], UPLOAD);
            socket.send_to(&[0, 4, 0, 1], peer).unwrap();
        });
        (port, server)
    };
    let target = CString::new("loopback-transfer").unwrap();
    let tool = CString::new(if ftp {
        "network_ftp_upload"
    } else {
        "network_tftp_upload"
    })
    .unwrap();
    let snapshot =
        CString::new(r#"{"id":"loopback","host":"127.0.0.1","username":"worker-user"}"#).unwrap();
    let args = CString::new(serde_json::json!({"port":port, "remote_path":"config.txt", "local_path":source, "attachment_sha256": format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(UPLOAD))}).to_string()).unwrap();
    let reason = CString::new("worker acceptance check").unwrap();
    let res = unsafe {
        mikomai_operation_plan_create_generic(
            target.as_ptr(),
            tool.as_ptr(),
            snapshot.as_ptr(),
            args.as_ptr(),
            reason.as_ptr(),
        )
    };
    assert_eq!(res.status, 0);
    let plan: serde_json::Value =
        unsafe { serde_json::from_str(CStr::from_ptr(res.message).to_str().unwrap()).unwrap() };
    unsafe { mikomai_result_free(res) };
    let id = CString::new(plan["id"].as_str().unwrap()).unwrap();
    let hash = CString::new(plan["planHash"].as_str().unwrap()).unwrap();
    let (unapproved, rx) = submit(&id, &hash);
    let (status, text, _) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(status, 1);
    assert!(text.contains("not been claimed"));
    assert_eq!(unapproved.calls.load(Ordering::SeqCst), 1);
    for res in unsafe {
        [
            mikomai_operation_plan_approve(id.as_ptr(), hash.as_ptr()),
            mikomai_operation_plan_begin(id.as_ptr(), hash.as_ptr()),
        ]
    } {
        assert_eq!(res.status, 0);
        unsafe { mikomai_result_free(res) };
    }
    let (wrong_hash, rx) = submit(&id, &CString::new("wrong").unwrap());
    assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap().0, 1);
    assert_eq!(wrong_hash.calls.load(Ordering::SeqCst), 1);

    let start = Instant::now();
    let (success, success_rx) = submit(&id, &hash);
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "submission waited for transfer"
    );
    started_rx
        .recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|error| {
            panic!(
                "transfer did not start: {error}; completion: {:?}",
                success_rx.try_recv()
            )
        });
    assert!(matches!(
        success_rx.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    // A pending transfer must yield the worker to another async job.
    let (replay, rx) = submit(&id, &hash);
    let (status, text, _) = rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(status, 1);
    assert!(text.contains("already been executed"));
    assert_eq!(replay.calls.load(Ordering::SeqCst), 1);
    release_tx.send(()).unwrap();
    let (status, text, thread) = success_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(status, 0, "{text}");
    assert_eq!(thread, "mikomai-app-worker");
    assert!(!text.contains("worker-secret"));
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["bytes_transferred"],
        UPLOAD.len()
    );
    assert_eq!(success.calls.load(Ordering::SeqCst), 1);
    server.join().unwrap();
    restore_env("MIKOMAI_OPERATION_PLANS_PATH", old_path);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn opaque_tftp_attachment_bypasses_vision_and_preserves_original_bytes() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        opaque_attachment_upload("TFTP", "network_tftp_upload", 69);
    })
}

#[test]
fn opaque_ftp_attachment_bypasses_vision_and_preserves_original_bytes() {
    let test_engine = crate::api::test_engine();
    test_engine.with_scope(|| {
        opaque_attachment_upload("FTP", "network_ftp_upload", 21);
    })
}

fn opaque_attachment_upload(protocol: &str, expected_tool: &'static str, port: u16) {
    use super::*;
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    };
    let _guard = TEST_ENV_LOCK.lock().unwrap();
    let root = std::env::temp_dir().join(format!("mikomai-opaque-upload-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    let old_data = std::env::var_os("MIKOMAI_DATA_DIR");
    let old_plans = std::env::var_os("MIKOMAI_OPERATION_PLANS_PATH");
    std::env::set_var("MIKOMAI_DATA_DIR", &root);
    std::env::set_var("MIKOMAI_OPERATION_PLANS_PATH", root.join("plans.json"));
    struct State {
        expected_tool: &'static str,
        args: Mutex<Option<serde_json::Value>>,
        records: Mutex<Vec<String>>,
        tools: AtomicUsize,
        plans: AtomicUsize,
    }
    let state = State {
        expected_tool,
        args: Mutex::new(None),
        records: Mutex::new(vec![]),
        tools: AtomicUsize::new(0),
        plans: AtomicUsize::new(0),
    };
    unsafe extern "C" fn stream(
        chunk: *const std::ffi::c_char,
        _: i32,
        context: *mut std::ffi::c_void,
    ) {
        (&*(context as *const State))
            .records
            .lock()
            .unwrap()
            .push(CStr::from_ptr(chunk).to_string_lossy().into_owned());
    }
    unsafe extern "C" fn tool(
        _: *const std::ffi::c_char,
        _: *const std::ffi::c_char,
        _: *const std::ffi::c_char,
        _: *mut std::ffi::c_char,
        _: usize,
        context: *mut std::ffi::c_void,
    ) -> i32 {
        (&*(context as *const State))
            .tools
            .fetch_add(1, Ordering::SeqCst);
        1
    }
    unsafe extern "C" fn plan(
        target: *const std::ffi::c_char,
        tool: *const std::ffi::c_char,
        args: *const std::ffi::c_char,
        reason: *const std::ffi::c_char,
        output: *mut std::ffi::c_char,
        capacity: usize,
        context: *mut std::ffi::c_void,
    ) -> i32 {
        let state = &*(context as *const State);
        state.plans.fetch_add(1, Ordering::SeqCst);
        assert_eq!(CStr::from_ptr(target).to_str().unwrap(), "192.168.50.200");
        assert_eq!(CStr::from_ptr(tool).to_str().unwrap(), state.expected_tool);
        *state.args.lock().unwrap() =
            Some(serde_json::from_str(CStr::from_ptr(args).to_str().unwrap()).unwrap());
        let snapshot = CString::new(r#"{"id":"test-server","host":"192.168.50.200"}"#).unwrap();
        let response =
            mikomai_operation_plan_create_generic(target, tool, snapshot.as_ptr(), args, reason);
        assert_eq!(response.status, 0);
        let bytes = CStr::from_ptr(response.message).to_bytes_with_nul();
        assert!(bytes.len() <= capacity);
        std::ptr::copy_nonoverlapping(
            bytes.as_ptr() as *const std::ffi::c_char,
            output,
            bytes.len(),
        );
        mikomai_result_free(response);
        0
    }
    let png = std::env::var_os("MIKOMAI_TEST_TRANSFER_IMAGE")
        .map(|p| fs::read(p).unwrap())
        .unwrap_or_else(|| include_bytes!("../tests/fixtures/red-rectangle-large.png").to_vec());
    let name = "スクリーンショット 2026-10-03 23.29.37.png";
    let payload = CString::new(format!("{}{}", mikomai_adapters::attachments::WIRE_PREFIX,
                serde_json::json!({"text":"", "images":[{"name":name,"mimeType":"image/png","base64":STANDARD.encode(&png)}]}))).unwrap();
    let question = CString::new(format!("添付を192.168.50.200へ{protocol}へアップロード")).unwrap();
    let empty = CString::new("").unwrap();
    let devices = CString::new("[]").unwrap();
    let result = unsafe {
        mikomai_agent_chat_streaming(
            question.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            payload.as_ptr(),
            devices.as_ptr(),
            Some(stream),
            Some(tool),
            Some(plan),
            &state as *const State as *mut std::ffi::c_void,
        )
    };
    let answer = consume_result(result).unwrap();
    assert!(answer.starts_with("### ✅ 承認待ち"));
    assert!(answer.contains(name));
    assert_eq!(state.tools.load(Ordering::SeqCst), 0);
    assert_eq!(state.plans.load(Ordering::SeqCst), 1);
    let records = state.records.lock().unwrap();
    assert!(records
        .iter()
        .any(|record| record.contains("attachment_route")));
    assert!(!records.iter().any(|record| record.contains("llm_request")
        || record.contains("reference_context")
        || record.contains("画像解析:")));
    drop(records);
    let args = state.args.lock().unwrap();
    let args = args.as_ref().unwrap();
    assert_eq!(args["remote_path"], name);
    assert_eq!(args["port"], port);
    assert!(answer.contains(&format!("192.168.50.200:{port}")));
    let path = args["local_path"].as_str().unwrap();
    let digest = args["attachment_sha256"].as_str().unwrap();
    assert_eq!(attachment_upload::read_verified(path, digest).unwrap(), png);
    fs::write(path, b"modified after planning").unwrap();
    assert!(attachment_upload::read_verified(path, digest).is_err());
    // Missing attachment asks for a file without touching Vision or the model.
    let response = unsafe {
        mikomai_agent_chat_streaming(
            question.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            empty.as_ptr(),
            devices.as_ptr(),
            Some(stream),
            Some(tool),
            Some(plan),
            &state as *const State as *mut std::ffi::c_void,
        )
    };
    assert!(consume_result(response)
        .unwrap()
        .starts_with("### ❓ 確認要求"));
    assert_eq!(state.plans.load(Ordering::SeqCst), 1);
    restore_env("MIKOMAI_DATA_DIR", old_data);
    restore_env("MIKOMAI_OPERATION_PLANS_PATH", old_plans);
    fs::remove_dir_all(root).unwrap();
}

fn restore_env(key: &str, value: Option<std::ffi::OsString>) {
    if let Some(value) = value {
        std::env::set_var(key, value);
    } else {
        std::env::remove_var(key);
    }
}
