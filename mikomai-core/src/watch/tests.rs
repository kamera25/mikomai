use super::*;
use crate::error::CoreResult;
use crate::nev::{ChoiceQuestion, DecisionPort};
use chrono::Utc;

fn sample_ir() -> ExecutionIr {
    ExecutionIr {
        version: 1,
        schedule: TaskSchedule::Interval { every_seconds: 60 },
        steps: vec![TaskStep {
            id: "s1".into(),
            tool: TaskTool::NetworkShow,
            device: Some("router-a".into()),
            command: Some("show interfaces".into()),
            resource: None,
            interface: None,
            host: None,
            destination: None,
            scope: None,
            count: None,
            size: None,
            df: None,
            port: None,
            params: None,
        }],
        success_rules: vec![SuccessRule::Contains {
            step_id: Some("s1".into()),
            pattern: "up".into(),
            case_sensitive: false,
        }],
        semantic_criterion: None,
        extractors: Vec::new(),
        answer_template: None,
        notification: NotificationPolicy::default(),
    }
}

#[test]
fn rejects_config_commands_and_accepts_read_only_show() {
    assert!(is_read_only_show_command("show ip route"));
    assert!(is_read_only_show_command(
        "show interfaces GigabitEthernet0/1"
    ));
    assert!(is_read_only_show_command("display interface brief"));
    assert!(!is_read_only_show_command("configure terminal"));
    assert!(!is_read_only_show_command("show run; reload"));
    assert!(!is_read_only_show_command("write memory"));
    assert!(!is_read_only_show_command("erase startup-config"));
    assert!(!is_read_only_show_command(
        "show mac\u{1b}[8D\u{1b}[0Jshow macro address-table"
    ));
}

#[test]
fn validates_ir_and_evaluates_deterministic_rules() {
    let ir = sample_ir();
    assert!(ir.validate().is_ok());

    let ok_step = StepRunRecord {
        step_id: "s1".into(),
        tool: TaskTool::NetworkShow,
        target: "router-a".into(),
        command: "show interfaces".into(),
        output: "Gi0/1 is UP".into(),
        error: None,
        duration_ms: 120,
    };
    assert!(matches!(
        evaluate_deterministic(&ir, std::slice::from_ref(&ok_step)),
        DeterministicEvaluation::Decided {
            outcome: RunOutcome::Succeeded,
            condition_matched: true,
            ..
        }
    ));

    let mut fail_step = ok_step;
    fail_step.output = "Gi0/1 is administratively down".into();
    assert!(matches!(
        evaluate_deterministic(&ir, &[fail_step]),
        DeterministicEvaluation::Decided {
            outcome: RunOutcome::Failed,
            ..
        }
    ));
}

#[test]
fn numeric_rule_falls_back_to_nev_when_unparseable() {
    let mut ir = sample_ir();
    ir.steps[0].tool = TaskTool::GetState;
    ir.steps[0].command = None;
    ir.steps[0].resource = Some("cpu".into());
    ir.success_rules = vec![SuccessRule::NumericCompare {
        step_id: "s1".into(),
        field: "usage".into(),
        operator: ComparisonOperator::Lt,
        right: 80.0,
    }];
    let bad = StepRunRecord {
        step_id: "s1".into(),
        tool: TaskTool::GetState,
        target: "router-a".into(),
        command: "get_state (cpu)".into(),
        output: "CPU load normal".into(),
        error: None,
        duration_ms: 50,
    };
    assert!(matches!(
        evaluate_deterministic(&ir, &[bad]),
        DeterministicEvaluation::NeedsNev { .. }
    ));
}

#[test]
fn validates_schedule_variants() {
    assert!(TaskSchedule::Interval { every_seconds: 0 }
        .validate()
        .is_err());
    assert!(TaskSchedule::Interval { every_seconds: 300 }
        .validate()
        .is_ok());
    assert!(TaskSchedule::Daily {
        hour: 9,
        minute: 30
    }
    .validate()
    .is_ok());
    assert!(TaskSchedule::Daily {
        hour: 24,
        minute: 0
    }
    .validate()
    .is_err());
    assert!(TaskSchedule::Weekly {
        weekdays: vec![1, 5],
        hour: 8,
        minute: 0
    }
    .validate()
    .is_ok());
    assert!(TaskSchedule::Weekly {
        weekdays: vec![],
        hour: 8,
        minute: 0
    }
    .validate()
    .is_err());
    assert!(TaskSchedule::Weekly {
        weekdays: vec![7],
        hour: 8,
        minute: 0
    }
    .validate()
    .is_err());
    assert!(TaskSchedule::Once { run_at: Utc::now() }.validate().is_ok());
}

