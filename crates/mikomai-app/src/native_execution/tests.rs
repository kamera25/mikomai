use super::approved::claim_operation;
use super::commands::{
    extract_config_interface_sections, resource_command, validate_show_for_device,
};
use super::*;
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
            "show running-config | section interface",
            "show system processes extensive | match CPU",
            "show version;reload",
            "show version\nconfigure terminal",
            "show version > bad",
            "configure terminal",
        ] {
            assert!(
                validate_show_for_device(&json!([command]), "").is_err(),
                "{command}"
            );
        }
        assert!(validate_show_for_device(
            &json!(["show system processes extensive | no-more"]),
            "juniper_junos"
        )
        .is_ok());
        assert!(validate_show_for_device(
            &json!(["show system processes extensive | match CPU"]),
            "juniper_junos"
        )
        .is_err());
        assert!(validate_show_for_device(
            &json!(["show system processes extensive | no-more | match CPU"]),
            "juniper_junos"
        )
        .is_err());
        assert!(validate_show_for_device(&json!(["show version | no-more"]), "cisco_ios").is_err());
        assert_eq!(
            resource_command(
                "dhcp_relay",
                &json!({"deviceType": "cisco_ios"}),
                &json!({})
            )
            .unwrap(),
            "show running-config"
        );
        let cfg = "\
hostname r1
!
interface GigabitEthernet0/1
 ip address 192.0.2.1 255.255.255.0
 ip helper-address 198.51.100.10
!
line vty 0 4
 login local
!
";
        let extracted = extract_config_interface_sections(cfg);
        assert!(extracted.contains("interface GigabitEthernet0/1"));
        assert!(extracted.contains("ip helper-address 198.51.100.10"));
        assert!(!extracted.contains("hostname r1"));
        assert!(!extracted.contains("line vty 0 4"));
    })
}
#[test]
fn validate_cisco_config_runs_natively_without_device_worker() {
    let dir = std::env::temp_dir().join(format!("mikomai-cisco-validate-{}", uuid::Uuid::new_v4()));
    let service = crate::service::MikomaiService::at(&dir);
    let output = execute_tool_for(
        &service,
        "validate_cisco_config",
        &json!({}),
        &json!({
            "config": "hostname r1\ninterface GigabitEthernet0/1\n ip address 192.0.2.10 255.255.255.0\n"
        }),
    )
    .unwrap();
    let parsed: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(parsed["success"], true);
    assert_eq!(parsed["errors"], json!([]));
    let warnings = parsed["warnings"].as_array().unwrap();
    assert!(warnings.iter().any(|w| w
        .as_str()
        .is_some_and(|s| s.contains("service password-encryption"))));
    assert!(warnings
        .iter()
        .any(|w| w.as_str().is_some_and(|s| s.contains("GigabitEthernet0/1"))));
    let _ = std::fs::remove_dir_all(dir);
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
        snmp: None,
        snmp_prompted: false,
        last_connected_at: None,
    };
    let raw_error = WorkerResult {
        status: "failed".into(),
        payload: json!({
            "success": false,
            "stage": "connect",
            "error_code": "NetmikoAuthenticationException",
            "is_os_error": false,
            "transport": "ssh",
        }),
    };
    let (ok_auth, msg_auth) = format_connection_test_result(&ssh, &raw_error);
    assert!(!ok_auth && msg_auth.contains("認証に失敗"));
    assert_eq!(
        extract_worker_output(&json!({"outputs": ["line1", "line2"]})),
        "line1\nline2"
    );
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
        (
            json!({"success": false, "stage": "enable", "reason": "enable_failed"}),
            "Enable",
        ),
        (
            json!({"success": false, "stage": "connect", "reason": "auth_failed"}),
            "認証",
        ),
        (
            json!({"success": false, "stage": "connect", "reason": "timeout"}),
            "タイムアウト",
        ),
        (
            json!({"success": false, "stage": "connect", "reason": "connection_refused"}),
            "拒否",
        ),
        (
            json!({"success": false, "stage": "connect", "reason": "dns_failed"}),
            "解決",
        ),
        (
            json!({"success": false, "stage": "connect", "reason": "ssh_error"}),
            "SSH",
        ),
        (
            json!({"success": false, "stage": "connect", "reason": "unsupported_device_type"}),
            "機器タイプ",
        ),
        (
            json!({"success": false, "stage": "connect", "reason": "serial_error"}),
            "シリアル",
        ),
        (
            json!({"success": false, "stage": "login", "reason": "connect_failed"}),
            "プロンプト",
        ),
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

#[test]
fn line_diff_preserves_duplicates_and_order() {
    let before = "interface Gi0/1\n no shutdown\n exit\ninterface Gi0/2\n no shutdown\n exit\n";
    let after = "interface Gi0/1\n no shutdown\n exit\ninterface Gi0/2\n shutdown\n exit\ninterface Gi0/3\n no shutdown\n exit\n";
    let diff = super::approved::line_diff(before, after);
    // LCS matches the trailing `no shutdown` / `exit` block cleanly while preserving duplicates.
    assert_eq!(
        diff,
        vec![
            "+  shutdown".to_string(),
            "+  exit".to_string(),
            "+ interface Gi0/3".to_string(),
        ]
    );
    // Removing one duplicate occurrence must report exactly one deletion.
    let dup_before = "vlan 10\n exit\nvlan 20\n exit\n";
    let dup_after = "vlan 10\n exit\nvlan 20\n";
    assert_eq!(
        super::approved::line_diff(dup_before, dup_after),
        vec!["-  exit".to_string()]
    );
}

