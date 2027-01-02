use super::inventory::{
    observation_succeeded, observed_request, ping_statistics_answer, ping_statistics_target,
    single_ping_request,
};
use super::*;
use crate::error::{CoreError, CoreResult};
use crate::port::{InferencePort, OperationProposalPort, PlanDecision, PortFuture};
use crate::{DispatchMode, TaskSnapshot};
use std::collections::VecDeque;
use std::sync::Mutex;
#[test]
fn named_device_manual_questions_search_vendor_rag_then_answer_without_clarification() {
    let inventory = vec![RegisteredDevice {
        id: None,
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let tools = vec!["query_rag".into()];
    let devices = vec!["NakaokuGW".into()];
    let model = Model {
        replies: Mutex::new(
            vec![Ok(
                "設定の表示は show config です。【出典: yamaha/2-02_show_config.md】".into(),
            )]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "Cisco configure terminal",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    for goal in [
        "NakaokuGW で設定変更する方法を教えて",
        "nakaokugw の設定手順を説明して",
        "192.168.50.1 の設定方法を教えて",
    ] {
        let mut task = TaskSnapshot::new(goal);
        let PlanDecision::Observe { tool, target, args } =
            crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
        else {
            panic!("must search before asking")
        };
        assert_eq!(tool, "query_rag");
        assert_eq!(target.as_deref(), Some("NakaokuGW"));
        assert_eq!(args["brand"], "yamaha");
        assert!(args["query"].as_str().unwrap().contains("yamaha"));
        assert!(!args["query"]
            .as_str()
            .unwrap()
            .to_lowercase()
            .contains("nakaokugw"));
        assert!(model.prompts.lock().unwrap().is_empty());
        if goal.starts_with("NakaokuGW") {
            let mut evidence = crate::Evidence::from_tool(
                "Yamaha show config【出典: yamaha/2-02_show_config.md】",
                target,
                Some(tool),
            );
            evidence.source.success = Some(true);
            evidence.source.request = Some(args.to_string());
            task.evidence.push(evidence);
            assert!(
                matches!(crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap(), PlanDecision::Complete { brief } if brief.contains("show config"))
            );
            let prompts = model.prompts.lock().unwrap();
            assert_eq!(prompts.len(), 1);
            assert!(prompts[0].contains("Yamaha show config"));
            assert!(!prompts[0].contains("Cisco configure terminal"));
            drop(prompts);
            model.prompts.lock().unwrap().clear();
        }
    }
    for goal in [
        "NakaokuGW の設定を変更して",
        "NakaokuGWへPingして結果を教えて",
        "NakaokuGW のLAN1を確認して、設定方法も教えて",
        "NakaokuGW と R2 の設定方法を教えて",
    ] {
        let mut devices = inventory.clone();
        devices.push(RegisteredDevice {
            hostname: "R2".into(),
            ..inventory[0].clone()
        });
        assert!(registered_manual_query(goal, &devices).is_none(), "{goal}");
    }
    assert!(registered_manual_query("NakaokuGW の設定方法を教えて", &[]).is_none());
    assert_eq!(*approval.0.lock().unwrap(), 0);
}
#[test]
fn single_ping_prose_finishes_without_post_probe_inference() {
    let model = Model {
        replies: Mutex::new(VecDeque::new()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let tools = vec!["self_network_ping".into()];
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    for goal in [
        "NakaokuGW へPingして",
        "NakaokuGWにPingを実行してください。",
        "Ping NakaokuGW して",
    ] {
        let mut task = TaskSnapshot::new(goal);
        assert!(crate::dispatch::fast_route(goal).is_none());
        let PlanDecision::Observe { tool, target, args } =
            crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
        else {
            panic!("probe required")
        };
        assert_eq!(tool, "self_network_ping");
        assert_eq!(args["host"], "NakaokuGW");
        let output = "4 packets transmitted, 4 packets received, 0.0% packet loss";
        let mut evidence = crate::Evidence::from_tool(output, target, Some(tool));
        evidence.source.success = Some(true);
        evidence.source.request = Some(args.to_string());
        task.evidence.push(evidence);
        let PlanDecision::Complete { brief } =
            crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
        else {
            panic!("must release request after probe")
        };
        assert!(brief.contains(output));
        task.evidence[0].source.success = Some(false);
        model
            .replies
            .lock()
            .unwrap()
            .push_back(Err(CoreError::internal(
                "probe failed; replanning required",
            )));
        assert!(crate::block_on(planner.plan_with_cancellation(&task, false)).is_err());
    }
    for goal in [
        "NakaokuGWへPingして、ARPも確認して",
        "NakaokuGWと8.8.8.8へPingして",
        "Ping NakaokuGWの結果を説明して",
        "NakaokuGWへPingして成功率を教えて",
    ] {
        assert!(single_ping_request(goal).is_none(), "{goal}");
    }
}
#[test]
fn ndp_prose_observes_once_and_never_completes_from_failed_output() {
    let model = Model {
        replies: Mutex::new(VecDeque::new()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let tools = vec!["get_state".into()];
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new("このMacのIPv6近隣キャッシュを見せてください");
    assert!(crate::dispatch::fast_route(&task.task.goal).is_none());
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("NDP observation required")
    };
    let raw = "Neighbor Linklayer Address Netif Expire St Flgs Prbs\nfe80::1%en0 aa:bb:cc:dd:ee:ff en0 10s R";
    let mut evidence = crate::Evidence::from_tool(raw, target, Some(tool));
    evidence.source.success = Some(true);
    evidence.source.request = Some(args.to_string());
    task.evidence.push(evidence);
    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("finish from measured output")
    };
    assert!(brief.contains(raw));
    task.evidence[0].source.success = Some(false);
    assert!(crate::block_on(planner.plan_with_cancellation(&task, false)).is_err());
    assert!(model.prompts.lock().unwrap().is_empty());
}

#[test]
fn ping_statistics_finishes_from_measured_result_without_more_inference() {
    let model = Model {
        replies: Mutex::new(VecDeque::new()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let tools = vec!["self_network_ping".into()];
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new("ping 8.8.8.8の成功率を教えて");
    let mut evidence = crate::Evidence::from_tool(
        "4 packets transmitted, 4 packets received, 0.0% packet loss",
        Some("localhost".into()),
        Some("self_network_ping".into()),
    );
    evidence.source.success = Some(true);
    evidence.source.request = Some(
        crate::dispatch::legacy_shortcut(&task.task.goal)
            .unwrap()
            .args
            .to_string(),
    );
    task.evidence.push(evidence);
    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("must finish without rerunning Ping")
    };
    assert_eq!(brief, "パケット損失率は0.0%です（4回送信、4回応答）。");
    assert!(model.prompts.lock().unwrap().is_empty());
    assert!(ping_statistics_answer(
        "ping 8.8.8.8と1.1.1.1の成功率を教えて",
        &task.evidence[0].content
    )
    .is_none());
    assert!(ping_statistics_answer(&task.task.goal, "no statistics").is_none());
}

#[test]
fn natural_language_ping_statistics_uses_planner_then_measured_completion() {
    let goal = "8.8.8.8への疎通を調べて、送信数と受信数、損失率を教えてください";
    assert!(crate::dispatch::fast_route(goal).is_none());
    assert!(crate::dispatch::legacy_shortcut(goal).is_none());
    let model = Model {
            replies: Mutex::new(vec![Ok(r#"{"action_type":"OBSERVE","objective":"疎通の統計を確認","tool":"self_network_ping","parameters":{"host":"8.8.8.8","count":4}}"#.into())].into()),
            prompts: Mutex::new(vec![]),
        };
    let approval = Approval(Mutex::new(0));
    let tools = vec!["self_network_ping".into()];
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new(goal);
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("natural language must use the planner")
    };
    assert_eq!(tool, "self_network_ping");
    let mut evidence = crate::Evidence::from_tool(
        "4 packets transmitted, 3 packets received, 25.0% packet loss",
        target,
        Some(tool),
    );
    evidence.source.success = Some(true);
    evidence.source.request = Some(args.to_string());
    task.evidence.push(evidence);
    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("return measured statistics without another probe")
    };
    assert_eq!(brief, "パケット損失率は25.0%です（4回送信、3回応答）。");
    assert_eq!(model.prompts.lock().unwrap().len(), 1);
    assert!(ping_statistics_target("8.8.8.8と1.1.1.1へのPingの統計を比較して").is_none());
    assert!(ping_statistics_target("8.8.8.8のPing成功率と22/tcpを調べて").is_none());
}

#[test]
fn malformed_ping_followup_replans_using_existing_result() {
    let model = Model {
            replies: Mutex::new(vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"8.8.8.8へのping","parameters":{"device":"8.8.8.8","command":"ping 8.8.8.8"},"final_answer":"100%"}"#.into()),
                Ok(r#"{"action_type":"FINISH","objective":"完了","final_answer":"成功率100%（4回中4回応答）"}"#.into()),
                Ok("8.8.8.8へのPing成功率は100%です（4回中4回応答）。".into()),
            ].into()), prompts: Mutex::new(vec![]),
        };
    let approval = Approval(Mutex::new(0));
    let tools = vec!["self_network_ping".into()];
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new("ping 8.8.8.8の結果を説明して");
    let mut evidence = crate::Evidence::from_tool(
        "4 packets transmitted, 4 packets received, 0.0% packet loss",
        Some("localhost".into()),
        Some("self_network_ping".into()),
    );
    evidence.source.success = Some(true);
    evidence.source.request = Some(
        crate::dispatch::legacy_shortcut(&task.task.goal)
            .unwrap()
            .args
            .to_string(),
    );
    task.evidence.push(evidence);
    let step = crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap();
    let PlanDecision::Complete { brief } = step else {
        panic!("must return the answer without another probe")
    };
    assert!(brief.contains("100%"));
    let prompts = model.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 3);
    assert!(prompts[1].contains("Invalid decision"));
    assert!(prompts[1].contains("4 packets received"));
    assert_eq!(*approval.0.lock().unwrap(), 0);
}

#[test]
fn compound_port_request_uses_planner_for_each_observation() {
    let model = Model {
            replies: Mutex::new(vec![
                Ok(r#"{"action_type":"VERIFY","objective":"SSH確認","tool":"self_network_test_connection","parameters":{"host":"NakaokuGW","port":22,"protocol":"tcp"}}"#.into()),
                Ok(r#"{"action_type":"VERIFY","objective":"HTTPS確認","tool":"self_network_test_connection","parameters":{"host":"NakaokuGW","port":443,"protocol":"tcp"}}"#.into()),
            ].into()), prompts: Mutex::new(vec![]),
        };
    let approval = Approval(Mutex::new(0));
    let inventory = vec![RegisteredDevice {
        id: None,
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: None,
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["self_network_test_connection".into()];
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new("NakaokuGW の22/tcpと443/tcpをチェックし結果を比較して");
    for port in [22, 443] {
        let step = crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap();
        let PlanDecision::Observe { tool, target, args } = step else {
            panic!("expected TCP observation")
        };
        assert_eq!(tool, "self_network_test_connection");
        assert_eq!(args["host"], "NakaokuGW");
        assert_eq!(args["port"], port);
        let mut evidence = crate::Evidence::from_tool(
            format!("{port}/tcp connection observed"),
            target,
            Some(tool),
        );
        evidence.source.request = Some(args.to_string());
        task.evidence.push(evidence);
    }
    let prompts = model.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[1].contains("22/tcp connection observed"));
    assert!(prompts[0].contains("\\\"port\\\"") || prompts[0].contains("\"port\""));
    assert_eq!(*approval.0.lock().unwrap(), 0);
}

struct PlannerAdapter<'a>(AgentPlanner<'a>);
impl crate::port::PlannerPort for PlannerAdapter<'_> {
    fn plan<'a>(&'a self, task: &'a TaskSnapshot) -> PortFuture<'a, PlanDecision> {
        self.0.plan_with_cancellation(task, false)
    }
}
#[derive(Default)]
struct Probe(std::sync::Mutex<Vec<serde_json::Value>>);
impl crate::port::ToolExecutorPort for Probe {
    fn execute<'a>(
        &'a self,
        _: uuid::Uuid,
        _: &'a str,
        _: Option<&'a str>,
        args: &'a serde_json::Value,
    ) -> PortFuture<'a, crate::port::ToolResult> {
        Box::pin(async move {
            self.0.lock().unwrap().push(args.clone());
            Ok(crate::port::ToolResult {
                success: true,
                output: format!("{}/tcp 接続成功", args["port"]),
            })
        })
    }
}
struct SilentReporter;
impl crate::port::ReporterPort for SilentReporter {
    fn report(&self, _: crate::port::ReportEvent) {}
}

fn port_workflow(goal: &str, replies: Vec<&str>) -> (String, Vec<serde_json::Value>, Vec<String>) {
    let model = Model {
        replies: Mutex::new(replies.into_iter().map(|s| Ok(s.into())).collect()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let inventory = vec![RegisteredDevice {
        id: None,
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: None,
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "self_network_test_connection".into(),
        "self_network_test_net_connection".into(),
    ];
    let planner = PlannerAdapter(AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    });
    let executor = Probe::default();
    let answer = crate::block_on(
        crate::application::ChatService::new(&planner, &executor, &SilentReporter)
            .answer(TaskSnapshot::new(goal)),
    )
    .unwrap();
    (
        answer,
        executor.0.into_inner().unwrap(),
        model.prompts.into_inner().unwrap(),
    )
}
#[test]
fn natural_port_request_resolves_model_service_and_reports_observation() {
    let decision = r#"{"action_type":"VERIFY","objective":"SSH確認","tool":"self_network_test_connection","parameters":{"host":"NakaokuGW","port":"ssh"}}"#;
    let (answer, calls, prompts) = port_workflow(
        "NakaokuGWへSSHで接続できるか調査してください",
        vec![
            decision,
            r#"{"action_type":"FINISH","objective":"完了","final_answer":"SSH接続確認完了"}"#,
            "22/tcpへの接続に成功しました。",
        ],
    );
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["port"], 22);
    assert_eq!(calls[0]["protocol"], "tcp");
    assert!(answer.contains("22/tcp"));
    assert!(!prompts.is_empty());
}

#[test]
fn plotter_generates_valid_schema_and_preserves_completed_artifact_without_rephrasing() {
    let schema = "nwdiag {\n network lan {\n router;\n switch;\n }\n}";
    let reply = serde_json::json!({"tool_name":"self_network_nwdiag","params":{"schema":schema}})
        .to_string();
    let model = Model {
        replies: Mutex::new(vec![Ok("invalid".into()), Ok(reply)].into()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let tools = vec!["self_network_nwdiag".into()];
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &tools,
        fact_cards: "",
        history: "routerとswitchはLAN接続",
        attachments: "lan: 192.168.1.0/24",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new("前の構成のNW図を作って");
    let decision = crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap();
    let PlanDecision::Observe { tool, args, .. } = decision else {
        panic!("expected render call")
    };
    assert_eq!(tool, "self_network_nwdiag");
    assert_eq!(args["schema"], schema);
    let artifact = "![NW図](data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=)";
    let mut evidence =
        crate::Evidence::from_tool(format!("__PORTABLE_ARTIFACT__{artifact}"), None, Some(tool));
    evidence.source.success = Some(true);
    task.evidence.push(evidence);
    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected final image")
    };
    assert_eq!(brief, artifact);
    let prompts = model.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[0].contains("routerとswitchはLAN接続"));
    assert!(prompts[0].contains("lan: 192.168.1.0/24"));
    assert!(prompts[1].contains("previous output was invalid"));
    assert_eq!(*approval.0.lock().unwrap(), 0);
}

#[test]
fn plotter_rejects_echoed_question_and_renders_nodes_without_inventing_ips() {
    let schema =
        "nwdiag {\n network lan {\n address = \"192.168.1.0/24\";\n router01;\n switch01;\n }\n}";
    let reply = serde_json::json!({"tool_name":"self_network_nwdiag","params":{"schema":schema}})
        .to_string();
    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"question":"必要な接続関係を日本語で質問"}"#.into()),
                Ok(reply),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let tools = vec!["self_network_nwdiag".into()];
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task =
        TaskSnapshot::new("LAN 192.168.1.0/24にrouter01とswitch01を接続したNW図を作成して");
    task.evidence.push(crate::Evidence::from_tool(
        format!("__USER_CHOICE__{}", task.task.goal),
        None,
        Some("user_choice".into()),
    ));
    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("must render instead of repeating the copied question")
    };
    assert_eq!(tool, "self_network_nwdiag");
    assert_eq!(args["schema"], schema);
    assert!(!schema.contains("192.168.1.1"));
    let prompts = model.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[1].contains("Copied role instruction is not a question"));
    assert!(prompts[0].contains("__USER_CHOICE__LAN"));
}

#[test]
fn plotter_direct_dsl_needs_no_model_and_stops_after_two_render_failures() {
    let model = Model {
        replies: Mutex::new(VecDeque::new()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let tools = vec!["self_network_nwdiag".into()];
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task =
        TaskSnapshot::new("表示して\n```nwdiag\nnwdiag {\n network lan {\n router;\n }\n}\n```");
    let PlanDecision::Observe { args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected render")
    };
    assert!(args["schema"].as_str().unwrap().ends_with('}'));
    for _ in 0..2 {
        let mut item =
            crate::Evidence::from_tool("render failed", None, Some("self_network_nwdiag".into()));
        item.source.success = Some(false);
        task.evidence.push(item);
    }
    assert!(matches!(
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap(),
        PlanDecision::AskUser { .. }
    ));
    assert!(model.prompts.lock().unwrap().is_empty());
}

#[test]
fn diagram_request_from_mac_table_observes_before_calling_plotter() {
    let observe_reply = serde_json::json!({
        "action_type": "OBSERVE",
        "objective": "NakaokuGWのMACアドレステーブルを取得",
        "tool": "get_state",
        "target": "NakaokuGW",
        "parameters": { "resource": "mac_entry" }
    })
    .to_string();
    let failed_followup = serde_json::json!({
        "action_type": "ASK_HUMAN",
        "objective": "取得失敗を報告",
        "tool": null,
        "target": null,
        "parameters": {},
        "final_answer": "MACアドレステーブルの取得に失敗しました。"
    })
    .to_string();
    let model = Model {
        replies: Mutex::new(vec![Ok(observe_reply), Ok(failed_followup)].into()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into(), "192.168.50.1".into()];
    let tools = vec!["get_state".into(), "self_network_nwdiag".into()];
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new(
        "NakaokuGW のMACアドレステーブルを元に、接続されている端末のネットワーク図を書いて",
    );

    // Step 1: Must route to AgentPlanner (not Plotter) and request mac_entry.
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected get_state observation before plotting")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "mac_entry");

    // Step 2: Failed observation must stay in AgentPlanner, not invoke Plotter.
    let mut failed = crate::Evidence::from_tool(
        "SSH connection failed",
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    failed.source.success = Some(false);
    task.evidence.push(failed);
    let PlanDecision::AskUser { message } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected agent to handle failed observation")
    };
    assert!(message.contains("失敗"));

    // Step 3: Successful observation must build nwdiag deterministically without calling Plotter LLM.
    let mac_json = r#"{"mac_entry":[{"vrf":"global","mac_address":"aa:bb:cc:dd:ee:01","vlan":1,"interface":"LAN1 port 1"},{"vrf":"global","mac_address":"11:22:33:44:55:66","vlan":1,"interface":"LAN1 port 1"}],"metadata":{"source_device":"NakaokuGW","resource":"mac_entry"}}"#;
    let mut ok =
        crate::Evidence::from_tool(mac_json, Some("NakaokuGW".into()), Some("get_state".into()));
    ok.source.success = Some(true);
    task.evidence.push(ok);
    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic self_network_nwdiag after mac_entry observation")
    };
    assert_eq!(tool, "self_network_nwdiag");
    let generated = args["schema"].as_str().unwrap();
    assert!(generated.contains("network \"LAN1 port 1 (VLAN 1)\""));
    assert!(generated.contains("NakaokuGW;"));
    assert!(generated.contains("\"aa:bb:cc:dd:ee:01\";"));
    assert!(generated.contains("\"11:22:33:44:55:66\";"));

    let prompts = model.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[0].contains("You are a Network Agent Planner."));
    assert!(prompts[1].contains("You are a Network Agent Planner."));
    assert_eq!(*approval.0.lock().unwrap(), 0);
}

const PORT22: &str = r#"{"action_type":"VERIFY","objective":"SSH確認","tool":"self_network_test_connection","parameters":{"host":"NakaokuGW","port":22}}"#;
const REPEAT22: &str = r#"{"action_type":"VERIFY","objective":"SSH確認","tool":"self_network_test_net_connection","target":"localhost","parameters":{"host":"192.168.50.1","port":22,"protocol":"tcp"}}"#;
const PORT443: &str = r#"{"action_type":"VERIFY","objective":"HTTPS確認","tool":"self_network_test_connection","parameters":{"host":"NakaokuGW","port":443}}"#;

#[test]
fn single_port_goal_finishes_after_one_probe_without_model() {
    let (answer, calls, prompts) =
        port_workflow("NakaokuGW の22/tcpが空いているかチェック", vec![]);
    assert_eq!(calls.len(), 1);
    assert!(answer.contains("22/tcp 接続成功"));
    assert!(prompts.is_empty());
}

#[test]
fn compound_goal_replans_duplicate_then_checks_remaining_port_and_answers() {
    let (answer, calls, prompts) = port_workflow(
        "NakaokuGW の22/tcpと443/tcpをチェックして",
        vec![
            PORT22,
            REPEAT22,
            PORT443,
            r#"{"action_type":"FINISH","objective":"完了","final_answer":"22と443のTCP接続に成功"}"#,
            "22/tcpと443/tcpへの接続に成功しました。",
        ],
    );
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0]["port"], 22);
    assert_eq!(calls[1]["port"], 443);
    assert_eq!(answer, "22/tcpと443/tcpへの接続に成功しました。");
    assert_eq!(prompts.len(), 5);
    assert!(prompts[1].contains("\"tool\":\"self_network_test_connection\""));
    assert!(prompts[1].contains("\"port\":22"));
    assert!(prompts[2].contains("Do not repeat it"));
}

#[test]
fn persistent_duplicate_stops_without_reexecuting_or_claiming_whole_goal() {
    let (answer, calls, prompts) = port_workflow(
        "NakaokuGW の22/tcpと443/tcpをチェックして",
        vec![PORT22, REPEAT22, REPEAT22],
    );
    assert_eq!(calls.len(), 1);
    assert_eq!(prompts.len(), 3);
    assert!(answer.contains("同じ確認の繰り返しを停止"));
    assert!(answer.contains("完了はまだ確認できません"));
    assert!(answer.contains("22/tcp 接続成功"));
}

#[test]
fn same_tool_different_port_is_not_a_duplicate_and_failed_attempt_is_not_completion() {
    let mut task = TaskSnapshot::new("NakaokuGW の22/tcpが空いているかチェック");
    let mut evidence = crate::Evidence::from_tool(
        "FastRouter execution failed: connection refused",
        Some("localhost".into()),
        Some("self_network_test_connection".into()),
    );
    evidence.source.success = Some(false);
    evidence.source.request = Some(serde_json::json!({"host":"NakaokuGW","port":22}).to_string());
    task.evidence.push(evidence);
    assert!(observed_request(
        &task,
        "self_network_test_connection",
        None,
        &serde_json::json!({"host":"NakaokuGW","port":443}),
        &[]
    )
    .is_none());
    assert!(!observation_succeeded(&task.evidence[0]));
}

struct Model {
    replies: Mutex<VecDeque<CoreResult<String>>>,
    prompts: Mutex<Vec<String>>,
}
impl InferencePort for Model {
    fn complete<'a>(&'a self, prompt: &'a str) -> PortFuture<'a, String> {
        Box::pin(async move {
            self.prompts.lock().unwrap().push(prompt.to_string());
            self.replies
                .lock()
                .unwrap()
                .pop_front()
                .expect("unexpected extra inference")
        })
    }
}
struct Approval(Mutex<usize>);
impl OperationProposalPort for Approval {
    fn propose<'a>(
        &'a self,
        target: &'a str,
        tool: &'a str,
        args: &'a serde_json::Value,
        rationale: &'a str,
    ) -> PortFuture<'a, crate::OperationPlan> {
        Box::pin(async move {
            *self.0.lock().unwrap() += 1;
            crate::OperationPlan::new(tool, Some(target.to_string()), args.clone(), rationale)
                .map_err(|e| CoreError::validation(e.to_string()))
        })
    }
}
fn run(replies: Vec<CoreResult<String>>) -> (CoreResult<PlanDecision>, Vec<String>, usize) {
    let model = Model {
        replies: Mutex::new(replies.into()),
        prompts: Mutex::new(Vec::new()),
    };
    let approval = Approval(Mutex::new(0));
    let devices = vec!["R1".to_string()];
    let tools = vec!["get_state".to_string(), "network_config".to_string()];
    let planner = AgentPlanner {
        inventory: &[],
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "前の質問",
        attachments: "添付の内容",
        reference_material: "資料の内容",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new("R1の状態を調べて");
    task.evidence.push(crate::Evidence::from_tool(
        "CPU 20%",
        Some("R1".into()),
        Some("get_state".into()),
    ));
    let result = crate::block_on(planner.plan_with_cancellation(&task, false));
    let prompts = model.prompts.into_inner().unwrap();
    (result, prompts, approval.0.into_inner().unwrap())
}
#[test]
fn interface_observation_replans_missing_target_before_execution() {
    let model = Model {
            replies: Mutex::new(vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"link state","tool":"get_state","parameters":{"resource":"interfaces","interface":"LAN1"}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"link state","tool":"get_state","target":"R1","parameters":{"resource":"interfaces","interface":"LAN1","refresh":true}}"#.into()),
            ].into()), prompts: Mutex::new(Vec::new()),
        };
    let approval = Approval(Mutex::new(0));
    let devices = vec!["R1".into()];
    let tools = vec!["get_state".into()];
    let planner = AgentPlanner {
        inventory: &[],
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let task = TaskSnapshot::new("R1でLAN1のリンク状態を観測してください");
    let result = crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap();
    assert!(
        matches!(result, PlanDecision::Observe {target:Some(target), args, ..} if target == "R1" && args["refresh"] == true)
    );
    assert_eq!(model.prompts.lock().unwrap().len(), 2);
    assert_eq!(*approval.0.lock().unwrap(), 0);
}