#[test]
fn parses_strict_schedules_and_falls_back_to_nev() {
    use crate::nev::ChoiceDecision;
    assert_eq!(
        parse_schedule_strict("５分ごと"),
        Some(TaskSchedule::Interval { every_seconds: 300 })
    );
    assert_eq!(
        parse_schedule_strict("毎10分"),
        Some(TaskSchedule::Interval { every_seconds: 600 })
    );
    assert_eq!(
        parse_schedule_strict("毎日 9時30分"),
        Some(TaskSchedule::Daily {
            hour: 9,
            minute: 30
        })
    );
    assert_eq!(
        parse_schedule_strict("毎週月・水 08:15"),
        Some(TaskSchedule::Weekly {
            weekdays: vec![1, 3],
            hour: 8,
            minute: 15,
        })
    );
    assert_eq!(
        parse_schedule_strict("every 2h"),
        Some(TaskSchedule::Interval {
            every_seconds: 7200
        })
    );
    assert_eq!(parse_schedule_strict("よくわからない頻度"), None);
    assert!(resolve_schedule_with_nev("よくわからない頻度", None).is_err());

    struct MockNev {
        label: &'static str,
        confidence: f32,
        json: &'static str,
    }
    impl DecisionPort for MockNev {
        fn score_choice(&self, _: &ChoiceQuestion, _: f32) -> CoreResult<ChoiceDecision> {
            Ok(ChoiceDecision {
                task: "task_schedule.kind".into(),
                selected_key: "A".into(),
                selected_label: self.label.into(),
                confidence: self.confidence,
                scores: vec![],
                backend: "mock".into(),
                elapsed_ms: 1,
            })
        }
        fn extract_structured(
            &self,
            _: &str,
            _: &str,
            _: &str,
            _: &serde_json::Value,
        ) -> CoreResult<String> {
            Ok(self.json.into())
        }
    }

    let ok = MockNev {
        label: "daily",
        confidence: 0.91,
        json: r#"{"hour":7,"minute":45}"#,
    };
    assert_eq!(
        resolve_schedule_with_nev("朝いちで", Some(&ok)).unwrap(),
        TaskSchedule::Daily {
            hour: 7,
            minute: 45
        }
    );
    let low = MockNev {
        label: "interval",
        confidence: 0.40,
        json: r#"{"every_seconds":300}"#,
    };
    assert!(resolve_schedule_with_nev("適当に", Some(&low)).is_err());
}

#[test]
fn builds_extended_task_steps_from_recorded_calls() {
    let tcp = TaskStep::from_recorded_call(
        "s1",
        "self_network_test_net_connection",
        Some("localhost"),
        Some(&serde_json::json!({"host":"router-a","port":"ssh"})),
    )
    .unwrap();
    assert_eq!(tcp.tool, TaskTool::SelfNetworkTestConnection);
    assert_eq!(tcp.host.as_deref(), Some("router-a"));
    assert_eq!(tcp.port, Some(22));

    let qs = TaskStep::from_recorded_call(
        "s2",
        "query_state",
        Some("router-a"),
        Some(&serde_json::json!({"resource":"arp","snapshot_id":"snap-1","limit":10})),
    )
    .unwrap();
    assert_eq!(qs.tool, TaskTool::QueryState);
    assert_eq!(qs.device.as_deref(), Some("router-a"));
    assert_eq!(qs.resource.as_deref(), Some("arp"));

    let ndp = TaskStep::from_recorded_call(
        "s3",
        "get_state",
        Some("localhost"),
        Some(&serde_json::json!({"resource":"ndp"})),
    )
    .unwrap();
    assert_eq!(ndp.tool, TaskTool::SelfNetworkNdp);

    let iface = TaskStep::from_recorded_call(
        "s4",
        "get_state",
        Some("router-a"),
        Some(&serde_json::json!({"resource":"interfaces","interface":"LAN1"})),
    )
    .unwrap();
    assert_eq!(iface.interface.as_deref(), Some("LAN1"));

    let ping = TaskStep::from_recorded_call(
        "s5",
        "self_network_ping",
        Some("localhost"),
        Some(&serde_json::json!({"host":"1.1.1.1","count":4,"dont_fragment":true})),
    )
    .unwrap();
    assert_eq!(ping.df, Some(true));
}