#[test]
fn config_rejection_regex_catches_vendor_errors() {
    for text in [
        "% Invalid input detected at '^' marker.",
        "% Unknown command",
        "% Bad IP address",
        "% Unrecognized command",
        "% Command rejected",
        "% Authorization failed",
        "Error: invalid parameter",
        "エラー: 構文エラーです",
        "syntax error, expecting <command>",
    ] {
        assert!(
            super::approved::is_config_output_rejected(text),
            "expected rejection match for: {text}"
        );
    }
    assert!(!super::approved::is_config_output_rejected(
        "Building configuration...\n[OK]\nhostname edge-01\n"
    ));
}

#[test]
fn show_config_uses_canonical_device_id() {
    assert_eq!(show_config(&json!({"deviceType": "yamaha"})), "show config");
    assert_eq!(
        show_config(&json!({"deviceType": "Yamaha RT"})),
        "show config"
    );
    assert_eq!(
        show_config(&json!({"deviceType": "juniper_junos"})),
        "show configuration"
    );
    assert_eq!(
        show_config(&json!({"deviceType": "cisco_ios"})),
        "show running-config"
    );
}

#[test]
fn classify_chat_response_state_distinguishes_prose_choice_and_approval() {
    use crate::event_kind::TaskEventKind;
    assert_eq!(
        crate::api::run::classify_chat_response_state("変更は承認後に実行してください。"),
        TaskEventKind::Completed
    );
    assert_eq!(
        crate::api::run::classify_chat_response_state("__ASK_HUMAN__{\"question\":\"確認\"}"),
        TaskEventKind::AwaitingUser
    );
    assert_eq!(
        crate::api::run::classify_chat_response_state("### ❓ 確認要求\n選択してください"),
        TaskEventKind::AwaitingUser
    );
    assert_eq!(
        crate::api::run::classify_chat_response_state("### ✅ 承認待ち\n計画を確認してください"),
        TaskEventKind::AwaitingApproval
    );
    assert_eq!(
        crate::api::run::classify_chat_response_state("__MIKOMAI_APPROVAL_PLAN__{}\n承認"),
        TaskEventKind::AwaitingApproval
    );
}
#[test]
fn mac_table_command_is_selected_per_vendor() {
    let yamaha = json!({"deviceType":"yamaha"});
    assert_eq!(
        super::commands::resource_command("mac_table", &yamaha, &json!({})).unwrap(),
        "show status switching-hub macaddress"
    );
    assert_eq!(
        super::commands::resource_command("ndp", &yamaha, &json!({})).unwrap(),
        "show ipv6 neighbor cache"
    );
    let cisco = json!({"deviceType":"cisco_ios"});
    assert_eq!(
        super::commands::resource_command("mac_table", &cisco, &json!({})).unwrap(),
        "show mac address-table"
    );
    assert_eq!(
        super::commands::resource_command("ndp", &cisco, &json!({})).unwrap(),
        "show ipv6 neighbors"
    );
    assert_eq!(
        super::commands::routing_commands(&yamaha, &json!({})),
        vec!["show ip route", "show ipv6 route"]
    );
    assert_eq!(
        super::commands::routing_commands(&yamaha, &json!({"family": "ipv4"})),
        vec!["show ip route"]
    );
    assert_eq!(
        super::commands::routing_commands(&yamaha, &json!({"family": "ipv6"})),
        vec!["show ipv6 route"]
    );
    let junos = json!({"deviceType":"juniper_junos"});
    assert_eq!(
        super::commands::resource_commands("routes", &junos, &json!({})).unwrap(),
        vec!["show route table inet.0", "show route table inet6.0"]
    );
    assert_eq!(
        super::commands::resource_commands("tunnel", &yamaha, &json!({})).unwrap(),
        vec!["show status ipip"]
    );
    assert_eq!(
        super::commands::resource_commands("tunnel", &cisco, &json!({})).unwrap(),
        vec!["show interfaces tunnel"]
    );
}
#[test]
fn terminal_escape_sequences_are_stripped_from_output() {
    let cleaned = super::commands::sanitize_terminal_output(
        "show mac\u{1b}[8D\u{1b}[0Jshow macro address-table\nok\tvalue\r\n",
    );
    assert_eq!(cleaned, "show macshow macro address-table\nok\tvalue\n");
}

#[test]
fn keyring_disabled_guard_rejects_stored_credential_dependencies() {
    assert!(keyring_disabled_credential_error(false, true, true).is_none());
    assert!(keyring_disabled_credential_error(true, false, false).is_none());
    let pw_err = keyring_disabled_credential_error(true, true, false).unwrap();
    assert!(pw_err.contains("disableKeyring"));
    assert!(pw_err.contains("MIKOMAI_DISABLE_KEYRING"));
    let enable_err = keyring_disabled_credential_error(true, false, true).unwrap();
    assert!(enable_err.contains("キーリング"));
}