#[test]
fn interface_request_identity_ignores_redundant_device_and_name_case() {
    let inventory = vec![RegisteredDevice {
        id: Some("id1".into()),
        hostname: "GW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: None,
    }];
    let mut task = TaskSnapshot::new("observe link");
    let mut evidence =
        crate::Evidence::from_tool("canonical", Some("GW".into()), Some("get_state".into()));
    evidence.source.request=Some(serde_json::json!({"device":"GW","resource":"interfaces","interface":"LAN2","protocol":"tcp","refresh":true}).to_string());
    evidence.source.success = Some(true);
    task.evidence.push(evidence);
    let args = serde_json::json!({"resource":"interfaces","interface":"lan2","refresh":true});
    assert!(observed_request(&task, "get_state", Some("id1"), &args, &inventory).is_some());
    let mut other = args.clone();
    other["interface"] = "LAN1".into();
    assert!(observed_request(&task, "get_state", Some("GW"), &other, &inventory).is_none());
    other = args.clone();
    other["device"] = "other".into();
    assert!(observed_request(&task, "get_state", Some("GW"), &other, &inventory).is_none());
}

#[test]
fn malformed_planner_auxiliary_field_is_replanned_before_execution() {
    let (result, prompts, approvals) = run(vec![
            Ok(r#"{"action_type":"OBSERVE","objective":"link state","tool":"get_state","target":"R1","parameters":{"resource":"interfaces","interface":"LAN2"},"expected_observation":[{"string":"up"}]}"#.into()),
            Ok(r#"{"action_type":"OBSERVE","objective":"link state","tool":"get_state","target":"R1","parameters":{"resource":"interfaces","interface":"LAN2"},"expected_observation":["up or down or unknown"]}"#.into()),
        ]);
    assert!(
        matches!(result, Ok(PlanDecision::Observe { target:Some(target), .. }) if target == "R1")
    );
    assert_eq!(prompts.len(), 2);
    assert_eq!(approvals, 0);
}

#[test]
fn general_conversation_without_references_answers_without_tool_planning() {
    let worker = Model {
        replies: Mutex::new(vec![Ok("worker should not run".into())].into()),
        prompts: Mutex::new(Vec::new()),
    };
    let planner_model = Model {
        replies: Mutex::new(
            vec![
                Ok(
                    r#"{"action_type":"FINISH","objective":"挨拶に返答","final_answer":"どういたしまして！"}"#
                        .into(),
                ),
                Ok("どういたしまして！".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(Vec::new()),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &[],
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &planner_model,
        worker: &worker,
        approval: &approval,
    };
    let task = TaskSnapshot::new("ありがとう");
    let result = crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap();
    assert!(matches!(result, PlanDecision::Complete { brief } if brief == "どういたしまして！"));
    assert_eq!(planner_model.prompts.lock().unwrap().len(), 2);
    assert!(worker.prompts.lock().unwrap().is_empty());
    assert_eq!(*approval.0.lock().unwrap(), 0);
}

#[test]
fn knowledge_miss_plans_with_agent_instead_of_answering_with_worker() {
    let model = Model {
            replies: Mutex::new(vec![Ok(r#"{"action_type":"ASK_HUMAN","objective":"情報収集","question":"対象を指定してください"}"#.into())].into()),
            prompts: Mutex::new(Vec::new()),
        };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &[],
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let task = TaskSnapshot::new("未知のネットワークについて教えて");
    assert_eq!(
        crate::dispatch::select_dispatch_mode(&task.task.goal),
        DispatchMode::Worker
    );
    let result = crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap();
    assert!(matches!(result, PlanDecision::AskUser { .. }));
    assert_eq!(model.prompts.lock().unwrap().len(), 1);
}

#[test]
fn local_next_hop_is_observed_before_answering() {
    let model = Model {
        replies: Mutex::new(Vec::new().into()),
        prompts: Mutex::new(Vec::new()),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &["self_network_route".into()],
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "traceroute reference",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new("localhost の8.8.8.8 のネクストホップはどこですか？");
    let decision = crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap();
    let PlanDecision::Observe { tool, target, args } = decision else {
        panic!("route observation required")
    };
    assert_eq!(tool, "self_network_route");
    assert_eq!(args["destination"], "8.8.8.8");
    let mut evidence =
        crate::Evidence::from_tool("gateway: 192.0.2.1\ninterface: en0", target, Some(tool));
    evidence.source.request = Some(args.to_string());
    task.evidence.push(evidence);
    let result = crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap();
    assert!(
        matches!(result, PlanDecision::Complete { brief } if brief.contains("ネクストホップ: `192.0.2.1`"))
    );
    assert!(model.prompts.lock().unwrap().is_empty());
}

#[test]
fn failed_fast_router_attempt_reaches_planner_without_repeating_shortcut() {
    let model = Model {
            replies: Mutex::new(vec![Ok(r#"{"action_type":"ASK_HUMAN","objective":"対象確認","question":"宛先を確認してください"}"#.into())].into()),
            prompts: Mutex::new(Vec::new()),
        };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &[],
        devices: &[],
        tools: &[],
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new("traceroute 8.8.8.8");
    task.evidence.push(crate::Evidence::from_tool(
        "FastRouter execution failed: traceroute timed out",
        None,
        Some("self_network_traceroute".into()),
    ));
    let result = crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap();
    assert!(matches!(result, PlanDecision::AskUser { .. }));
    let prompts = model.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 1);
    assert!(prompts[0].contains("traceroute timed out"));
}

#[test]
fn finish_generates_grounded_answer_in_core_without_dispatching_operation() {
    let (result, prompts, approvals) = run(vec![
        Ok(r#"{"action_type":"FINISH","objective":"完了","final_answer":"CPUは20%"}"#.into()),
        Ok("R1のCPU使用率は20%です。".into()),
    ]);
    assert!(
        matches!(result.unwrap(), PlanDecision::Complete { brief } if brief == "R1のCPU使用率は20%です。")
    );
    assert_eq!(prompts.len(), 2);
    for prompt in &prompts {
        assert!(
            prompt.contains("CPU 20%")
                && prompt.contains("添付の内容")
                && prompt.contains("資料の内容")
                && prompt.contains("前の質問")
        );
    }
    assert_eq!(approvals, 0);
}
#[test]
fn presentation_failure_returns_facts_without_replanning() {
    let (result, prompts, approvals) = run(vec![
        Ok(r#"{"action_type":"FINISH","objective":"CPUは20%"}"#.into()),
        Err(CoreError::internal("model unavailable")),
    ]);
    assert!(matches!(result.unwrap(), PlanDecision::Complete { brief } if brief == "CPUは20%"));
    assert_eq!(prompts.len(), 2);
    assert_eq!(approvals, 0);
}
#[test]
fn unknown_tool_and_empty_config_are_rejected_before_proposal() {
    for raw in [
        r#"{"action_type":"OBSERVE","objective":"調査","tool":"unknown","target":"R1"}"#,
        r#"{"action_type":"CONFIGURE","objective":"変更","tool":"network_config","target":"R1","parameters":{"commands":[]}}"#,
    ] {
        let (result, prompts, approvals) = run(vec![Ok(raw.into())]);
        assert!(result.is_err());
        assert_eq!(prompts.len(), 1);
        assert_eq!(approvals, 0);
    }
}
#[test]
fn configuration_remains_a_proposal_requiring_approval() {
    let (result, _, approvals) = run(vec![Ok(r#"{"action_type":"CONFIGURE","objective":"VLAN追加","tool":"network_config","target":"R1","parameters":{"commands":["vlan 10"]}}"#.into())]);
    match result.unwrap() {
        PlanDecision::AwaitApproval { plan, .. } => {
            assert_eq!(plan.status, crate::OperationStatus::Pending);
            assert_eq!(plan.args["commands"][0], "vlan 10");
        }
        other => panic!("unexpected result: {other:?}"),
    }
    assert_eq!(approvals, 1);
}

#[test]
fn ipv6_query_after_interface_state_checks_fetch_config_before_asking_user() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into(), "192.168.50.1".into()];
    let tools = vec!["get_state".into(), "fetch_config".into()];
    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"ASK_HUMAN","objective":"IPv6確認","tool":null,"target":null,"parameters":{},"final_answer":"追加の情報が必要です"}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"NakaokuGWの設定からIPv6アドレスを確認","tool":"fetch_config","target":"NakaokuGW","parameters":{}}"#.into()),
                Ok(r#"{"action_type":"FINISH","objective":"IPv6確認完了","tool":null,"target":null,"parameters":{},"final_answer":"LAN1に2001:db8::1/64が設定されています。"}"#.into()),
                Ok("NakaokuGWのLAN1には2001:db8::1/64が設定されています。".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };

    let mut task = TaskSnapshot::new("NakaokuGW のIPv6アドレスは何に設定されてる？");
    let mut iface_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"ipv4_addresses":["192.168.50.1"],"name":"LAN1","prefix_len":24,"status":"up"}],"metadata":{"generated_at":"2026-12-29T04:49:55Z","os_type":"yamaha","source_device":"NakaokuGW"},"version":"1.0"}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    iface_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"interfaces"}"#.to_string());
    iface_ev.source.success = Some(true);
    task.evidence.push(iface_ev);

    let PlanDecision::Observe { tool, target, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("must replan to fetch_config instead of asking user")
    };
    assert_eq!(tool, "fetch_config");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    {
        let prompts = model.prompts.lock().unwrap();
        assert_eq!(prompts.len(), 2);
        assert!(prompts[0].contains("Config checks: use fetch_config"));
        assert!(prompts[1].contains("tool=\"fetch_config\""));
    }

    let mut cfg_ev = crate::Evidence::from_tool(
        "ipv6 lan1 address 2001:db8::1/64",
        Some("NakaokuGW".into()),
        Some("fetch_config".into()),
    );
    cfg_ev.source.request = Some(r#"{"device":"NakaokuGW"}"#.to_string());
    cfg_ev.source.success = Some(true);
    task.evidence.push(cfg_ev);

    assert!(observed_request(
        &task,
        "fetch_config",
        Some("NakaokuGW"),
        &serde_json::json!({}),
        &inventory,
    )
    .is_some());

    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("must finish once config is observed")
    };
    assert!(brief.contains("2001:db8::1/64"));
}

#[test]
fn failed_observation_does_not_suppress_ask_human_for_fetch_config() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "fetch_config".into()];
    let model = Model {
        replies: Mutex::new(
            vec![Ok(
                r#"{"action_type":"ASK_HUMAN","objective":"接続失敗を報告","final_answer":"機器へ接続できませんでした。"}"#
                    .into(),
            )]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };

    let mut task = TaskSnapshot::new("NakaokuGW のIPv6アドレスは何に設定されてる？");
    let mut failed = crate::Evidence::from_tool(
        "SSH connection timed out",
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    failed.source.success = Some(false);
    task.evidence.push(failed);

    let result = crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap();
    assert!(matches!(result, PlanDecision::AskUser { .. }));
    assert_eq!(model.prompts.lock().unwrap().len(), 1);
}

#[test]
fn port_diagram_live_ip_observes_registered_device_interfaces_instead_of_localhost_ip_info() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "get_state".into(),
        "network_get_ip_info".into(),
        "self_network_port_diagram".into(),
    ];
    let plotter_reply = serde_json::json!({
        "tool_name": "self_network_port_diagram",
        "params": {
            "hostname": "NakaokuGW",
            "model": "NVR510",
            "ports": [
                {"port": "LAN1-1", "status": "unused"},
                {"port": "WAN", "status": "up", "ip": "124.245.62.138/30"}
            ],
            "notes": ["LAN1: 192.168.50.1/24"]
        }
    })
    .to_string();
    let model = Model {
        replies: Mutex::new(vec![Ok(plotter_reply)].into()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };

    let mut task = TaskSnapshot::new("NakaokuGW のポート収容図に今のIPアドレスを追加して書いて");
    task.evidence.push(crate::Evidence::from_tool(
        r#"{"device_name":"NakaokuGW","system":{"model":"NVR510"}}"#,
        Some("NakaokuGW".into()),
        Some("graph_system_info".into()),
    ));
    // Even if a prior localhost ip info observation exists, it must not satisfy
    // live observation for a registered remote device; get_state interfaces must run first.
    task.evidence.push(crate::Evidence::from_tool(
        "en0: inet 192.168.50.16",
        Some("localhost".into()),
        Some("network_get_ip_info".into()),
    ));

    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic get_state interfaces observation")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "interfaces");
    assert_eq!(args["refresh"], true);
    assert!(model.prompts.lock().unwrap().is_empty());

    let mut if_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"name":"LAN1","status":"up","ipv4_addresses":["192.168.50.1"],"prefix_len":24},{"name":"LAN2","status":"up","ipv4_addresses":["124.245.62.138"],"prefix_len":30}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    if_ev.source.request = Some(args.to_string());
    if_ev.source.success = Some(true);
    task.evidence.push(if_ev);

    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected Plotter self_network_port_diagram after get_state")
    };
    assert_eq!(tool, "self_network_port_diagram");
    assert_eq!(args["hostname"], "NakaokuGW");
}

#[test]
fn port_diagram_for_registered_device_observes_interfaces_even_without_status_keywords() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "self_network_port_diagram".into()];
    let plotter_reply = serde_json::json!({
        "tool_name": "self_network_port_diagram",
        "params": {
            "hostname": "NakaokuGW",
            "model": "NVR510",
            "ports": [
                {"port": "LAN1-1", "status": "up"},
                {"port": "LAN1-2", "status": "shutdown"},
                {"port": "WAN", "status": "up"}
            ]
        }
    })
    .to_string();
    let model = Model {
        replies: Mutex::new(vec![Ok(plotter_reply)].into()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };

    let mut task = TaskSnapshot::new("NakaokuGW のポート収容図を書いて");
    task.evidence.push(crate::Evidence::from_tool(
        r#"{"device_name":"NakaokuGW","system":{"model":"NVR510"}}"#,
        Some("NakaokuGW".into()),
        Some("graph_system_info".into()),
    ));

    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected get_state interfaces observation for registered device port diagram")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "interfaces");
    assert_eq!(args["refresh"], true);
    assert!(model.prompts.lock().unwrap().is_empty());

    // If interface collection fails, ask the user instead of drawing all-unused ports.
    let mut failed_task = task.clone();
    let mut failed_ev = crate::Evidence::from_tool(
        "SSH connection refused",
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    failed_ev.source.request = Some(args.to_string());
    failed_ev.source.success = Some(false);
    failed_task.evidence.push(failed_ev);
    let PlanDecision::AskUser { message } =
        crate::block_on(planner.plan_with_cancellation(&failed_task, false)).unwrap()
    else {
        panic!("expected AskUser when live interface collection fails")
    };
    assert!(message.contains("NakaokuGW"));
    assert!(message.contains("SSH connection refused"));

    // Once interface observation succeeds, Plotter runs and generates the port diagram.
    let mut ok_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"name":"LAN1","status":"up","ipv4_addresses":["192.168.50.1"],"prefix_len":24}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    ok_ev.source.request = Some(args.to_string());
    ok_ev.source.success = Some(true);
    task.evidence.push(ok_ev);

    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected Plotter self_network_port_diagram after get_state")
    };
    assert_eq!(tool, "self_network_port_diagram");
    assert_eq!(args["hostname"], "NakaokuGW");
}

#[test]
fn yamaha_port_diagram_with_physical_speed_fetches_show_status_and_system_model() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "get_state".into(),
        "network_show".into(),
        "self_network_port_diagram".into(),
    ];
    // Simulate local LLM dropping the final closing brace.
    let truncated_plotter_reply = r#"{"tool_name":"self_network_port_diagram","params":{"hostname":"NakaokuGW","model":"NVR510","ports":[{"port":"LAN1-1","status":"up","note":"1000BASE-T Full Duplex"},{"port":"LAN1-2","status":"shutdown"}]}"#;
    let model = Model {
        replies: Mutex::new(vec![Ok(truncated_plotter_reply.into())].into()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };

    let mut task = TaskSnapshot::new(
        "NakaokuGW のLAN1ポート1〜4の現在の物理リンク状態と、リンクアップしているポートの速度・デュプレックスをまとめてポート収容図を作ってください",
    );

    // 1. Live interfaces observation first.
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected get_state interfaces first")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "interfaces");
    let mut if_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"name":"LAN1","status":"up","ipv4_addresses":["192.0.2.1"],"prefix_len":24}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    if_ev.source.request = Some(args.to_string());
    if_ev.source.success = Some(true);
    task.evidence.push(if_ev);

    // 2. When graph_system_info is absent, automatically fetch get_state(system) for model.
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected get_state system when model is missing")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "system");
    let mut sys_ev = crate::Evidence::from_tool(
        r#"{"system":[{"model":"NVR510","name":"NakaokuGW"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    sys_ev.source.request = Some(args.to_string());
    sys_ev.source.success = Some(true);
    task.evidence.push(sys_ev);

    // 3. For Yamaha physical port link/speed/duplex queries, run `show status lan1`.
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected network_show show status lan1")
    };
    assert_eq!(tool, "network_show");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["command"], "show status lan1");
    let mut show_ev = crate::Evidence::from_tool(
        "LAN1\nPORT1: Auto Negotiation (1000BASE-T Full Duplex)\nPORT2: Auto Negotiation (Link Down)\n",
        Some("NakaokuGW".into()),
        Some("network_show".into()),
    );
    show_ev.source.request = Some(args.to_string());
    show_ev.source.success = Some(true);
    task.evidence.push(show_ev);

    // 4. Plotter sees model + physical ports and parses even without trailing `}`.
    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected self_network_port_diagram")
    };
    assert_eq!(tool, "self_network_port_diagram");
    assert_eq!(args["model"], "NVR510");
    assert_eq!(args["ports"][0]["note"], "1000BASE-T Full Duplex");
    let prompts = model.prompts.lock().unwrap();
    assert!(prompts[0].contains("1000BASE-T Full Duplex"));
}

