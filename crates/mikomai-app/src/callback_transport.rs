//! Native host callback adapters for tools and operation proposals.
use crate::bridge::{MikomaiPlanCallback, MikomaiToolCallback};
use mikomai_core::domain::OperationPlan;
use mikomai_core::port::{PortFuture, ToolResult};
use std::ffi::{CStr, CString};

pub(super) struct SwiftPlanTransport {
    pub(super) callback: Option<MikomaiPlanCallback>,
    pub(super) context: usize,
}
impl mikomai_core::port::OperationProposalPort for SwiftPlanTransport {
    fn propose<'a>(
        &'a self,
        target: &'a str,
        tool_id: &'a str,
        args: &'a serde_json::Value,
        rationale: &'a str,
    ) -> PortFuture<'a, OperationPlan> {
        Box::pin(async move {
            let callback = self
                .callback
                .ok_or_else(|| "native operation approval callback is unavailable".to_string())?;
            let target_c = CString::new(target).map_err(|error| error.to_string())?;
            let tool_c = CString::new(tool_id).map_err(|error| error.to_string())?;
            let args_c =
                CString::new(serde_json::to_string(&args).map_err(|error| error.to_string())?)
                    .map_err(|error| error.to_string())?;
            let rationale_c = CString::new(rationale).map_err(|error| error.to_string())?;
            let mut output = vec![0_i8; 256 * 1024];
            let status = unsafe {
                callback(
                    target_c.as_ptr(),
                    tool_c.as_ptr(),
                    args_c.as_ptr(),
                    rationale_c.as_ptr(),
                    output.as_mut_ptr(),
                    output.len(),
                    self.context as *mut std::ffi::c_void,
                )
            };
            let end = output
                .iter()
                .position(|byte| *byte == 0)
                .ok_or("native plan response is not NUL-terminated")?;
            let bytes = output[..end]
                .iter()
                .map(|byte| *byte as u8)
                .collect::<Vec<_>>();
            let plan_json = String::from_utf8(bytes)
                .map_err(|e| format!("native plan response is not UTF-8: {e}"))?;
            if status != 0 {
                return Err(if plan_json.is_empty() {
                    "Swift could not create the approved operation plan".into()
                } else {
                    plan_json
                });
            }
            let plan: OperationPlan = serde_json::from_str(&plan_json)
                .map_err(|error| format!("native operation plan response was invalid: {error}"))?;
            Ok(plan)
        })
    }
}

pub(super) struct SwiftCallbackTransport {
    pub(super) callback: MikomaiToolCallback,
    pub(super) context: usize,
}

pub(super) fn execute_fast_route(
    shortcut: &mikomai_core::dispatch::LegacyShortcut,
    registry: &mikomai_adapters::portable_device::ReadOnlyToolRegistry,
    transport: &SwiftCallbackTransport,
) -> Result<ToolResult, String> {
    let credentials = mikomai_adapters::portable_device::DeviceCredentials {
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

impl mikomai_adapters::portable_device::CredentialedReadOnlyTransport for SwiftCallbackTransport {
    fn execute_read_only(
        &self,
        target: &mikomai_adapters::portable_device::RegisteredDevice,
        _credentials: &mikomai_adapters::portable_device::DeviceCredentials,
        tool: mikomai_adapters::portable_device::ReadOnlyDeviceTool,
        args: &serde_json::Value,
    ) -> Result<String, String> {
        let capacity =
            if tool == mikomai_adapters::portable_device::ReadOnlyDeviceTool::SelfNetworkNwdiag {
                8 * 1024 * 1024
            } else {
                256 * 1024
            };
        let tool = CString::new(tool.as_str()).unwrap();
        let target =
            CString::new(serde_json::to_string(target).map_err(|e| e.to_string())?).unwrap();
        let args = CString::new(serde_json::to_string(args).map_err(|e| e.to_string())?).unwrap();
        let mut output = vec![0_i8; capacity];
        let status = unsafe {
            (self.callback)(
                tool.as_ptr(),
                target.as_ptr(),
                args.as_ptr(),
                output.as_mut_ptr(),
                output.len(),
                self.context as *mut std::ffi::c_void,
            )
        };
        let text = unsafe {
            CStr::from_ptr(output.as_ptr())
                .to_string_lossy()
                .into_owned()
        };
        if status == 0 {
            Ok(text)
        } else {
            Err(if text.is_empty() {
                "Swift network tool failed".into()
            } else {
                text
            })
        }
    }
}
