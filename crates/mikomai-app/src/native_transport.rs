//! Pure-Rust read-only tool transport and fast-route execution.
use mikomai_adapters::portable_device::{
    CredentialedReadOnlyTransport, DeviceCredentials, ReadOnlyDeviceTool, ReadOnlyToolRegistry,
    RegisteredDevice,
};
use mikomai_core::port::ToolResult;
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub(crate) struct NativeReadOnlyTransport;

impl CredentialedReadOnlyTransport for NativeReadOnlyTransport {
    fn execute_read_only(
        &self,
        target: &RegisteredDevice,
        _credentials: &DeviceCredentials,
        tool: ReadOnlyDeviceTool,
        args: &Value,
    ) -> Result<String, String> {
        let target_json = serde_json::to_value(target).map_err(|e| e.to_string())?;
        let name = tool.as_str();
        let result = catch_unwind(AssertUnwindSafe(|| {
            crate::native_execution::execute_tool(name, &target_json, args)
        }))
        .unwrap_or_else(|_| Err("native tool failed".into()));
        crate::debug_trace::emit(
            "tool_response",
            json!({
                "tool": name,
                "success": result.is_ok(),
                "output": match &result {
                    Ok(value) => value,
                    Err(error) => error,
                },
            }),
        );
        let payload = match result {
            Ok(text) => json!({ "success": true, "output": text }),
            Err(error) => json!({ "success": false, "output": error }),
        };
        Ok(payload.to_string())
    }
}

pub(crate) fn execute_fast_route(
    shortcut: &mikomai_core::dispatch::LegacyShortcut,
    registry: &ReadOnlyToolRegistry,
    transport: &dyn CredentialedReadOnlyTransport,
) -> Result<ToolResult, String> {
    let credentials = DeviceCredentials {
        username: String::new(),
        password: None,
        enable_password: None,
        private_key: None,
        passphrase: None,
    };
    let result = registry.execute(
        transport,
        shortcut
            .tool
            .as_deref()
            .ok_or("fast route requires a tool")?,
        "localhost",
        &shortcut.args,
        &credentials,
    )?;
    let decoded = serde_json::from_str::<ToolResult>(&result.output).unwrap_or(ToolResult {
        success: true,
        output: result.output,
    });
    Ok(ToolResult {
        success: decoded.success,
        output: mikomai_core::redaction::redact_network_secrets(&decoded.output),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mikomai_core::dispatch::LegacyShortcut;

    struct StaticTransport {
        response: Result<String, String>,
    }

    impl CredentialedReadOnlyTransport for StaticTransport {
        fn execute_read_only(
            &self,
            _target: &RegisteredDevice,
            _credentials: &DeviceCredentials,
            _tool: ReadOnlyDeviceTool,
            _args: &Value,
        ) -> Result<String, String> {
            self.response.clone()
        }
    }

    fn ping_shortcut() -> LegacyShortcut {
        LegacyShortcut {
            tool: Some("self_network_ping".into()),
            target: Some("localhost".into()),
            args: json!({ "host": "192.0.2.1" }),
            reply: None,
        }
    }

    #[test]
    fn fast_route_decodes_success_and_redacts_secrets() {
        let registry = ReadOnlyToolRegistry::default();
        let transport = StaticTransport {
            response: Ok(json!({
                "success": true,
                "output": "ok\nenable secret s3cr3t-value\n"
            })
            .to_string()),
        };
        let result = execute_fast_route(&ping_shortcut(), &registry, &transport).unwrap();
        assert!(result.success);
        assert!(result.output.contains("ok"));
        assert!(!result.output.contains("s3cr3t-value"));
    }

    #[test]
    fn fast_route_propagates_tool_failure_and_transport_error() {
        let registry = ReadOnlyToolRegistry::default();
        let failed = StaticTransport {
            response: Ok(json!({
                "success": false,
                "output": "host unreachable"
            })
            .to_string()),
        };
        let result = execute_fast_route(&ping_shortcut(), &registry, &failed).unwrap();
        assert!(!result.success);
        assert_eq!(result.output, "host unreachable");

        let errored = StaticTransport {
            response: Err("transport unavailable".into()),
        };
        let error = execute_fast_route(&ping_shortcut(), &registry, &errored).unwrap_err();
        assert_eq!(error, "transport unavailable");
    }
}