#[test]
fn structured_final_answer_object_after_fetch_config_completes_without_error() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "fetch_config".into()];
    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"NakaokuGWのIPv6設定報告","tool":null,"target":null,"parameters":{},"final_answer":{"lan1":"dhcp-prefix@lan2::1/64","lan2":"dhcp"}}"#.into()),
                Ok("NakaokuGWのIPv6設定は以下の通りです。\n- lan1: dhcp-prefix@lan2::1/64\n- lan2: dhcp".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };

    let mut task = TaskSnapshot::new(
        "NakaokuGW に設定されているIPv6アドレスとIPv6関連インターフェース設定を読み取り専用で確認し、インターフェースごとに報告してください。設定変更はしないでください。",
    );
    let mut cfg_ev = crate::Evidence::from_tool(
        "ipv6 lan1 address dhcp-prefix@lan2::1/64\nipv6 lan2 address dhcp",
        Some("NakaokuGW".into()),
        Some("fetch_config".into()),
    );
    cfg_ev.source.request = Some(r#"{"device":"NakaokuGW"}"#.to_string());
    cfg_ev.source.success = Some(true);
    task.evidence.push(cfg_ev);

    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected Complete even when planner emits structured final_answer object")
    };
    assert!(brief.contains("lan1"));
    assert!(brief.contains("lan2"));
    let prompts = model.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[0].contains("Always set final_answer to a plain string"));
}

