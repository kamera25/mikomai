//! Pure-Rust read-only tool transport and fast-route execution.
use crate::error::{AppError, AppResult};
use mikomai_adapters::device::{
    CredentialedReadOnlyTransport, DeviceCredentials, ReadOnlyDeviceTool, ReadOnlyToolRegistry,
    RegisteredDevice,
};
use mikomai_core::port::ToolResult;
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub(crate) struct NativeReadOnlyTransport {
    pub(crate) service: std::sync::Arc<crate::MikomaiService>,
}

impl CredentialedReadOnlyTransport for NativeReadOnlyTransport {
    fn execute_read_only(
        &self,
        target: &RegisteredDevice,
        _credentials: &DeviceCredentials,
        tool: ReadOnlyDeviceTool,
        args: &Value,
    ) -> mikomai_adapters::error::AdapterResult<String> {
        let target_json = serde_json::to_value(target)
            .map_err(|e| mikomai_adapters::error::AdapterError::serialization(e.to_string()))?;
        let name = tool.as_str();
        let result = catch_unwind(AssertUnwindSafe(|| {
            crate::native_execution::execute_tool_for(&self.service, name, &target_json, args)
        }))
        .unwrap_or_else(|_| Err(AppError::internal("native tool failed")));
        crate::debug_trace::emit(
            "tool_response",
            json!({
                "tool": name,
                "success": result.is_ok(),
                "output": match &result {
                    Ok(value) => value.as_str(),
                    Err(error) => error.user_message.as_str(),
                },
            }),
        );
        let payload = match result {
            Ok(text) => json!({ "success": true, "output": text }),
            Err(error) => json!({ "success": false, "output": error.user_message }),
        };
        Ok(payload.to_string())
    }
}

pub(crate) fn execute_fast_route(
    shortcut: &mikomai_core::dispatch::LegacyShortcut,
    registry: &ReadOnlyToolRegistry,
    transport: &dyn CredentialedReadOnlyTransport,
) -> AppResult<ToolResult> {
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
            .ok_or_else(|| AppError::invalid_input("fast route requires a tool"))?,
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
        response: AppResult<String>,
    }

    impl CredentialedReadOnlyTransport for StaticTransport {
        fn execute_read_only(
            &self,
            _target: &RegisteredDevice,
            _credentials: &DeviceCredentials,
            _tool: ReadOnlyDeviceTool,
            _args: &Value,
        ) -> mikomai_adapters::error::AdapterResult<String> {
            self.response.clone().map_err(AppError::into_adapter)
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
            response: Err(AppError::internal("transport unavailable")),
        };
        let error = execute_fast_route(&ping_shortcut(), &registry, &errored).unwrap_err();
        assert_eq!(error.user_message, "transport unavailable");
    }
}