#[test]
fn parse_ir_extracts_mac_address_with_grep_and_whitespace_field() {
    let mut ir = sample_ir();
    ir.steps[0].tool = TaskTool::GetState;
    ir.steps[0].command = None;
    ir.steps[0].resource = Some("arp".into());
    ir.extractors = vec![OutputExtractor {
        name: "mac".into(),
        step_id: "s1".into(),
        label: Some("MACアドレス".into()),
        ops: vec![
            ParseOp::Grep {
                pattern: "192.168.10.1".into(),
                case_sensitive: false,
                regex: false,
                invert: false,
            },
            ParseOp::Field {
                delimiter: None,
                index: 3,
            },
        ],
        default_value: Some("見つかりませんでした".into()),
        join_all: false,
    }];
    ir.answer_template = Some("192.168.10.1 の MAC アドレス: {{mac}}".into());
    ir.validate().unwrap();

    let arp_table = "\
Protocol  Address          Age (min)  Hardware Addr      Type   Interface
Internet  192.168.10.1            12  1c:7c:98:eb:49:f0  ARPA   GigabitEthernet0/1
Internet  192.168.10.2             5  aa:bb:cc:dd:ee:ff  ARPA   GigabitEthernet0/1";
    let step = StepRunRecord {
        step_id: "s1".into(),
        tool: TaskTool::GetState,
        target: "NakaokuGW".into(),
        command: "get_state (arp)".into(),
        output: arp_table.into(),
        error: None,
        duration_ms: 80,
    };
    let (values, answer) = evaluate_extractors(&ir, &[step]);
    assert_eq!(values.len(), 1);
    assert_eq!(values[0].value, "1c:7c:98:eb:49:f0");
    assert!(values[0].matched);
    assert_eq!(
        answer.as_deref(),
        Some("192.168.10.1 の MAC アドレス: 1c:7c:98:eb:49:f0")
    );
}

#[test]
fn parse_ir_answers_existence_check_for_present_and_absent_mac() {
    let mut ir = sample_ir();
    ir.steps[0].tool = TaskTool::GetState;
    ir.steps[0].command = None;
    ir.steps[0].resource = Some("arp".into());
    ir.extractors = vec![
        OutputExtractor {
            name: "found".into(),
            step_id: "s1".into(),
            label: Some("有無".into()),
            ops: vec![
                ParseOp::Grep {
                    pattern: "1c:7c:98:eb:49:f0".into(),
                    case_sensitive: false,
                    regex: false,
                    invert: false,
                },
                ParseOp::Exists {
                    true_value: Some("あります".into()),
                    false_value: Some("ありません".into()),
                },
            ],
            default_value: None,
            join_all: false,
        },
        OutputExtractor {
            name: "entry".into(),
            step_id: "s1".into(),
            label: Some("該当行".into()),
            ops: vec![
                ParseOp::Grep {
                    pattern: "1c:7c:98:eb:49:f0".into(),
                    case_sensitive: false,
                    regex: false,
                    invert: false,
                },
                ParseOp::Line { index: 0 },
            ],
            default_value: Some("該当なし".into()),
            join_all: false,
        },
    ];
    ir.answer_template = Some("1c:7c:98:eb:49:f0 は{{found}}（{{entry}}）".into());
    ir.validate().unwrap();

    let present_step = StepRunRecord {
        step_id: "s1".into(),
        tool: TaskTool::GetState,
        target: "NakaokuGW".into(),
        command: "get_state (arp)".into(),
        output: "192.168.10.1 1C:7C:98:EB:49:F0 LAN1 dynamic 12".into(),
        error: None,
        duration_ms: 40,
    };
    let (vals, ans) = evaluate_extractors(&ir, &[present_step]);
    assert_eq!(vals[0].value, "あります");
    assert!(vals[0].matched);
    assert_eq!(
        ans.as_deref(),
        Some("1c:7c:98:eb:49:f0 はあります（192.168.10.1 1C:7C:98:EB:49:F0 LAN1 dynamic 12）")
    );

    let absent_step = StepRunRecord {
        step_id: "s1".into(),
        tool: TaskTool::GetState,
        target: "NakaokuGW".into(),
        command: "get_state (arp)".into(),
        output: "192.168.10.2 aa:bb:cc:dd:ee:ff LAN1 dynamic 5".into(),
        error: None,
        duration_ms: 40,
    };
    let (vals2, ans2) = evaluate_extractors(&ir, &[absent_step]);
    assert_eq!(vals2[0].value, "ありません");
    assert!(vals2[0].matched);
    assert!(!vals2[1].matched);
    assert_eq!(
        ans2.as_deref(),
        Some("1c:7c:98:eb:49:f0 はありません（該当なし）")
    );
}