#[test]
fn ipv4_only_fetch_routing_replans_to_network_show_ipv6_instead_of_repeating_or_finishing() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "fetch_routing".into(),
        "network_show".into(),
        "fetch_config".into(),
    ];
    let ipv4_only_output = "宛先ネットワーク    ゲートウェイ     インタフェース  種別  付加情報\ndefault             -                 TUNNEL[1]    static\n192.168.50.0/24     192.168.50.1           LAN1  implicit";

    // Case 1: Planner repeats fetch_routing after IPv4-only result -> replans to network_show show ipv6 route.
    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"再確認","tool":"fetch_routing","target":"NakaokuGW","parameters":{}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"IPv6経路確認","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show ipv6 route"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new(
        "NakaokuGW の現在のルーティングテーブル（IPv4/IPv6）とデフォルトルートの状態を確認してください。",
    );
    let mut v4_ev = crate::Evidence::from_tool(
        ipv4_only_output,
        Some("NakaokuGW".into()),
        Some("fetch_routing".into()),
    );
    v4_ev.source.request = Some("{}".into());
    v4_ev.source.success = Some(true);
    task.evidence.push(v4_ev);

    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected replan to network_show for IPv6 routing")
    };
    assert_eq!(tool, "network_show");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["command"], "show ipv6 route");
    assert_eq!(model.prompts.lock().unwrap().len(), 2);
    assert!(model.prompts.lock().unwrap()[1].contains("show ipv6 route"));

    // Case 2: Planner tries premature FINISH with missing IPv6 -> replans to network_show.
    let model_finish = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"完了","tool":null,"target":null,"parameters":{},"final_answer":"IPv6ルーティングテーブルに関する情報は提供されていません。"}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"IPv6経路確認","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show ipv6 route"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner_finish = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model_finish,
        worker: &model_finish,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner_finish.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected premature FINISH to replan to network_show")
    };
    assert_eq!(tool, "network_show");
    assert_eq!(args["command"], "show ipv6 route");

    // Case 3: When fetch_routing already includes IPv6 routes, FINISH completes immediately.
    let mut task_with_v6 = TaskSnapshot::new(
        "NakaokuGW の現在のルーティングテーブル（IPv4/IPv6）とデフォルトルートの状態を確認してください。",
    );
    let mut both_ev = crate::Evidence::from_tool(
        format!("{ipv4_only_output}\ndefault fe80::1 LAN2 static\n2001:db8::/64 - LAN1 implicit"),
        Some("NakaokuGW".into()),
        Some("fetch_routing".into()),
    );
    both_ev.source.request = Some("{}".into());
    both_ev.source.success = Some(true);
    task_with_v6.evidence.push(both_ev);
    let model_done = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"完了","tool":null,"target":null,"parameters":{},"final_answer":"IPv4/IPv6両方の経路を確認しました。"}"#.into()),
                Ok("IPv4/IPv6両方の経路を確認しました。".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner_done = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model_done,
        worker: &model_done,
        approval: &approval,
    };
    let PlanDecision::Complete { brief } =
        crate::block_on(planner_done.plan_with_cancellation(&task_with_v6, false)).unwrap()
    else {
        panic!("expected Complete when fetch_routing includes both IPv4 and IPv6")
    };
    assert!(brief.contains("IPv4/IPv6"));
}

#[test]
fn observed_request_tracks_fetch_routing_family_and_covers_subfamilies_when_all() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let mut task_v4 = TaskSnapshot::new("route check");
    let mut ev_v4 = crate::Evidence::from_tool(
        "192.168.50.0/24",
        Some("NakaokuGW".into()),
        Some("fetch_routing".into()),
    );
    ev_v4.source.request = Some(r#"{"family":"ipv4"}"#.into());
    ev_v4.source.success = Some(true);
    task_v4.evidence.push(ev_v4);

    assert!(observed_request(
        &task_v4,
        "fetch_routing",
        Some("NakaokuGW"),
        &serde_json::json!({"family": "ipv4"}),
        &inventory
    )
    .is_some());
    assert!(observed_request(
        &task_v4,
        "fetch_routing",
        Some("NakaokuGW"),
        &serde_json::json!({"family": "ipv6"}),
        &inventory
    )
    .is_none());

    let mut task_all = TaskSnapshot::new("route check");
    let mut ev_all = crate::Evidence::from_tool(
        "192.168.50.0/24\nfe80::/64",
        Some("NakaokuGW".into()),
        Some("fetch_routing".into()),
    );
    ev_all.source.request = Some("{}".into());
    ev_all.source.success = Some(true);
    task_all.evidence.push(ev_all);
    assert!(observed_request(
        &task_all,
        "fetch_routing",
        Some("NakaokuGW"),
        &serde_json::json!({"family": "ipv6"}),
        &inventory
    )
    .is_some());
}

