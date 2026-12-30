//! Portable read-only device execution boundary re-exported from `mikomai-core`.
pub use crate::error::{AdapterError, AdapterResult};
pub use mikomai_core::device::*;

#[cfg(test)]
mod tests {
    use mikomai_core::error::CoreResult;
    use serde_json::Value;

    #[test]
    fn ndp_accepts_localhost_and_registered_remote_targets_with_matching_scope() {
        struct Capture(std::sync::Mutex<Vec<String>>);
        impl CredentialedReadOnlyTransport for Capture {
            fn execute_read_only(
                &self,
                target: &RegisteredDevice,
                _: &DeviceCredentials,
                _: ReadOnlyDeviceTool,
                _: &Value,
            ) -> CoreResult<String> {
                self.0.lock().unwrap().push(target.hostname.clone());
                Ok("observed".into())
            }
        }
        let registry = ReadOnlyToolRegistry::from_json(r#"[{"hostname":"router"}]"#).unwrap();
        let transport = Capture(std::sync::Mutex::new(vec![]));
        let args = serde_json::json!({"resource":"ndp","device":"localhost"});
        registry
            .execute(&transport, "get_state", "localhost", &args, &creds())
            .unwrap();
        assert!(registry
            .execute(&transport, "get_state", "router", &args, &creds())
            .is_err());
        assert!(registry
            .execute(
                &transport,
                "get_state",
                "localhost",
                &serde_json::json!({"resource":"ndp","device":"router"}),
                &creds()
            )
            .is_err());
        registry
            .execute(
                &transport,
                "get_state",
                "router",
                &serde_json::json!({"resource":"ndp","device":"router"}),
                &creds(),
            )
            .unwrap();
        assert!(registry
            .execute(
                &transport,
                "get_state",
                "unregistered",
                &serde_json::json!({"resource":"ndp"}),
                &creds()
            )
            .is_err());
        assert_eq!(*transport.0.lock().unwrap(), vec!["localhost", "router"]);
    }

    #[test]
    fn registered_hosts_take_priority_for_all_local_network_probes() {
        struct Capture(std::sync::Mutex<Vec<Value>>);
        impl CredentialedReadOnlyTransport for Capture {
            fn execute_read_only(
                &self,
                _: &RegisteredDevice,
                _: &DeviceCredentials,
                _: ReadOnlyDeviceTool,
                args: &Value,
            ) -> CoreResult<String> {
                self.0.lock().unwrap().push(args.clone());
                Ok("observed".into())
            }
        }
        let registry = ReadOnlyToolRegistry::from_json(
            r#"[{"id":"gateway-id","hostname":"NakaokuGW","ip":"192.168.50.1"}]"#,
        )
        .unwrap();
        let transport = Capture(std::sync::Mutex::new(vec![]));
        for tool in [
            "self_network_ping",
            "self_network_traceroute",
            "self_network_test_connection",
            "self_network_test_net_connection",
        ] {
            for host in ["NakaokuGW", "nakaokugw", "gateway-id"] {
                registry
                    .execute(
                        &transport,
                        tool,
                        "localhost",
                        &serde_json::json!({"host":host,"port":22}),
                        &creds(),
                    )
                    .unwrap();
                assert_eq!(
                    transport.0.lock().unwrap().last().unwrap()["host"],
                    "192.168.50.1"
                );
            }
        }
        registry
            .execute(
                &transport,
                "self_network_ping",
                "localhost",
                &serde_json::json!({"host":"unregistered.example"}),
                &creds(),
            )
            .unwrap();
        assert_eq!(
            transport.0.lock().unwrap().last().unwrap()["host"],
            "unregistered.example"
        );
        let missing = ReadOnlyToolRegistry::from_json(r#"[{"hostname":"NakaokuGW"}]"#).unwrap();
        assert!(missing
            .execute(
                &transport,
                "self_network_ping",
                "localhost",
                &serde_json::json!({"host":"NakaokuGW"}),
                &creds()
            )
            .is_err());
        let ambiguous = ReadOnlyToolRegistry::from_json(r#"[{"hostname":"NakaokuGW","ip":"192.0.2.1"},{"hostname":"nakaokugw","ip":"192.0.2.2"}]"#).unwrap();
        assert!(ambiguous
            .execute(
                &transport,
                "self_network_ping",
                "localhost",
                &serde_json::json!({"host":"NakaokuGW"}),
                &creds()
            )
            .is_err());
        assert_eq!(transport.0.lock().unwrap().len(), 13);
    }

    #[test]
    fn port_check_resolves_inventory_names_and_rejects_udp_before_transport() {
        struct Capture(std::sync::Mutex<Vec<Value>>);
        impl CredentialedReadOnlyTransport for Capture {
            fn execute_read_only(
                &self,
                _: &RegisteredDevice,
                _: &DeviceCredentials,
                _: ReadOnlyDeviceTool,
                args: &Value,
            ) -> CoreResult<String> {
                self.0.lock().unwrap().push(args.clone());
                Ok("observed".into())
            }
        }
        let registry =
            ReadOnlyToolRegistry::from_json(r#"[{"hostname":"NakaokuGW","ip":"192.168.50.1"}]"#)
                .unwrap();
        let transport = Capture(std::sync::Mutex::new(vec![]));
        registry
            .execute(
                &transport,
                "self_network_test_connection",
                "localhost",
                &serde_json::json!({"host":"NakaokuGW","port":22}),
                &creds(),
            )
            .unwrap();
        assert_eq!(transport.0.lock().unwrap()[0]["host"], "192.168.50.1");
        for args in [
            serde_json::json!({"host":"NakaokuGW","port":53,"protocol":"udp"}),
            serde_json::json!({"host":"NakaokuGW","port":65536}),
        ] {
            assert!(registry
                .execute(
                    &transport,
                    "self_network_test_connection",
                    "localhost",
                    &args,
                    &creds()
                )
                .is_err());
        }
        assert_eq!(transport.0.lock().unwrap().len(), 1);
    }

    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct Transport(AtomicUsize);
    impl CredentialedReadOnlyTransport for Transport {
        fn execute_read_only(
            &self,
            target: &RegisteredDevice,
            credentials: &DeviceCredentials,
            tool: ReadOnlyDeviceTool,
            _args: &Value,
        ) -> CoreResult<String> {
            assert_eq!(target.hostname, "router-a");
            assert_eq!(credentials.password.as_deref(), Some("secret"));
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(tool.as_str().to_string())
        }
    }
    fn creds() -> DeviceCredentials {
        DeviceCredentials {
            username: "operator".into(),
            password: Some("secret".into()),
            enable_password: None,
            private_key: None,
            passphrase: None,
        }
    }
    fn registry() -> ReadOnlyToolRegistry {
        ReadOnlyToolRegistry::new(vec![RegisteredDevice {
            id: Some("id-1".into()),
            hostname: "router-a".into(),
            ip: Some("192.0.2.1".into()),
            device_type: Some("cisco_ios".into()),
        }])
        .unwrap()
    }

    #[test]
    fn registry_and_tool_metadata_never_contain_secrets() {
        let registry = ReadOnlyToolRegistry::from_json(
            r#"[{"id":"r1","hostname":"r","ip":"192.0.2.1","password":"must-not-leak"}]"#,
        )
        .unwrap();
        let json = serde_json::to_string(&registry.devices()).unwrap();
        assert!(!json.contains("must-not-leak"));
        assert!(format!("{:?}", creds()).contains("[redacted]"));
        assert!(registry.tools().iter().all(|tool| tool.read_only));
    }

    #[test]
    fn only_registered_targets_and_allow_listed_tools_reach_transport() {
        let transport = Transport(AtomicUsize::new(0));
        let args = serde_json::json!({"command":"show version"});
        assert!(registry()
            .execute(&transport, "network_show", "id-1", &args, &creds())
            .is_ok());
        assert!(registry()
            .execute(&transport, "network_config", "id-1", &args, &creds())
            .is_err());
        assert!(registry()
            .execute(
                &transport,
                "fetch_config",
                "203.0.113.8",
                &serde_json::json!({}),
                &creds()
            )
            .is_err());
        assert_eq!(transport.0.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn show_commands_cannot_smuggle_writes_or_shell_chains() {
        let transport = Transport(AtomicUsize::new(0));
        for command in [
            "configure terminal",
            "show version; reload",
            "show version\\nreload",
            "show version | include x",
        ] {
            assert!(registry()
                .execute(
                    &transport,
                    "network_show",
                    "id-1",
                    &serde_json::json!({"command":command}),
                    &creds()
                )
                .is_err());
        }
        assert_eq!(transport.0.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn local_diagnostics_are_available_without_registered_devices_and_validate_arguments() {
        struct Local(AtomicUsize);
        impl CredentialedReadOnlyTransport for Local {
            fn execute_read_only(
                &self,
                target: &RegisteredDevice,
                _: &DeviceCredentials,
                tool: ReadOnlyDeviceTool,
                _: &Value,
            ) -> CoreResult<String> {
                assert_eq!(target.hostname, "localhost");
                assert_eq!(tool, ReadOnlyDeviceTool::SelfNetworkPing);
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok("ping accepted".into())
            }
        }
        let registry = ReadOnlyToolRegistry::default();
        let local = Local(AtomicUsize::new(0));
        let result = registry
            .execute(
                &local,
                "self_network_ping",
                "localhost",
                &serde_json::json!({"host":"192.0.2.1","count":2}),
                &creds(),
            )
            .unwrap();
        assert!(result.success);
        assert!(registry
            .execute(
                &local,
                "self_network_ping",
                "localhost",
                &serde_json::json!({"host":"-f"}),
                &creds()
            )
            .is_err());
        assert_eq!(local.0.load(Ordering::SeqCst), 1);
        assert!(registry
            .tools()
            .iter()
            .any(|tool| tool.id == "self_network_route"));
    }
}