#[test]
fn parse_ir_supports_json_field_regex_capture_count_and_template_safety() {
    let mut ir = sample_ir();
    ir.extractors = vec![
        OutputExtractor {
            name: "cpu".into(),
            step_id: "s1".into(),
            label: Some("CPU".into()),
            ops: vec![ParseOp::JsonField {
                path: "usage".into(),
            }],
            default_value: None,
            join_all: false,
        },
        OutputExtractor {
            name: "literal".into(),
            step_id: "s1".into(),
            label: None,
            ops: vec![ParseOp::RegexCapture {
                pattern: r"msg=(\{\{cpu\}\})".into(),
                group: 1,
                case_sensitive: false,
            }],
            default_value: Some("none".into()),
            join_all: false,
        },
    ];
    ir.answer_template = Some("cpu={{cpu}} raw={{literal}} unknown={{x}}".into());
    ir.validate().unwrap();

    let json_step = StepRunRecord {
        step_id: "s1".into(),
        tool: TaskTool::GetState,
        target: "r1".into(),
        command: "get_state (cpu)".into(),
        output: r#"{"usage":42.5}"#.into(),
        error: None,
        duration_ms: 10,
    };
    let (_, ans) = evaluate_extractors(&ir, &[json_step]);
    assert_eq!(ans.as_deref(), Some("cpu=42.5 raw=none unknown={{x}}"));

    // Invalid regex group and unknown step_id must be rejected.
    let mut bad = ir.clone();
    bad.extractors[0].step_id = "missing".into();
    assert!(bad.validate().is_err());

    let mut bad_re = ir.clone();
    bad_re.extractors[0].ops = vec![ParseOp::RegexCapture {
        pattern: "abc".into(),
        group: 1,
        case_sensitive: false,
    }];
    assert!(bad_re.validate().is_err());

    // Single-pass substitution must not expand {{cpu}} from extracted text.
    let mut raw_step_ir = sample_ir();
    raw_step_ir.extractors = vec![
        OutputExtractor {
            name: "a".into(),
            step_id: "s1".into(),
            label: None,
            ops: vec![ParseOp::Line { index: 0 }],
            default_value: None,
            join_all: false,
        },
        OutputExtractor {
            name: "b".into(),
            step_id: "s1".into(),
            label: None,
            ops: vec![ParseOp::Line { index: 1 }],
            default_value: None,
            join_all: false,
        },
    ];
    raw_step_ir.answer_template = Some("{{a}} / {{b}}".into());
    let step = StepRunRecord {
        step_id: "s1".into(),
        tool: TaskTool::NetworkShow,
        target: "r1".into(),
        command: "show x".into(),
        output: "{{b}}\nSECOND".into(),
        error: None,
        duration_ms: 5,
    };
    let (_, rendered) = evaluate_extractors(&raw_step_ir, &[step]);
    assert_eq!(rendered.as_deref(), Some("{{b}} / SECOND"));
}

#[test]
fn parse_ir_annotates_columns_and_parses_llm_json_with_fences() {
    let sample = "Protocol Address Age Hardware\nInternet 192.168.1.5 10 1c:7c:98:eb:49:f0 ARPA";
    let annotated = annotate_sample_output(sample, "192.168.1.5 の MAC アドレス");
    assert!(annotated.contains("[1]=\"192.168.1.5\""));
    assert!(annotated.contains("[3]=\"1c:7c:98:eb:49:f0\""));

    let valid_ids: std::collections::HashSet<String> = ["step-1".to_owned()].into_iter().collect();
    let fenced = "```json\n{\"extractors\":[{\"name\":\"mac\",\"stepId\":\"step-1\",\"label\":\"MAC\",\"ops\":[{\"op\":\"grep\",\"pattern\":\"192.168.1.5\"},{\"op\":\"field\",\"index\":3}]}],\"answerTemplate\":\"MAC: {{mac}}\"}\n```";
    let parsed = parse_generated_parse_ir(fenced, &valid_ids).unwrap();
    assert_eq!(parsed.extractors.len(), 1);
    assert_eq!(parsed.answer_template.as_deref(), Some("MAC: {{mac}}"));
}