#[test]
fn compound_arp_and_ndp_summary_bypasses_arp_shortcut_and_replans_missing_ndp() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let compound_goal =
        "NakaokuGW のARPテーブルおよびIPv6近隣探索（NDP）エントリの状態を確認して要約してください。";
    assert!(super::inventory::registered_arp_decision(
        &TaskSnapshot::new(compound_goal),
        &inventory
    )
    .is_none());
    assert!(super::inventory::registered_arp_decision(
        &TaskSnapshot::new("NakaokuGW のARPテーブルを確認して要約してください。"),
        &inventory
    )
    .is_none());

    let tools = vec!["get_state".into()];
    let devices = vec!["NakaokuGW".into()];
    let model = Model {
        replies: Mutex::new(
            vec![
                // Premature FINISH after only ARP must be replanned to NDP.
                Ok(r#"{"action_type":"FINISH","objective":"ARP完了","tool":null,"target":null,"parameters":{},"final_answer":"ARP確認完了"}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"NDP確認","tool":"get_state","target":"NakaokuGW","parameters":{"device":"NakaokuGW","resource":"ndp"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };

    let mut task = TaskSnapshot::new(compound_goal);
    let mut arp_ev = crate::Evidence::from_tool(
        r#"{"arp_table":[{"ip_address":"192.168.50.2","mac_address":"8a:5f:c5:67:8c:cf","interface":"LAN1(port1)","type":"dynamic","age_seconds":1150}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    arp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"arp"}"#.into());
    arp_ev.source.success = Some(true);
    task.evidence.push(arp_ev);

    // observed_request deduplicates get_state(resource="arp") regardless of redundant device/refresh fields.
    assert!(observed_request(
        &task,
        "get_state",
        Some("NakaokuGW"),
        &serde_json::json!({"resource": "arp", "refresh": false}),
        &inventory
    )
    .is_some());

    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected replan to get_state resource=ndp")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "ndp");
    assert_eq!(model.prompts.lock().unwrap().len(), 2);
    assert!(model.prompts.lock().unwrap()[1].contains("ndp"));

    // Once NDP is also observed, FINISH proceeds to present_completion summary.
    let mut ndp_ev = crate::Evidence::from_tool(
        r#"{"ndp":[{"vrf":"global","interface":"LAN1","ip_address":"fe80::1","link_layer_address":"00:11:22:33:44:55","neighbor_state":"REACHABLE"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    ndp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"ndp"}"#.into());
    ndp_ev.source.success = Some(true);
    task.evidence.push(ndp_ev);

    let done_model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"ARPとNDPを要約","tool":null,"target":null,"parameters":{},"final_answer":"ARP 1件・NDP 1件を確認しました。"}"#.into()),
                Ok("NakaokuGW のARPテーブルは1件（192.168.50.2, TTL 1150秒）、IPv6 NDPエントリは1件（fe80::1, REACHABLE）です。".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let done_planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &done_model,
        worker: &done_model,
        approval: &approval,
    };
    let PlanDecision::Complete { brief } =
        crate::block_on(done_planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected Complete summary after both ARP and NDP are observed")
    };
    assert!(brief.contains("ARP") && brief.contains("NDP"));
}

#[test]
fn network_show_validation_invalid_json_and_cli_error_replan_to_get_state_system() {
    let inventory = vec![RegisteredDevice {
        id: None,
        hostname: "NakaokuGW".into(),
        ip: Some("192.168.50.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let tools = vec!["get_state".into(), "network_show".into()];
    let devices = vec!["NakaokuGW".into()];
    let approval = Approval(Mutex::new(0));

    // Case 1: Piped network_show fails validation on attempt 0 and replans to get_state(system).
    let piped_model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"check system","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show status \| grep version"}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"check system","tool":"get_state","target":"NakaokuGW","parameters":{"device":"NakaokuGW","resource":"system"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &piped_model,
        worker: &piped_model,
        approval: &approval,
    };
    let task = TaskSnapshot::new(
        "NakaokuGWのバージョン情報、稼働時間（uptime）、およびCPU・メモリ使用状況を確認してください。",
    );
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected replan to get_state resource=system")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "system");
    let prompts = piped_model.prompts.lock().unwrap();
    assert!(prompts[0].contains("\"resource\":\"system\""));
    assert!(prompts[1].contains("network_show accepts one bounded read-only show command"));

    // Case 2: Unrecoverable planner JSON syntax error retries once on attempt 0.
    let bad_json_model = Model {
        replies: Mutex::new(
            vec![
                Ok("{invalid json".into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"check system","tool":"get_state","target":"NakaokuGW","parameters":{"device":"NakaokuGW","resource":"system"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let bad_json_planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &bad_json_model,
        worker: &bad_json_model,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(bad_json_planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected attempt-0 retry after invalid planner JSON")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(args["resource"], "system");

    // Case 3: Previous network_show returned Yamaha CLI error -> replans premature ASK_HUMAN to get_state(system).
    let mut err_task = TaskSnapshot::new(
        "NakaokuGW のバージョン情報、稼働時間（uptime）、CPU・メモリ等のリソース状況を確認してください。",
    );
    let mut show_err = crate::Evidence::from_tool(
        "エラー: コマンド名を確認してください",
        Some("NakaokuGW".into()),
        Some("network_show".into()),
    );
    show_err.source.request = Some(r#"{"command":"show version"}"#.into());
    show_err.source.success = Some(true);
    err_task.evidence.push(show_err);
    let recover_model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"ASK_HUMAN","objective":"コマンド確認","tool":null,"target":null,"parameters":{},"final_answer":"コマンドを確認してください"}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"システム状態取得","tool":"get_state","target":"NakaokuGW","parameters":{"device":"NakaokuGW","resource":"system"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let recover_planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &recover_model,
        worker: &recover_model,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(recover_planner.plan_with_cancellation(&err_task, false)).unwrap()
    else {
        panic!("expected CLI error replan to get_state resource=system")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(args["resource"], "system");
}

#[test]
fn large_reference_material_is_bounded_and_arp_ndp_falls_back_on_repeated_non_json() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "network_show".into()];
    let huge_reference = "Furukawa Fitelnet manual detail line\n".repeat(600);
    assert!(huge_reference.len() > 18000);
    let model = Model {
        replies: Mutex::new(
            vec![
                Ok("どのような診断、操作、トラブルシューティングが必要ですか？".into()),
                Ok("```json\n{\"action_type\":\"OBSERVE\"".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: &huge_reference,
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let task = TaskSnapshot::new(
        "NakaokuGW の ARP / NDP テーブルを確認し、現在認識されている隣接デバイス（IPアドレス、MACアドレス、インターフェース、状態）の一覧を教えてください。",
    );
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback to get_state(ndp)")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "ndp");

    let prompts = model.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[0].contains("[reference material truncated for planner context]"));
    assert!(prompts[0].len() < huge_reference.len());
    assert!(prompts[1].contains("(omitted on retry to preserve planner context)"));
    assert!(!prompts[1].contains("Furukawa Fitelnet manual detail line"));
}

#[test]
fn mac_diagram_with_ip_request_fetches_arp_and_embeds_resolved_addresses() {
    let model = Model {
        replies: Mutex::new(
            vec![Ok(
                r#"{"action_type":"OBSERVE","objective":"MACアドレステーブル取得","tool":"get_state","target":"NakaokuGW","parameters":{"device":"NakaokuGW","resource":"mac_entry"}}"#.into(),
            )]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "self_network_nwdiag".into()];
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let mut task = TaskSnapshot::new(
        "NakaokuGW のMACアドレステーブルを元に、接続されている端末のIPアドレスを追記したネットワーク図を書いて",
    );

    // Step 1: Requests mac_entry.
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected initial get_state observation")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "mac_entry");

    let mut mac_ev = crate::Evidence::from_tool(
        r#"{"mac_entry":[{"interface":"LAN1 port 1","mac_address":"00:00:5e:00:53:10","vlan":1},{"interface":"LAN1 port 1","mac_address":"00:00:5e:00:53:11","vlan":1}],"metadata":{"source_device":"NakaokuGW","resource":"mac_entry"}}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    mac_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"mac_entry"}"#.into());
    mac_ev.source.success = Some(true);
    task.evidence.push(mac_ev);

    // Step 2: Must deterministically request ARP before plotting.
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected get_state(arp) observation before plotting")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "arp");

    let mut arp_ev = crate::Evidence::from_tool(
        r#"{"arp_table":[{"interface":"LAN1(port1)","ip_address":"192.0.2.20","mac_address":"00:00:5e:00:53:10","type":"dynamic"}],"metadata":{"source_device":"NakaokuGW","resource":"arp"}}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    arp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"arp"}"#.into());
    arp_ev.source.success = Some(true);
    task.evidence.push(arp_ev);

    // Step 3: Produces nwdiag with resolved IP address on matching MAC node.
    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic self_network_nwdiag")
    };
    assert_eq!(tool, "self_network_nwdiag");
    let schema = args["schema"].as_str().unwrap();
    assert!(
        schema.contains("\"00:00:5e:00:53:10\" [address = \"192.0.2.20\"];"),
        "{schema}"
    );
    assert!(schema.contains("\"00:00:5e:00:53:11\";"), "{schema}");
    crate::nwdiag::validate_nwdiag_schema(schema).unwrap();
}

#[test]
fn observe_with_null_tool_retries_on_attempt_zero_and_falls_back_on_exhaustion() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "get_state".into(),
        "fetch_routing".into(),
        "fetch_config".into(),
        "network_show".into(),
    ];

    let mut task = TaskSnapshot::new(
        "NakaokuGW について、現在のシステム稼働状況、全インターフェースのリンク状態とIPv4/IPv6アドレス構成、IPv4およびIPv6のルーティングテーブル、さらにARPテーブルとNDPネイバーテーブルを確認してください。設定変更は行わないでください。",
    );
    let mut sys_ev = crate::Evidence::from_tool(
        r#"{"system":[{"model":"NVR510","name":"NakaokuGW"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    sys_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"system"}"#.into());
    sys_ev.source.success = Some(true);
    task.evidence.push(sys_ev);

    // Case 1: Planner returns OBSERVE with tool=null on attempt 0 -> retries and succeeds on attempt 1.
    let model_retry = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"check interfaces","tool":null,"target":"NakaokuGW","parameters":{}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"check interfaces","tool":"get_state","target":"NakaokuGW","parameters":{"device":"NakaokuGW","resource":"interfaces"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner_retry = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model_retry,
        worker: &model_retry,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner_retry.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected retry to produce concrete get_state observation")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "interfaces");
    let prompts = model_retry.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[1].contains("action Observe requires a tool"));

    // Case 2: Both attempts omit tool -> falls back deterministically instead of failing.
    let model_exhausted = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"next step","tool":null,"target":"NakaokuGW","parameters":{}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"next step","tool":null,"target":"NakaokuGW","parameters":{}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner_exhausted = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model_exhausted,
        worker: &model_exhausted,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner_exhausted.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback after repeated tool=null")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "ndp");

    // Case 3: Attempt 0 omits tool, attempt 1 repeats an already-completed observation -> falls back deterministically.
    let mut iface_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"name":"LAN1","status":"up"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    iface_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"interfaces"}"#.into());
    iface_ev.source.success = Some(true);
    task.evidence.push(iface_ev);
    let model_dup = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"next step","tool":null,"target":"NakaokuGW","parameters":{}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"repeat interfaces","tool":"get_state","target":"NakaokuGW","parameters":{"resource":"interfaces"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner_dup = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model_dup,
        worker: &model_dup,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner_dup.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback after attempt-1 duplicate")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "ndp");
}

#[test]
fn compound_readonly_goal_replans_premature_finish_and_bounds_multi_evidence_prompt() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "get_state".into(),
        "fetch_routing".into(),
        "fetch_config".into(),
    ];
    let mut task = TaskSnapshot::new(
        "NakaokuGW のシステム稼働状況、全インターフェースのリンク状態とIPv4/IPv6アドレス構成、IPv4/IPv6ルーティングテーブル、ARP/NDPテーブルを確認してください。",
    );
    let mut sys_ev = crate::Evidence::from_tool(
        format!(
            "{{\"system\":[{{\"model\":\"NVR510\",\"note\":\"{}\"}}]}}",
            "x".repeat(3000)
        ),
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    sys_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"system"}"#.into());
    sys_ev.source.success = Some(true);
    task.evidence.push(sys_ev);

    let mut ndp_ev = crate::Evidence::from_tool(
        format!("{{\"ndp\":[{{\"interface\":\"LAN1\",\"ip_address\":\"fe80::1\",\"neighbor_state\":\"STALE\",\"extra\":\"{}\"}}]}}", "y".repeat(3000)),
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    ndp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"ndp"}"#.into());
    ndp_ev.source.success = Some(true);
    task.evidence.push(ndp_ev);

    let mut arp_ev = crate::Evidence::from_tool(
        r#"{"arp_table":[{"interface":"LAN1","ip_address":"192.0.2.2","mac_address":"00:00:5e:00:53:20"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    arp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"arp"}"#.into());
    arp_ev.source.success = Some(true);
    task.evidence.push(arp_ev);

    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"完了","final_answer":"システムとNDPを確認しました"}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"インターフェース確認","tool":"get_state","target":"NakaokuGW","parameters":{"device":"NakaokuGW","resource":"interfaces"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected premature FINISH to replan to missing resource")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["resource"], "interfaces");

    let prompts = model.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[0].contains("[truncated for planner context; total"));
    assert!(prompts[1].contains("This compound request still has unobserved items"));
}

#[test]
fn compound_health_check_preserves_ndp_summary_and_enforces_routing_counters_and_config() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "get_state".into(),
        "fetch_routing".into(),
        "fetch_config".into(),
        "network_show".into(),
    ];
    let mut task = TaskSnapshot::new(
        "NakaokuGW の現在の運用健全性を総合点検してください。実機から (1) 機種・OS/ファームウェアバージョン・稼働時間およびCPU/メモリリソース状況、(2) 全物理・論理インターフェースのリンク状態・エラーカウンタとIPv4/IPv6アドレス割り当て、(3) IPv4/IPv6ルーティングテーブルとデフォルトゲートウェイ、および (4) ARP/NDPテーブルによる近隣機器の到達状況 を確認し、設定と実稼働状態の整合性や異常兆候の有無を整理して報告してください。設定変更は絶対に行わないでください。",
    );

    let mut sys_ev = crate::Evidence::from_tool(
        r#"{"system":[{"model":"NVR510","name":"NakaokuGW","uptime":"600日"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    sys_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"system"}"#.into());
    sys_ev.source.success = Some(true);
    task.evidence.push(sys_ev);

    let mut ndp_entries = Vec::new();
    for i in 0..1004 {
        ndp_entries.push(serde_json::json!({
            "interface": "LAN1",
            "ip_address": format!("2001:db8:1::{i:x}"),
            "neighbor_state": "STALE"
        }));
    }
    for i in 0..7 {
        ndp_entries.push(serde_json::json!({
            "interface": "LAN1",
            "ip_address": format!("2001:db8:1:1::{i:x}"),
            "neighbor_state": "REACHABLE"
        }));
    }
    ndp_entries.push(serde_json::json!({
        "interface": "LAN2",
        "ip_address": "fe80::1",
        "neighbor_state": "REACHABLE"
    }));
    let mut ndp_ev = crate::Evidence::from_tool(
        serde_json::json!({
            "metadata": {"source_device": "NakaokuGW", "resource": "ndp"},
            "ndp": ndp_entries
        })
        .to_string(),
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    ndp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"ndp"}"#.into());
    ndp_ev.source.success = Some(true);
    task.evidence.push(ndp_ev);

    let mut if_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"name":"LAN1","status":"up","ipv4_addresses":["192.0.2.1"],"prefix_len":24}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    if_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"interfaces"}"#.into());
    if_ev.source.success = Some(true);
    task.evidence.push(if_ev);

    let mut arp_ev = crate::Evidence::from_tool(
        r#"{"arp_table":[{"interface":"LAN1","ip_address":"192.0.2.2","mac_address":"00:00:5e:00:53:20"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    arp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"arp"}"#.into());
    arp_ev.source.success = Some(true);
    task.evidence.push(arp_ev);

    // Step 1: Even if planner returns FINISH twice, must preserve ndp_summary in prompt and fall back to fetch_routing.
    let approval = Approval(Mutex::new(0));
    let model1 = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"done","final_answer":"ok"}"#.into()),
                Ok(r#"{"action_type":"FINISH","objective":"done","final_answer":"ok"}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner1 = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model1,
        worker: &model1,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, .. } =
        crate::block_on(planner1.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback to fetch_routing")
    };
    assert_eq!(tool, "fetch_routing");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    {
        let prompts = model1.prompts.lock().unwrap();
        assert!(prompts[0].contains("ndp_total_count"), "{}", prompts[0]);
        assert!(prompts[0].contains("1004"), "{}", prompts[0]);
    }

    // Step 2: After fetch_routing (with IPv6 route), repeated FINISH falls back to network_show("show status lan1") for error counters.
    let mut route_ev = crate::Evidence::from_tool(
        "default - TUNNEL[1] static\ndefault fe80::1 LAN2(DHCP) static",
        Some("NakaokuGW".into()),
        Some("fetch_routing".into()),
    );
    route_ev.source.request = Some(r#"{"device":"NakaokuGW"}"#.into());
    route_ev.source.success = Some(true);
    task.evidence.push(route_ev);

    let model2 = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"done","final_answer":"ok"}"#.into()),
                Ok(r#"{"action_type":"FINISH","objective":"done","final_answer":"ok"}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner2 = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model2,
        worker: &model2,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner2.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback to network_show for error counters")
    };
    assert_eq!(tool, "network_show");
    assert_eq!(args["command"], "show status lan1");

    // Step 3: After error counter check, repeated FINISH falls back to fetch_config for IPv6 addresses & config consistency.
    let mut status_ev = crate::Evidence::from_tool(
        "LAN1 受信エラー: 0 送信エラー: 0",
        Some("NakaokuGW".into()),
        Some("network_show".into()),
    );
    status_ev.source.request = Some(r#"{"command":"show status lan1"}"#.into());
    status_ev.source.success = Some(true);
    task.evidence.push(status_ev);

    let model3 = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"done","final_answer":"ok"}"#.into()),
                Ok(r#"{"action_type":"FINISH","objective":"done","final_answer":"ok"}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner3 = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model3,
        worker: &model3,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, .. } =
        crate::block_on(planner3.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback to fetch_config")
    };
    assert_eq!(tool, "fetch_config");
}

#[test]
fn routing_ipv6_config_arp_ndp_recognizes_device_param_target_and_redirects_duplicate_verify_to_fetch_config(
) {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "get_state".into(),
        "fetch_routing".into(),
        "fetch_arp".into(),
        "fetch_config".into(),
    ];
    let mut task = TaskSnapshot::new(
        "NakaokuGW のルーティングテーブルと IPv6 設定を実機から取得し、デフォルトゲートウェイおよび各宛先ネットワークの出力インターフェースとネクストホップを整理したうえで、ARP および NDP の実測エントリと整合しているか確認して",
    );

    let mut route_ev = crate::Evidence::from_tool(
        "default - TUNNEL[1] static\n2001:db8:1::/64 - LAN1 implicit",
        Some("NakaokuGW".into()),
        Some("fetch_routing".into()),
    );
    route_ev.source.request = Some(r#"{"device":"NakaokuGW"}"#.into());
    route_ev.source.success = Some(true);
    task.evidence.push(route_ev);

    let mut arp_ev = crate::Evidence::from_tool(
        r#"{"arp_table":[{"interface":"LAN1","ip_address":"192.0.2.2","mac_address":"00:00:5e:00:53:20"}]}"#,
        Some("NakaokuGW".into()),
        Some("fetch_arp".into()),
    );
    arp_ev.source.request = Some(r#"{}"#.into());
    arp_ev.source.success = Some(true);
    task.evidence.push(arp_ev);

    // Simulate an earlier get_state(interfaces) so only IPv6 config remains unobserved,
    // plus get_state(ndp) where top-level target was omitted (recorded as None)
    // and only parameters.device / metadata.source_device identified NakaokuGW.
    let mut if_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"name":"LAN1","status":"up","ipv4_addresses":["192.0.2.1"],"prefix_len":24}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    if_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"interfaces"}"#.into());
    if_ev.source.success = Some(true);
    task.evidence.push(if_ev);

    let mut ndp_ev = crate::Evidence::from_tool(
        r#"{"metadata":{"source_device":"NakaokuGW","resource":"ndp"},"ndp":[{"interface":"LAN1","ip_address":"fe80::1","neighbor_state":"STALE"}]}"#,
        None,
        Some("get_state".into()),
    );
    ndp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"ndp"}"#.into());
    ndp_ev.source.success = Some(true);
    task.evidence.push(ndp_ev);

    // Model repeats VERIFY on fetch_routing twice; planner must redirect to fetch_config, never re-observe ndp or ask_user.
    let approval = Approval(Mutex::new(0));
    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"VERIFY","objective":"recheck routing","tool":"fetch_routing","target":"NakaokuGW","parameters":{}}"#.into()),
                Ok(r#"{"action_type":"VERIFY","objective":"recheck routing","tool":"fetch_routing","target":"NakaokuGW","parameters":{}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback to fetch_config")
    };
    assert_eq!(tool, "fetch_config");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    {
        let prompts = model.prompts.lock().unwrap();
        assert_eq!(prompts.len(), 2);
        assert!(prompts[1].contains("fetch_config"), "{}", prompts[1]);
    }

    // Also verify finalize_decision populates missing top-level target from parameters.device.
    let empty_task = TaskSnapshot::new("NakaokuGW のNDPを確認してください");
    let model_omit_target = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"check ndp","tool":"get_state","target":null,"parameters":{"device":"NakaokuGW","resource":"ndp"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner_omit = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model_omit_target,
        worker: &model_omit_target,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, .. } =
        crate::block_on(planner_omit.plan_with_cancellation(&empty_task, false)).unwrap()
    else {
        panic!("expected Observe decision")
    };
    assert_eq!(tool, "get_state");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
}

#[test]
fn tunnel_endpoint_query_redirects_to_fetch_config_when_tunnel_observation_lacks_dst() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "fetch_config".into()];
    let mut task = TaskSnapshot::new(
        "NakaokuGW のIPIPトンネル1の現在の稼働状態と対向エンドポイントを読み取り専用で確認してください。",
    );
    let mut tunnel_ev = crate::Evidence::from_tool(
        r#"{"tunnel":[{"name":"TUNNEL[1]","status":"up","encapsulation":"IPIP"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    tunnel_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"tunnel"}"#.into());
    tunnel_ev.source.success = Some(true);
    task.evidence.push(tunnel_ev);

    let approval = Approval(Mutex::new(0));
    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"done","tool":null,"target":null,"parameters":{},"final_answer":"upです"}"#.into()),
                Ok(r#"{"action_type":"FINISH","objective":"done","tool":null,"target":null,"parameters":{},"final_answer":"upです"}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback to fetch_config")
    };
    assert_eq!(tool, "fetch_config");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
}

#[test]
fn repeated_invalid_planner_json_after_observations_finishes_via_presentation() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "get_state".into(),
        "fetch_config".into(),
        "network_show".into(),
    ];
    let mut task = TaskSnapshot::new(
        "NakaokuGW の MAC アドレステーブルと ARP テーブルを実機から取得し、LAN1 の各収容ポートに接続されている端末を MAC アドレス・IP アドレス・VLAN の対応表にまとめて、両テーブル間で一致しないエントリがないか確認して",
    );
    let mut mac_ev = crate::Evidence::from_tool(
        r#"{"mac_entry":[{"interface":"LAN1 port 1","mac_address":"00:00:5e:00:53:12","vlan":1}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    mac_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"mac_entry"}"#.into());
    mac_ev.source.success = Some(true);
    task.evidence.push(mac_ev);

    let mut arp_ev = crate::Evidence::from_tool(
        r#"{"arp_table":[{"interface":"LAN1(port1)","ip_address":"192.0.2.2","mac_address":"00:00:5e:00:53:12","type":"dynamic"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    arp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"arp"}"#.into());
    arp_ev.source.success = Some(true);
    task.evidence.push(arp_ev);

    let mut cfg_ev = crate::Evidence::from_tool(
        "ip lan1 address 192.0.2.1/24",
        Some("NakaokuGW".into()),
        Some("fetch_config".into()),
    );
    cfg_ev.source.request = Some(r#"{}"#.into());
    cfg_ev.source.success = Some(true);
    task.evidence.push(cfg_ev);

    let approval = Approval(Mutex::new(0));
    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(
                    "{\"action_type\":\"FINISH\",\"objective\":\"done\",\"reason\":[invalid]}"
                        .into(),
                ),
                Ok(
                    "{\"action_type\":\"FINISH\",\"objective\":\"done\",\"reason\":[invalid]}"
                        .into(),
                ),
                Ok(
                    "LAN1 port 1 の端末対応表: 00:00:5e:00:53:12 / 192.0.2.2 / VLAN 1（一致）。"
                        .into(),
                ),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected Complete fallback via present_completion after gathered evidence")
    };
    assert!(brief.contains("00:00:5e:00:53:12"), "{brief}");
}

#[test]
fn yamaha_system_and_lan1_lan2_counters_recover_from_cli_error_to_show_status_lan1_and_lan2() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "network_show".into()];
    let mut task = TaskSnapshot::new(
        "NakaokuGW の環境情報（CPU 使用率・メモリ使用率・起動時刻・シリアル番号）と LAN1/LAN2 の送受信パケット数およびエラー・オーバーフローカウンタを実機から取得し、現在の負荷や運用上の異常の有無を実測値に基づいて評価して",
    );
    let mut sys_ev = crate::Evidence::from_tool(
        r#"{"system":[{"model":"NVR510","name":"NakaokuGW","serial":"M4X206880","cpus":[{"interval":"5sec","usage_percent":5}],"memory":{"used_percent":20},"boot_time":"2025/05/08 15:01:16 +09:00"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    sys_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"system"}"#.into());
    sys_ev.source.success = Some(true);
    task.evidence.push(sys_ev);

    let mut bad_show = crate::Evidence::from_tool(
        "エラー: コマンド名を確認してください",
        Some("NakaokuGW".into()),
        Some("network_show".into()),
    );
    bad_show.source.request = Some(r#"{"command":"show interfaces"}"#.into());
    bad_show.source.success = Some(true);
    task.evidence.push(bad_show);

    let approval = Approval(Mutex::new(0));
    let model1 = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"check lan","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show interfaces"}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"check lan","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show interfaces"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner1 = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model1,
        worker: &model1,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner1.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback to show status lan1")
    };
    assert_eq!(tool, "network_show");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["command"], "show status lan1");

    let mut lan1_ev = crate::Evidence::from_tool(
        "LAN1\n受信パケット: 1000\n送信パケット: 900\n受信エラー: 0\n送信エラー: 0",
        Some("NakaokuGW".into()),
        Some("network_show".into()),
    );
    lan1_ev.source.request = Some(r#"{"command":"show status lan1"}"#.into());
    lan1_ev.source.success = Some(true);
    task.evidence.push(lan1_ev);

    let model2 = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"done","final_answer":"ok"}"#.into()),
                Ok(r#"{"action_type":"FINISH","objective":"done","final_answer":"ok"}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner2 = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model2,
        worker: &model2,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner2.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback to show status lan2")
    };
    assert_eq!(tool, "network_show");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert_eq!(args["command"], "show status lan2");
}

#[test]
fn two_evidence_dhcp_config_and_arp_preserves_full_config_in_prompt_and_finishes_on_duplicate() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["fetch_config".into(), "get_state".into()];
    let mut task = TaskSnapshot::new(
        "NakaokuGW の現在の設定から DHCP サーバーの配布アドレス範囲と LAN1 の IP アドレスを読み取り、実機の ARP テーブルに載っている 192.0.2.0/24 の端末がその配布範囲内に収まっているか、範囲外のアドレスがないか実測値で確認して",
    );

    let padding = (0..70)
        .map(|i| format!("ip filter {} pass * * tcp * *", 200100 + i))
        .collect::<Vec<_>>()
        .join("\n");
    let config_text = format!(
        "# NVR510\nip lan1 address 192.0.2.1/24\n{padding}\ndhcp service server\ndhcp scope 1 192.0.2.2-192.0.2.191/24\ndns host lan1\n"
    );
    assert!(config_text.len() > 1600 && config_text.len() < 4096);
    let mut cfg_ev = crate::Evidence::from_tool(
        config_text,
        Some("NakaokuGW".into()),
        Some("fetch_config".into()),
    );
    cfg_ev.source.request = Some("{}".into());
    cfg_ev.source.success = Some(true);
    task.evidence.push(cfg_ev);

    let arp_entries: Vec<serde_json::Value> = [2, 3, 4, 8, 10, 11, 12, 13, 14, 15, 16, 20, 22, 27]
        .into_iter()
        .map(|host| {
            serde_json::json!({
                "age_seconds": 100,
                "interface": "LAN1(port1)",
                "ip_address": format!("192.0.2.{host}"),
                "mac_address": format!("aa:bb:cc:dd:ee:{host:02x}"),
                "type": "dynamic"
            })
        })
        .collect();
    let arp_json = serde_json::json!({ "arp_table": arp_entries }).to_string();
    assert!(arp_json.len() > 1600 && arp_json.len() < 4096);
    let mut arp_ev =
        crate::Evidence::from_tool(arp_json, Some("NakaokuGW".into()), Some("get_state".into()));
    arp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"arp"}"#.into());
    arp_ev.source.success = Some(true);
    task.evidence.push(arp_ev);

    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"再確認","tool":"fetch_config","target":"NakaokuGW","parameters":{}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"ARP再確認","tool":"get_state","target":"NakaokuGW","parameters":{"device":"NakaokuGW","resource":"arp"}}"#.into()),
                Ok("DHCP範囲は 192.0.2.2-192.0.2.191/24、LAN1は 192.0.2.1/24 で、ARPテーブルの192.0.2.0/24端末はすべて範囲内です。".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };

    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected Complete instead of AskUser stop when all required observations succeeded")
    };
    assert!(brief.contains("192.0.2.2-192.0.2.191/24"), "{brief}");

    let prompts = model.prompts.lock().unwrap();
    assert_eq!(prompts.len(), 3);
    assert!(
        prompts[0].contains("dhcp scope 1 192.0.2.2-192.0.2.191/24"),
        "full dhcp scope must remain visible in 2-evidence planner prompt"
    );
    assert!(
        prompts[0].contains("192.0.2.27"),
        "all 14 LAN1 ARP entries must remain visible in 2-evidence planner prompt"
    );
    assert!(!prompts[0].contains("[truncated for planner context"));
}

