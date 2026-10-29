//! Native host callback adapters for tools and operation proposals.
use crate::bridge::MikomaiToolCallback;
use mikomai_core::port::ToolResult;
use std::ffi::{CStr, CString};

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