#[test]
fn parse_ir_resolves_bracket_array_json_paths() {
    let output =
        r#"{"system":[{"name":"edge-gw","uptime":"603日 08:58:54"}],"matrix":[[1,2],[3,4]]}"#;
    let make_extractor = |path: &str| OutputExtractor {
        name: "val".into(),
        step_id: "step-1".into(),
        label: None,
        ops: vec![ParseOp::JsonField { path: path.into() }],
        default_value: Some("取得できませんでした".into()),
        join_all: false,
    };

    assert_eq!(
        run_extractor(&make_extractor("system[0].uptime"), output).value,
        "603日 08:58:54"
    );
    assert_eq!(
        run_extractor(&make_extractor("system.0.uptime"), output).value,
        "603日 08:58:54"
    );
    assert_eq!(
        run_extractor(&make_extractor("/system/0/uptime"), output).value,
        "603日 08:58:54"
    );
    assert_eq!(
        run_extractor(&make_extractor("matrix[1][0]"), output).value,
        "3"
    );
    assert_eq!(
        run_extractor(&make_extractor("system[9].uptime"), output).value,
        "取得できませんでした"
    );
    assert_eq!(
        run_extractor(&make_extractor("system[0"), output).value,
        "取得できませんでした"
    );
    assert_eq!(
        run_extractor(&make_extractor("[0].name"), r#"[{"name":"ok"}]"#).value,
        "ok"
    );
}

#[test]
fn parse_ir_rewrites_request_echo_answer_template() {
    let valid_ids: std::collections::HashSet<String> = ["step-1".to_owned()].into_iter().collect();
    let raw = r#"{"extractors":[{"name":"uptime","stepId":"step-1","label":"Uptime","ops":[{"op":"json_field","path":"system[0].uptime"}],"defaultValue":"取得できませんでした","joinAll":false}],"answerTemplate":"{{uptime}} を教えて"}"#;
    let parsed = parse_generated_parse_ir(raw, &valid_ids).unwrap();
    assert_eq!(
        parsed.answer_template.as_deref(),
        Some("Uptime: {{uptime}}")
    );

    // Existing saved IR with echoed request phrasing is also normalized during evaluation.
    let mut ir = sample_ir();
    ir.extractors = parsed.extractors;
    ir.answer_template = Some("{{uptime}} を教えて".into());
    let step = StepRunRecord {
        step_id: "step-1".into(),
        tool: TaskTool::GetState,
        target: "edge-gw".into(),
        command: "get_state (system)".into(),
        output: r#"{"system":[{"uptime":"603日 09:13:57"}]}"#.into(),
        error: None,
        duration_ms: 10,
    };
    let (_, rendered) = evaluate_extractors(&ir, &[step]);
    assert_eq!(rendered.as_deref(), Some("Uptime: 603日 09:13:57"));

    // Natural templates are untouched.
    let natural = r#"{"extractors":[{"name":"uptime","stepId":"step-1","label":"Uptime","ops":[{"op":"json_field","path":"system.0.uptime"}]}],"answerTemplate":"稼働時間: {{uptime}}"}"#;
    assert_eq!(
        parse_generated_parse_ir(natural, &valid_ids)
            .unwrap()
            .answer_template
            .as_deref(),
        Some("稼働時間: {{uptime}}")
    );
}

#[test]
fn parse_ir_rewrites_duplicate_placeholder_answer_template() {
    let valid_ids: std::collections::HashSet<String> = ["step-1".to_owned()].into_iter().collect();
    let raw = r#"{"extractors":[{"name":"uptime","stepId":"step-1","label":"Uptime","ops":[{"op":"json_field","path":"system.0.uptime"}],"defaultValue":"取得できませんでした","joinAll":false}],"answerTemplate":"{{uptime}} は {{uptime}} です。"}"#;
    let parsed = parse_generated_parse_ir(raw, &valid_ids).unwrap();
    assert_eq!(
        parsed.answer_template.as_deref(),
        Some("Uptime: {{uptime}}")
    );

    let mut ir = sample_ir();
    ir.extractors = parsed.extractors;
    ir.answer_template = Some("{{uptime}} は {{uptime}} です。".into());
    let step = StepRunRecord {
        step_id: "step-1".into(),
        tool: TaskTool::GetState,
        target: "edge-gw".into(),
        command: "get_state (system)".into(),
        output: r#"{"system":[{"uptime":"603日 09:23:50"}]}"#.into(),
        error: None,
        duration_ms: 10,
    };
    let (_, rendered) = evaluate_extractors(&ir, &[step]);
    assert_eq!(rendered.as_deref(), Some("Uptime: 603日 09:23:50"));
}