#[test]
fn compact_observation_for_planner_preserves_summary_for_medium_tables() {
    let entries: Vec<serde_json::Value> = (1..=15)
        .map(|i| {
            serde_json::json!({
                "age_seconds": 600,
                "interface": if i == 1 { "LAN2" } else { "LAN1(port1)" },
                "ip_address": format!("192.0.2.{i}"),
                "mac_address": format!("aa:bb:cc:dd:ee:{i:02x}"),
                "type": "dynamic"
            })
        })
        .collect();
    let raw = serde_json::json!({ "arp_table": entries }).to_string();
    let compacted = super::planner::compact_observation_for_planner(&raw, 1600);
    let parsed: serde_json::Value =
        serde_json::from_str(&compacted).expect("compacted output should stay valid JSON");
    assert_eq!(parsed["arp_table_total_count"], 15);
    assert_eq!(parsed["arp_table_summary"]["by_interface"]["LAN2"], 1);
    assert_eq!(parsed["arp_table"].as_array().unwrap().len(), 3);
}

#[test]
fn compound_config_and_arp_goal_replans_missing_fetch_config_after_arp() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["fetch_config".into(), "get_state".into()];
    let mut task = TaskSnapshot::new(
        "NakaokuGW の現在の設定から DHCP サーバーの配布アドレス範囲と LAN1 の IP アドレスを読み取り、実機の ARP テーブルに載っている 192.0.2.0/24 の端末がその配布範囲内に収まっているか確認して",
    );
    let mut arp_ev = crate::Evidence::from_tool(
        r#"{"arp_table":[{"interface":"LAN1(port1)","ip_address":"192.0.2.2","mac_address":"00:00:5e:00:53:12"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    arp_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"arp"}"#.into());
    arp_ev.source.success = Some(true);
    task.evidence.push(arp_ev);

    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"完了","final_answer":"ARPのみ確認"}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"設定確認","tool":"fetch_config","target":"NakaokuGW","parameters":{}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };

    let PlanDecision::Observe { tool, target, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected premature FINISH to replan to fetch_config")
    };
    assert_eq!(tool, "fetch_config");
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
}

