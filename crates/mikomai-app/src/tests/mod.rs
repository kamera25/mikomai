use crate::error::AppResult;
mod agent_chat;
mod assistant_chat;
mod executors;
mod operations;

use crate::*;
use mikomai_adapters::portable_device::{
    CredentialedReadOnlyTransport, DeviceCredentials, ReadOnlyDeviceTool,
    RegisteredDevice as AdapterDevice,
};
use std::sync::{Arc, Mutex};

pub(super) struct FnTransport<F>(F);

impl<F> CredentialedReadOnlyTransport for FnTransport<F>
where
    F: Fn(&AdapterDevice, ReadOnlyDeviceTool, &serde_json::Value) -> AppResult<String>
        + Send
        + Sync,
{
    fn execute_read_only(
        &self,
        target: &AdapterDevice,
        _credentials: &DeviceCredentials,
        tool: ReadOnlyDeviceTool,
        args: &serde_json::Value,
    ) -> mikomai_adapters::error::AdapterResult<String> {
        (self.0)(target, tool, args).map_err(crate::error::AppError::into_adapter)
    }
}

impl<F> FnTransport<F>
where
    F: Fn(&AdapterDevice, ReadOnlyDeviceTool, &serde_json::Value) -> AppResult<String>
        + Send
        + Sync
        + 'static,
{
    pub(super) fn new(f: F) -> Self {
        Self(f)
    }
}

pub(super) fn agent_request(
    message: &str,
    devices: Vec<crate::chat_input::RegisteredDevice>,
) -> crate::chat_input::ChatRequest {
    crate::chat_input::ChatRequest {
        version: 1,
        message: message.into(),
        history: vec![],
        documents_dir: String::new(),
        knowledge_dir: String::new(),
        attachments: vec![],
        devices,
        agent: true,
    }
}

pub(super) fn chat_device(
    id: &str,
    hostname: &str,
    ip: &str,
    device_type: &str,
) -> crate::chat_input::RegisteredDevice {
    crate::chat_input::RegisteredDevice {
        id: id.into(),
        hostname: hostname.into(),
        ip: ip.into(),
        device_type: device_type.into(),
    }
}

pub(super) type CapturedChunks = Arc<Mutex<Vec<(String, bool)>>>;

pub(super) fn capture_listener() -> (Arc<dyn crate::chat::ChatListener>, CapturedChunks) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let captured = events.clone();
    let listener: Arc<dyn crate::chat::ChatListener> = Arc::new(move |text: &str, done: bool| {
        captured.lock().unwrap().push((text.to_owned(), done));
    });
    (listener, events)
}

pub(super) fn fake_watch_transport() -> Arc<dyn CredentialedReadOnlyTransport> {
    Arc::new(FnTransport::new(|target, _tool, _args| {
        let output = if target.hostname != "invalid-router" {
            r#"{"usage":90}"#
        } else {
            "{}"
        };
        Ok(serde_json::json!({"success": true, "output": output}).to_string())
    }))
}

pub(crate) fn assistant_request(
    message: &str,
    history: &str,
    docs: &str,
    index: &str,
) -> crate::chat_input::ChatRequest {
    crate::chat_input::ChatRequest {
        version: 1,
        message: message.into(),
        history: if history.is_empty() {
            vec![]
        } else {
            vec![crate::chat_input::HistoryEntry {
                role: crate::chat_input::ChatRole::User,
                text: history.into(),
            }]
        },
        documents_dir: docs.into(),
        knowledge_dir: index.into(),
        attachments: vec![],
        devices: vec![],
        agent: false,
    }
}

pub(super) fn arp_inventory(
    names: &[&str],
) -> Vec<mikomai_adapters::portable_device::RegisteredDevice> {
    names
        .iter()
        .map(|name| mikomai_adapters::portable_device::RegisteredDevice {
            id: None,
            hostname: (*name).into(),
            ip: Some("192.0.2.1".into()),
            device_type: Some("F220".into()),
        })
        .collect()
}

pub(super) fn arp_chat_devices(names: &[&str]) -> Vec<crate::chat_input::RegisteredDevice> {
    names
        .iter()
        .map(|name| chat_device("", name, "192.0.2.1", "F220"))
        .collect()
}

pub(super) type ToolCallRecord = (String, serde_json::Value, serde_json::Value);

pub(super) fn fake_arp_transport(
    calls: Arc<Mutex<Vec<ToolCallRecord>>>,
) -> Arc<dyn CredentialedReadOnlyTransport> {
    Arc::new(FnTransport::new(move |target, tool, args| {
        let target_json = serde_json::to_value(target).unwrap();
        calls
            .lock()
            .unwrap()
            .push((tool.as_str().into(), target_json.clone(), args.clone()));
        let (ip, mac, interface) = if target_json["deviceType"] == "yamaha" {
            ("192.168.20.1", "44:55:66:b3:37:22", "LAN1(port1)")
        } else if target_json["hostname"] == "NakaokuGW" {
            ("192.168.50.23", "62:4f:b0:f6:25:23", "Vlan1")
        } else {
            ("192.0.2.10", "aa:bb:cc:dd:ee:ff", "GigaEthernet 1/1")
        };
        let table = serde_json::json!({
            "version": "1.0",
            "metadata": {
                "generated_at": chrono::Utc::now(),
                "source_device": target_json["hostname"],
                "os_type": target_json["deviceType"],
            },
            "arp_table": [{
                "ip_address": ip,
                "mac_address": mac,
                "interface": interface,
                "type": "dynamic",
                "age_seconds": null,
            }],
        });
        Ok(serde_json::json!({"success": true, "output": table.to_string()}).to_string())
    }))
}

pub(super) fn fake_raw_arp_transport(
    calls: Arc<Mutex<Vec<ToolCallRecord>>>,
) -> Arc<dyn CredentialedReadOnlyTransport> {
    Arc::new(FnTransport::new(move |target, tool, args| {
        calls.lock().unwrap().push((
            tool.as_str().into(),
            serde_json::to_value(target).unwrap(),
            args.clone(),
        ));
        Ok(serde_json::json!({
            "success": true,
            "output": "unusual0 aa:bb:cc:dd:ee:ff 192.0.2.20 dynamic 50",
        })
        .to_string())
    }))
}
