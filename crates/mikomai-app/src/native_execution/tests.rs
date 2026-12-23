use super::*;
use super::approved::claim_operation;
use super::commands::validate_show;
use mikomai_core::{domain::OperationGate, OperationStatus};
    #[test]
    fn canonical_save_failure_does_not_publish_claim_or_send() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            let path =
                std::env::temp_dir().join(format!("mikomai-gate-failed-{}", uuid::Uuid::new_v4()));
            std::fs::write(&path, "not a database directory").unwrap();
            let service = crate::service::MikomaiService::at(&path);
            let mut plan = mikomai_core::OperationPlan::new(
                "network_config",
                Some("fixture".into()),
                json!({"commands":["hostname fixture"]}),
                "test",
            )
            .unwrap();
            let hash = plan.plan_hash.clone();
            OperationGate::approve(&mut plan, &hash).unwrap();
            let id = plan.id.to_string();
            let mut plans = std::collections::HashMap::from([(id.clone(), plan)]);
            let mut sends = 0;
            if claim_operation(&mut plans, &id, &hash, |candidate| {
                service.save_internal("operations", &serde_json::to_value(candidate).unwrap())
            })
            .is_ok()
            {
                sends += 1;
            }
            assert_eq!(sends, 0);
            assert_eq!(plans[&id].status, OperationStatus::Approved);
            assert!(claim_operation(&mut plans, &id, "wrong", |_| Ok(())).is_err());
            std::fs::remove_file(path).unwrap();
        })
    }
    #[test]
    fn read_only_commands_reject_redirection_controls_and_writes() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            for command in [
                "show running-config | redirect flash:bad",
                "show version;reload",
                "show version\nconfigure terminal",
                "show version > bad",
                "configure terminal",
            ] {
                assert!(validate_show(&json!([command])).is_err(), "{command}");
            }
            assert!(validate_show(&json!(["show running-config | section interface"])).is_ok());
        })
    }
    #[test]
    fn connection_test_result_formats_success_and_error_reasons_clearly() {
        let ssh = crate::connections::ConnectionRecord {
            id: uuid::Uuid::new_v4().to_string(),
            source_id: None,
            name: "r1".into(),
            host: "192.0.2.1".into(),
            port: "".into(),
            connection_type: Some("SSH".into()),
            username: "admin".into(),
            device_type: "cisco_ios".into(),
            has_password: true,
            has_enable_password: false,
        };
        let ok = WorkerResult {
            status: "completed".into(),
            payload: json!({"success": true, "transport": "ssh", "enable_checked": false}),
        };
        let (succeeded, msg) = format_connection_test_result(&ssh, &ok);
        assert!(succeeded && msg.contains("SSH・192.0.2.1:22") && !msg.contains("Enable"));

        let ok_enable = WorkerResult {
            status: "completed".into(),
            payload: json!({"success": true, "transport": "ssh", "enable_checked": true}),
        };
        let (succeeded, msg) = format_connection_test_result(&ssh, &ok_enable);
        assert!(succeeded && msg.contains("Enable確認済み"));

        let cases = [
            (json!({"success": false, "stage": "enable", "reason": "enable_failed"}), "Enable"),
            (json!({"success": false, "stage": "connect", "reason": "auth_failed"}), "認証"),
            (json!({"success": false, "stage": "connect", "reason": "timeout"}), "タイムアウト"),
            (json!({"success": false, "stage": "connect", "reason": "connection_refused"}), "拒否"),
            (json!({"success": false, "stage": "connect", "reason": "dns_failed"}), "解決"),
            (json!({"success": false, "stage": "connect", "reason": "ssh_error"}), "SSH"),
            (json!({"success": false, "stage": "connect", "reason": "unsupported_device_type"}), "機器タイプ"),
            (json!({"success": false, "stage": "connect", "reason": "serial_error"}), "シリアル"),
            (json!({"success": false, "stage": "login", "reason": "connect_failed"}), "プロンプト"),
            (json!({"error": "worker deadline exceeded"}), "タイムアウト"),
        ];
        for (payload, expected) in cases {
            let (succeeded, msg) = format_connection_test_result(
                &ssh,
                &WorkerResult {
                    status: "failed".into(),
                    payload,
                },
            );
            assert!(!succeeded, "expected failure for {expected}");
            assert!(msg.contains(expected), "expected '{expected}' in '{msg}'");
        }

        let console = crate::connections::ConnectionRecord {
            connection_type: Some("Console".into()),
            host: "/dev/tty.usbserial-0001".into(),
            port: "22".into(),
            ..ssh
        };
        let (succeeded, msg) = format_connection_test_result(&console, &ok);
        assert!(succeeded && msg.contains("Console・/dev/tty.usbserial-0001") && !msg.contains(":22"));
    }