#[test]
fn elliptical_followup_stays_in_agent_and_reads_fact_instead_of_worker_rag() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "read_fact".into(),
        "get_state".into(),
        "fetch_config".into(),
    ];
    let task = TaskSnapshot::new("ソースIPは？");

    let inference = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"ASK_HUMAN","objective":"確認","final_answer":"対象が不明です"}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"Fact確認","tool":"read_fact","target":null,"parameters":{"fact_id":"F-00526676"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let worker = Model {
        replies: Mutex::new(vec![Ok("worker should not run".into())].into()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "- [F-00526676] NakaokuGW | tunnel | 1/4 up | 0s ago",
        history: "直前のユーザー発話: NakaokuGW のIPIPトンネル1の現在の稼働状態と対向エンドポイントを読み取り専用で確認してください。\n直前の応答要約: TUNNEL[1] の稼働状態は up であり、対向エンドポイントは 2001:db8::64 です。\n（※対象の特定専用。観測事実の根拠には使用禁止）",
        attachments: "",
        reference_material: "unrelated RAG material",
        inference: &inference,
        worker: &worker,
        approval: &approval,
    };

    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected follow-up to stay in AgentPlanner and observe/read_fact")
    };
    assert_eq!(tool, "read_fact");
    assert_eq!(args["fact_id"], "F-00526676");
    assert!(
        worker.prompts.lock().unwrap().is_empty(),
        "Worker must not hijack device follow-up questions"
    );
}

#[test]
fn elliptical_followup_falls_back_to_read_fact_if_planner_refuses_twice() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["read_fact".into(), "get_state".into()];
    let task = TaskSnapshot::new("ソースIPは？");

    let inference = Model {
        replies: Mutex::new(
            vec![
                Ok(
                    r#"{"action_type":"FINISH","objective":"回答","final_answer":"不明です"}"#
                        .into(),
                ),
                Ok(
                    r#"{"action_type":"FINISH","objective":"回答","final_answer":"不明です"}"#
                        .into(),
                ),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let worker = Model {
        replies: Mutex::new(vec![].into()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "- [F-00526676] NakaokuGW | tunnel | 1/4 up | 0s ago",
        history:
            "直前のユーザー発話: NakaokuGW のIPIPトンネル1の現在の稼働状態を確認してください。",
        attachments: "",
        reference_material: "",
        inference: &inference,
        worker: &worker,
        approval: &approval,
    };

    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected deterministic fallback to read_fact")
    };
    assert_eq!(tool, "read_fact");
    assert_eq!(args["fact_id"], "F-00526676");
}

#[test]
fn network_get_ip_info_on_remote_device_falls_back_to_read_fact() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "network_get_ip_info".into(),
        "read_fact".into(),
        "get_state".into(),
        "fetch_config".into(),
    ];
    let task = TaskSnapshot::new("ソースIPは？");

    let inference = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"IP確認","tool":"network_get_ip_info","target":"NakaokuGW","parameters":{}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"IP確認","tool":"network_get_ip_info","target":"NakaokuGW","parameters":{}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let worker = Model {
        replies: Mutex::new(vec![].into()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "- [F-1453af20] NakaokuGW | tunnel | 1/4 up | 0s ago",
        history: "直前のユーザー発話: NakaokuGW のIPIPトンネル1の現在の稼働状態と対向エンドポイントを読み取り専用で確認してください。",
        attachments: "",
        reference_material: "",
        inference: &inference,
        worker: &worker,
        approval: &approval,
    };

    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected fallback to read_fact when network_get_ip_info targets a remote device")
    };
    assert_eq!(tool, "read_fact");
    assert_eq!(args["fact_id"], "F-1453af20");
    assert!(
        inference.prompts.lock().unwrap()[1].contains("read_fact"),
        "retry prompt should guide the planner to read_fact"
    );
}

#[test]
fn physical_port_link_status_finishes_on_duplicate_network_show_instead_of_asking_user() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "network_show".into()];
    let mut task = TaskSnapshot::new(
        "NakaokuGW のLAN1ポート1〜4の現在の物理リンク状態と、リンクアップしているポートの速度・デュプレックスを読み取り専用で確認してください。",
    );

    let mut iface_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"ipv4_addresses":["192.0.2.1"],"name":"LAN1","prefix_len":24,"status":"up"}],"version":"1.0"}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    iface_ev.source.request = Some(r#"{"resource":"interfaces","refresh":true}"#.into());
    iface_ev.source.success = Some(true);
    task.evidence.push(iface_ev);

    let mut show_ev = crate::Evidence::from_tool(
        "LAN1\nIPアドレス: 192.0.2.1/24\nイーサネットアドレス: 00:00:5e:00:53:01\n動作モード設定: Type (Link status)\nPORT1: Auto Negotiation (1000BASE-T Full Duplex)\nPORT2: Auto Negotiation (Link Down)\nPORT3: Auto Negotiation (Link Down)\nPORT4: Auto Negotiation (Link Down)",
        Some("NakaokuGW".into()),
        Some("network_show".into()),
    );
    show_ev.source.request = Some(r#"{"command":"show status lan1"}"#.into());
    show_ev.source.success = Some(true);
    task.evidence.push(show_ev);

    let inference = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"LAN1ポート確認","tool":"network_show","parameters":{"command":"show status lan1"}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"LAN1ポート確認","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show status lan1"}}"#.into()),
                Ok("LAN1のPORT1はリンクアップ（Auto Negotiation / 1000BASE-T Full Duplex）、PORT2〜PORT4はLink Downです。".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &inference,
        worker: &inference,
        approval: &approval,
    };

    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected physical port query to complete from collected observations on duplicate")
    };
    assert!(brief.contains("1000BASE-T Full Duplex"));
    assert!(brief.contains("PORT2"));
    assert_eq!(inference.prompts.lock().unwrap().len(), 3);
}

#[test]
fn l4_port_numbers_like_port22_and_port443_still_stop_on_duplicate() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["self_network_test_connection".into()];
    let mut task = TaskSnapshot::new("NakaokuGW のポート22とポート443を確認して");

    let mut ev = crate::Evidence::from_tool(
        "22/tcp 接続成功",
        Some("localhost".into()),
        Some("self_network_test_connection".into()),
    );
    ev.source.request = Some(r#"{"host":"NakaokuGW","port":22,"protocol":"tcp"}"#.into());
    ev.source.success = Some(true);
    task.evidence.push(ev);

    let repeat_port22 = r#"{"action_type":"VERIFY","objective":"SSH確認","tool":"self_network_test_connection","target":"localhost","parameters":{"host":"192.0.2.1","port":22,"protocol":"tcp"}}"#;
    let inference = Model {
        replies: Mutex::new(vec![Ok(repeat_port22.into()), Ok(repeat_port22.into())].into()),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &inference,
        worker: &inference,
        approval: &approval,
    };

    let PlanDecision::AskUser { message } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected incomplete L4 port check to stop with AskUser on duplicate")
    };
    assert!(message.contains("同じ確認の繰り返しを停止"));
}

