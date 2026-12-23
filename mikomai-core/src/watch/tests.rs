    use super::*;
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
            notification: NotificationPolicy::default(),
        }
    }

    #[test]
    fn rejects_config_commands_and_accepts_read_only_show() {
        assert!(is_read_only_show_command("show ip route"));
        assert!(is_read_only_show_command("show interfaces GigabitEthernet0/1"));
        assert!(is_read_only_show_command("display interface brief"));
        assert!(!is_read_only_show_command("configure terminal"));
        assert!(!is_read_only_show_command("show run; reload"));
        assert!(!is_read_only_show_command("write memory"));
        assert!(!is_read_only_show_command("erase startup-config"));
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
        assert!(TaskSchedule::Interval { every_seconds: 0 }.validate().is_err());
        assert!(TaskSchedule::Interval { every_seconds: 300 }.validate().is_ok());
        assert!(TaskSchedule::Daily { hour: 9, minute: 30 }.validate().is_ok());
        assert!(TaskSchedule::Daily { hour: 24, minute: 0 }.validate().is_err());
        assert!(TaskSchedule::Weekly { weekdays: vec![1, 5], hour: 8, minute: 0 }.validate().is_ok());
        assert!(TaskSchedule::Weekly { weekdays: vec![], hour: 8, minute: 0 }.validate().is_err());
        assert!(TaskSchedule::Weekly { weekdays: vec![7], hour: 8, minute: 0 }.validate().is_err());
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
            Some(TaskSchedule::Daily { hour: 9, minute: 30 })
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
            Some(TaskSchedule::Interval { every_seconds: 7200 })
        );
        assert_eq!(parse_schedule_strict("よくわからない頻度"), None);
        assert!(resolve_schedule_with_nev("よくわからない頻度", None).is_err());

        struct MockNev {
            label: &'static str,
            confidence: f32,
            json: &'static str,
        }
        impl DecisionPort for MockNev {
            fn score_choice(&self, _: &ChoiceQuestion, _: f32) -> Result<ChoiceDecision, String> {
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
            ) -> Result<String, String> {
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
            TaskSchedule::Daily { hour: 7, minute: 45 }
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