#[test]
fn recovered_yamaha_cli_error_plus_valid_show_status_lan1_finishes_on_duplicate() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "network_show".into()];
    let mut task = TaskSnapshot::new(
        "NakaokuGW のLAN1ポート1〜4の現在の物理リンク状態と、リンクアップしているポートの速度・デュプレックスを読み取り専用で確認してください。",
    );

    let mut failed_show = crate::Evidence::from_tool(
        "エラー: コマンド名を確認してください",
        Some("NakaokuGW".into()),
        Some("network_show".into()),
    );
    failed_show.source.request = Some(r#"{"command":"show status lan1,lan2,lan3,lan4"}"#.into());
    failed_show.source.success = Some(true);
    task.evidence.push(failed_show);

    let mut iface_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"ipv4_addresses":["192.0.2.1"],"name":"LAN1","prefix_len":24,"status":"up"}],"version":"1.0"}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    iface_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"interfaces"}"#.into());
    iface_ev.source.success = Some(true);
    task.evidence.push(iface_ev);

    let mut show_ev = crate::Evidence::from_tool(
        "LAN1\nIPアドレス: 192.0.2.1/24\nイーサネットアドレス: 00:00:5e:00:53:01\n動作モード設定: Type (Link status)\nPORT1: Auto Negotiation (1000BASE-T Full Duplex)\nPORT2: Auto Negotiation (Link Down)\nPORT3: Auto Negotiation (Link Down)\nPORT4: Auto Negotiation (Link Down)",
        Some("NakaokuGW".into()),
        Some("network_show".into()),
    );
    show_ev.source.request = Some(r#"{"command":"show status lan1"}"#.into());
    show_ev.source.success = Some(true);
    task.evidence.push(show_ev);

    let inference = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"LAN1ポート確認","tool":"network_show","parameters":{"command":"show status lan1,lan2,lan3,lan4"}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"LAN1ポート確認","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show status lan1,lan2,lan3,lan4"}}"#.into()),
                Ok("LAN1のPORT1はリンクアップ（1000BASE-T Full Duplex）、PORT2〜PORT4はLink Downです。".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &inference,
        worker: &inference,
        approval: &approval,
    };

    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected recovered Yamaha CLI error to finish from valid show status lan1 evidence")
    };
    assert!(brief.contains("1000BASE-T Full Duplex"));
    assert!(brief.contains("PORT2"));
}

#[test]
fn invalid_yamaha_show_status_syntax_is_intercepted_before_execution_and_unrecovered_cli_error_still_stops(
) {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "network_show".into()];

    // Case 1: Model proposes `show status lan1 1-4` then `show status lan1,lan2,lan3,lan4` on empty evidence ->
    // intercepted deterministically without sending invalid Yamaha syntax to the device.
    let task_empty =
        TaskSnapshot::new("NakaokuGW のLAN1ポート1〜4の現在の物理リンク状態を確認してください。");
    let model_invalid = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"LAN1確認","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show status lan1 1-4"}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"LAN1確認","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show status lan1,lan2,lan3,lan4"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner1 = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model_invalid,
        worker: &model_invalid,
        approval: &approval,
    };
    let PlanDecision::Observe { tool, target, args } =
        crate::block_on(planner1.plan_with_cancellation(&task_empty, false)).unwrap()
    else {
        panic!("expected invalid Yamaha show status to fall back deterministically")
    };
    assert_eq!(target.as_deref(), Some("NakaokuGW"));
    assert!(
        tool == "get_state" || (tool == "network_show" && args["command"] == "show status lan1"),
        "unexpected fallback: tool={tool} args={args}"
    );
    assert!(model_invalid.prompts.lock().unwrap()[1].contains("Invalid Yamaha CLI command"));

    // Case 2: Unrecovered network_show CLI error (only get_state(interfaces), no valid network_show) still stops.
    let mut task_unrecovered =
        TaskSnapshot::new("NakaokuGW のLAN1ポート1〜4の現在の物理リンク状態を確認してください。");
    let mut iface_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"ipv4_addresses":["192.0.2.1"],"name":"LAN1","prefix_len":24,"status":"up"}],"version":"1.0"}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    iface_ev.source.request = Some(r#"{"device":"NakaokuGW","resource":"interfaces"}"#.into());
    iface_ev.source.success = Some(true);
    task_unrecovered.evidence.push(iface_ev);

    let mut only_err = crate::Evidence::from_tool(
        "エラー: コマンド名を確認してください",
        Some("NakaokuGW".into()),
        Some("network_show".into()),
    );
    only_err.source.request = Some(r#"{"command":"show status lan1"}"#.into());
    only_err.source.success = Some(true);
    task_unrecovered.evidence.push(only_err);

    let model_repeat_err = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"LAN1確認","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show status lan1"}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"LAN1確認","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show status lan1"}}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner2 = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model_repeat_err,
        worker: &model_repeat_err,
        approval: &approval,
    };
    let PlanDecision::AskUser { message } =
        crate::block_on(planner2.plan_with_cancellation(&task_unrecovered, false)).unwrap()
    else {
        panic!("expected unrecovered network_show CLI error to stop with AskUser")
    };
    assert!(message.contains("同じ確認の繰り返しを停止"));
}

#[test]
fn duplicate_get_state_system_with_omitted_or_empty_target_finishes_from_evidence() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "network_show".into()];

    let mut task = TaskSnapshot::new("NakaokuGW のuptimeを教えて");
    let mut sys_ev = crate::Evidence::from_tool(
        r#"{"metadata":{"collected_at":"2026-12-31T07:14:16.009600+00:00","os_type":"yamaha","resource":"system","source_device":"NakaokuGW"},"system":[{"boot_time":"2025/05/08 15:01:16 +09:00","model":"NVR510","name":"NakaokuGW","uptime":"602日 01:12:59"}],"version":"router-constrained-index-v1"}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    sys_ev.source.request = Some(r#"{"resource":"system"}"#.into());
    sys_ev.source.success = Some(true);
    task.evidence.push(sys_ev);

    // Also verify observed_request treats empty target the same as omitted target.
    assert!(observed_request(
        &task,
        "get_state",
        Some(""),
        &serde_json::json!({"device": "NakaokuGW", "resource": "system"}),
        &inventory,
    )
    .is_some());

    // Model omits target (null) on attempt 0 and returns empty target ("") on attempt 1,
    // then formats the final answer during completion presentation.
    let approval = Approval(Mutex::new(0));
    let model = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"uptime確認","tool":"get_state","target":null,"parameters":{"resource":"system"}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"uptime確認","tool":"get_state","target":"","parameters":{"resource":"system"}}"#.into()),
                Ok("NakaokuGW の稼働時間（uptime）は 602日 01:12:59 です。".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &model,
        worker: &model,
        approval: &approval,
    };
    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected Complete instead of letting duplicate Observe leak to ChatService")
    };
    assert!(brief.contains("602日 01:12:59"), "{brief}");
    let prompts = model.prompts.lock().unwrap();
    assert!(prompts[1].contains("The proposed operation already succeeded"));
}

#[test]
fn yamaha_physical_port_query_finishes_from_show_status_lan1_without_forcing_get_state() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec!["get_state".into(), "network_show".into()];
    let mut task = TaskSnapshot::new(
        "NakaokuGW のLAN1ポート1〜4の現在の物理リンク状態と、リンクアップしているポートの速度・デュプレックスを読み取り専用で確認してください。",
    );

    let mut show_ev = crate::Evidence::from_tool(
        "LAN1\nIPアドレス: 192.0.2.1/24\nイーサネットアドレス: 00:00:5e:00:53:01\n動作モード設定: Type (Link status)\nPORT1: Auto Negotiation (1000BASE-T Full Duplex)\nPORT2: Auto Negotiation (Link Down)\nPORT3: Auto Negotiation (Link Down)\nPORT4: Auto Negotiation (Link Down)",
        Some("NakaokuGW".into()),
        Some("network_show".into()),
    );
    show_ev.source.request = Some(r#"{"command":"show status lan1"}"#.into());
    show_ev.source.success = Some(true);
    task.evidence.push(show_ev);

    let inference = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"OBSERVE","objective":"LAN1ポート確認","tool":"network_show","parameters":{"command":"show status lan1"}}"#.into()),
                Ok(r#"{"action_type":"OBSERVE","objective":"LAN1ポート確認","tool":"network_show","target":"NakaokuGW","parameters":{"command":"show status lan1"}}"#.into()),
                Ok("LAN1のPORT1はリンクアップ（1000BASE-T Full Duplex）、PORT2〜PORT4はLink Downです。".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history: "",
        attachments: "",
        reference_material: "",
        inference: &inference,
        worker: &inference,
        approval: &approval,
    };

    let PlanDecision::Complete { brief } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected Yamaha physical port query to finish from show status lan1 without forcing get_state")
    };
    assert!(brief.contains("1000BASE-T Full Duplex"), "{brief}");
    assert!(brief.contains("PORT2"), "{brief}");
}

#[test]
fn latency_followup_does_not_finish_after_system_info_alone() {
    let inventory = vec![RegisteredDevice {
        id: Some("dev-1".into()),
        hostname: "NakaokuGW".into(),
        ip: Some("192.0.2.1".into()),
        device_type: Some("yamaha".into()),
    }];
    let devices = vec!["NakaokuGW".into()];
    let tools = vec![
        "get_state".into(),
        "fetch_routing".into(),
        "self_network_ping".into(),
    ];
    let history = "直前のユーザー発話: インターネットへの応答が遅いです。\n直前の応答要約: 遅延の原因特定のため、以下の情報が必要です。\n（※対象の特定専用。観測事実の根拠には使用禁止）";

    // Step 1: only system info collected so far -> planner tries to FINISH -> must fall back to self_network_ping
    let mut task = TaskSnapshot::new("調査してください");
    let mut sys_ev = crate::Evidence::from_tool(
        r#"{"system":[{"model":"NVR510","name":"NakaokuGW","cpus":[{"interval":"5sec","usage_percent":0}]}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    sys_ev.source.request = Some(r#"{"refresh":true,"resource":"system"}"#.into());
    sys_ev.source.success = Some(true);
    task.evidence.push(sys_ev);

    let inference = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"調査してください","final_answer":"CPUは0%です"}"#.into()),
                Ok(r#"{"action_type":"FINISH","objective":"調査してください","final_answer":"CPUは0%です"}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let approval = Approval(Mutex::new(0));
    let planner = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history,
        attachments: "",
        reference_material: "",
        inference: &inference,
        worker: &inference,
        approval: &approval,
    };

    let PlanDecision::Observe { tool, args, .. } =
        crate::block_on(planner.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!(
            "expected latency investigation to require self_network_ping after system info alone"
        )
    };
    assert_eq!(tool, "self_network_ping");
    assert_eq!(args["host"], "8.8.8.8");

    // Step 2: after ping is observed, gateway interfaces have not been inspected yet -> requires get_state(interfaces)
    let mut ping_ev = crate::Evidence::from_tool(
        "PING 8.8.8.8: 4 packets transmitted, 4 packets received, 0.0% packet loss, round-trip min/avg/max = 12.1/14.2/18.5 ms",
        None,
        Some("self_network_ping".into()),
    );
    ping_ev.source.request = Some(r#"{"host":"8.8.8.8"}"#.into());
    ping_ev.source.success = Some(true);
    task.evidence.push(ping_ev);

    let inference2 = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"調査してください","final_answer":"pingは14msです"}"#.into()),
                Ok(r#"{"action_type":"FINISH","objective":"調査してください","final_answer":"pingは14msです"}"#.into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner2 = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history,
        attachments: "",
        reference_material: "",
        inference: &inference2,
        worker: &inference2,
        approval: &approval,
    };
    let PlanDecision::Observe {
        tool: gw_tool,
        target: gw_target,
        args: gw_args,
    } = crate::block_on(planner2.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected latency investigation to inspect gateway interfaces after ping")
    };
    assert_eq!(gw_tool, "get_state");
    assert_eq!(gw_target.as_deref(), Some("NakaokuGW"));
    assert_eq!(gw_args["resource"], "interfaces");

    // Step 3: once ping + gateway interfaces are observed, FINISH succeeds.
    let mut iface_ev = crate::Evidence::from_tool(
        r#"{"interfaces":[{"name":"LAN1","status":"up"},{"name":"LAN2","status":"up"}]}"#,
        Some("NakaokuGW".into()),
        Some("get_state".into()),
    );
    iface_ev.source.request =
        Some(r#"{"device":"NakaokuGW","resource":"interfaces","refresh":true}"#.into());
    iface_ev.source.success = Some(true);
    task.evidence.push(iface_ev);

    let inference3 = Model {
        replies: Mutex::new(
            vec![
                Ok(r#"{"action_type":"FINISH","objective":"調査してください","final_answer":"外部ping平均14.2ms、NakaokuGWのLAN1/LAN2はupです。"}"#.into()),
                Ok("外部ping (8.8.8.8) の平均応答時間は14.2ms（パケットロス0%）で、NakaokuGWのLAN1/LAN2はup、CPU使用率は0%でした。".into()),
            ]
            .into(),
        ),
        prompts: Mutex::new(vec![]),
    };
    let planner3 = AgentPlanner {
        inventory: &inventory,
        devices: &devices,
        tools: &tools,
        fact_cards: "",
        history,
        attachments: "",
        reference_material: "",
        inference: &inference3,
        worker: &inference3,
        approval: &approval,
    };
    let PlanDecision::Complete { brief } =
        crate::block_on(planner3.plan_with_cancellation(&task, false)).unwrap()
    else {
        panic!("expected FINISH once ping and gateway interfaces are observed")
    };
    assert!(brief.contains("14.2ms"), "{brief}");
}
