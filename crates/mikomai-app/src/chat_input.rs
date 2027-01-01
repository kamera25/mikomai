//! Typed chat input passed directly across the application boundary.
use crate::error::{AppError, ErrorCode};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ChatRole {
    User,
    Assistant,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HistoryEntry {
    pub role: ChatRole,
    pub text: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ChatAttachment {
    Text {
        name: String,
        text: String,
    },
    Image {
        name: String,
        mime_type: String,
        data: Vec<u8>,
    },
    /// Document file (PDF, HTML, Markdown, or plain text) intended for
    /// local-mode RAG ingestion into `knowledge_dir` and SQLite.
    File {
        name: String,
        mime_type: String,
        data: Vec<u8>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegisteredDevice {
    pub id: String,
    pub hostname: String,
    pub ip: String,
    pub device_type: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ChatRequest {
    pub version: u32,
    pub message: String,
    pub history: Vec<HistoryEntry>,
    pub documents_dir: String,
    pub knowledge_dir: String,
    pub attachments: Vec<ChatAttachment>,
    pub devices: Vec<RegisteredDevice>,
    pub agent: bool,
}
impl ChatRequest {
    pub fn validate(&self) -> Result<(), AppError> {
        let invalid = |message: String| AppError::new(ErrorCode::InvalidInput, false, message);
        if self.version != 1 {
            return Err(invalid("Unsupported ChatRequest version".into()));
        }
        let mut strings = vec![
            self.message.as_str(),
            &self.documents_dir,
            &self.knowledge_dir,
        ];
        strings.extend(self.history.iter().map(|h| h.text.as_str()));
        let mut images = 0;
        let mut total = 0;
        let mut doc_files = 0;
        let mut doc_total = 0;
        for attachment in &self.attachments {
            match attachment {
                ChatAttachment::Text { name, text } => {
                    strings.extend([name.as_str(), text.as_str()]);
                }
                ChatAttachment::Image {
                    name,
                    mime_type,
                    data,
                } => {
                    strings.extend([name.as_str(), mime_type.as_str()]);
                    images += 1;
                    total += data.len();
                    mikomai_core::vision::ImageInput {
                        name: name.clone(),
                        mime_type: mime_type.clone(),
                        data: data.clone(),
                    }
                    .validate()
                    .map_err(|e| invalid(e.to_string()))?;
                }
                ChatAttachment::File {
                    name,
                    mime_type,
                    data,
                } => {
                    strings.extend([name.as_str(), mime_type.as_str()]);
                    if name.trim().is_empty()
                        || name.contains(['/', '\\'])
                        || name.chars().any(char::is_control)
                    {
                        return Err(invalid("添付ファイル名が不正です".into()));
                    }
                    let ext = std::path::Path::new(name)
                        .extension()
                        .and_then(|v| v.to_str())
                        .unwrap_or("");
                    if !mikomai_core::attachment_policy::is_ingestible_document_extension(ext) {
                        return Err(invalid(format!(
                            "未対応のドキュメント形式です: {name}（対応: PDF, HTML, MD, TXT）"
                        )));
                    }
                    if data.is_empty() {
                        return Err(invalid(format!("添付ファイルが空です: {name}")));
                    }
                    if data.len() > mikomai_core::attachment_policy::MAX_DOCUMENT_ATTACHMENT_BYTES {
                        return Err(invalid(format!(
                            "ドキュメントは1ファイル20 MiB以下にしてください: {name}"
                        )));
                    }
                    doc_files += 1;
                    doc_total += data.len();
                }
            }
        }
        if doc_files > mikomai_core::attachment_policy::MAX_DOCUMENT_ATTACHMENTS
            || doc_total > mikomai_core::attachment_policy::MAX_TOTAL_DOCUMENT_ATTACHMENT_BYTES
        {
            return Err(invalid(
                "ドキュメント添付は4ファイル以下、合計32 MiB以下にしてください".into(),
            ));
        }
        for device in &self.devices {
            strings.extend([
                device.id.as_str(),
                &device.hostname,
                &device.ip,
                &device.device_type,
            ]);
        }
        if strings.iter().any(|s| s.contains('\0')) {
            return Err(invalid("Chat input must not contain NUL characters".into()));
        }
        if images > mikomai_core::vision::MAX_IMAGES
            || total > mikomai_core::vision::MAX_TOTAL_IMAGE_BYTES
        {
            return Err(invalid(
                "画像は4ファイル以下、合計16 MiB以下にしてください".into(),
            ));
        }
        mikomai_core::attachment_policy::validate_native_text_payload(&self.attachment_text())
            .map_err(|e| invalid(e.to_string()))?;
        Ok(())
    }
    pub(crate) fn attachment_text(&self) -> String {
        self.attachments
            .iter()
            .filter_map(|a| match a {
                ChatAttachment::Text { name, text } => Some((name, text)),
                _ => None,
            })
            .enumerate()
            .map(|(i, (name, text))| format!("[添付ファイル {}: {name}]\n{text}", i + 1))
            .collect::<Vec<_>>()
            .join("\n\n")
    }
    #[cfg(test)]
    pub(crate) fn history_text(&self) -> String {
        self.history
            .iter()
            .map(|h| {
                format!(
                    "{}: {}",
                    match h.role {
                        ChatRole::User => "ユーザー",
                        ChatRole::Assistant => "MIKOMAI",
                    },
                    h.text
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub(crate) fn last_user_text(&self) -> Option<&str> {
        self.history
            .iter()
            .rev()
            .find(|entry| entry.role == ChatRole::User)
            .map(|entry| entry.text.as_str())
    }
    pub(crate) fn mentions_registered_device(&self, message: &str) -> bool {
        let lower = message.to_lowercase();
        self.devices.iter().any(|dev| {
            (!dev.hostname.trim().is_empty() && lower.contains(&dev.hostname.to_lowercase()))
                || (!dev.ip.trim().is_empty() && lower.contains(&dev.ip.to_lowercase()))
        })
    }
    /// Formats only the last user turn and a bounded summary of the immediately
    /// following assistant reply for Nev-gated anaphora/target disambiguation.
    pub(crate) fn last_turn_anaphora_hint(&self) -> Option<String> {
        let user_idx = self
            .history
            .iter()
            .rposition(|entry| entry.role == ChatRole::User)?;
        let last_user = &self.history[user_idx].text;
        let last_assistant = self
            .history
            .get(user_idx + 1)
            .filter(|entry| entry.role == ChatRole::Assistant)
            .map(|entry| entry.text.as_str());
        Some(mikomai_core::nev::format_minimal_anaphora_context(
            last_user,
            last_assistant,
        ))
    }

    pub(crate) fn last_mentioned_registered_device(
        &self,
        devices: &[mikomai_core::device::RegisteredDevice],
    ) -> Option<String> {
        for entry in self.history.iter().rev() {
            let lower = entry.text.to_ascii_lowercase();
            if lower.trim().is_empty() {
                continue;
            }
            for dev in devices {
                if !dev.hostname.trim().is_empty()
                    && lower.contains(&dev.hostname.to_ascii_lowercase())
                {
                    return Some(dev.hostname.clone());
                }
                if let Some(ip) = dev.ip.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    if lower.contains(&ip.to_ascii_lowercase()) {
                        return Some(dev.hostname.clone());
                    }
                }
            }
        }
        None
    }
    pub(crate) fn registered_devices(&self) -> Vec<mikomai_core::device::RegisteredDevice> {
        fn non_empty(value: &str) -> Option<String> {
            (!value.trim().is_empty()).then(|| value.to_owned())
        }
        self.devices
            .iter()
            .map(|device| mikomai_core::device::RegisteredDevice {
                id: non_empty(&device.id),
                hostname: device.hostname.clone(),
                ip: non_empty(&device.ip),
                device_type: non_empty(&device.device_type),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> ChatRequest {
        ChatRequest {
            version: 1,
            message: "F220のVLAN設定".into(),
            history: vec![
                HistoryEntry {
                    role: ChatRole::User,
                    text: "前の質問\n続き".into(),
                },
                HistoryEntry {
                    role: ChatRole::Assistant,
                    text: "前の回答".into(),
                },
            ],
            documents_dir: String::new(),
            knowledge_dir: String::new(),
            attachments: vec![],
            devices: vec![RegisteredDevice {
                id: "router-id".into(),
                hostname: "router-01".into(),
                ip: "192.0.2.1".into(),
                device_type: "furukawa_fitelnet".into(),
            }],
            agent: true,
        }
    }
    #[test]
    fn records_preserve_multiline_history_device_metadata_and_image_bytes() {
        let mut input = request();
        let png = include_bytes!("../tests/fixtures/red-square.png").to_vec();
        input.attachments = vec![
            ChatAttachment::Text {
                name: "note.md".into(),
                text: "日本語メモ".into(),
            },
            ChatAttachment::Image {
                name: "red.png".into(),
                mime_type: "image/png".into(),
                data: png.clone(),
            },
        ];
        input.devices.push(RegisteredDevice {
            id: "   ".into(),
            hostname: "router-02".into(),
            ip: String::new(),
            device_type: String::new(),
        });
        input.validate().unwrap();
        let restored: ChatRequest =
            serde_json::from_str(&serde_json::to_string(&input).unwrap()).unwrap();
        assert_eq!(restored, input);
        assert_eq!(
            input.history_text(),
            "ユーザー: 前の質問\n続き\nMIKOMAI: 前の回答"
        );
        let hint = input.last_turn_anaphora_hint().unwrap();
        assert!(hint.contains("前の質問\n続き"));
        assert!(hint.contains("前の回答"));
        assert!(hint.contains("観測事実の根拠には使用禁止"));
        assert_eq!(
            input.attachment_text(),
            "[添付ファイル 1: note.md]\n日本語メモ"
        );
        assert!(matches!(
            &input.attachments[1],
            ChatAttachment::Image { data, .. } if data == &png
        ));
        let devices = input.registered_devices();
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].id.as_deref(), Some("router-id"));
        assert_eq!(devices[0].hostname, "router-01");
        assert_eq!(devices[0].ip.as_deref(), Some("192.0.2.1"));
        assert_eq!(devices[0].device_type.as_deref(), Some("furukawa_fitelnet"));
        assert_eq!(devices[1].id, None);
        assert_eq!(devices[1].hostname, "router-02");
        assert_eq!(devices[1].ip, None);
        assert_eq!(devices[1].device_type, None);
    }
    #[test]
    fn invalid_input_is_rejected_before_task_registration() {
        let engine = crate::api::test_engine();
        let mut input = request();
        input.version = 2;
        let error = engine
            .submit(crate::api::Command::Chat { request: input })
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);
        assert!(!error.retryable);
        let mut input = request();
        input.message.push('\0');
        assert_eq!(
            engine
                .submit(crate::api::Command::Chat { request: input })
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        let mut input = request();
        input.attachments.push(ChatAttachment::Image {
            name: "fake.png".into(),
            mime_type: "image/png".into(),
            data: b"not an image".to_vec(),
        });
        assert_eq!(
            engine
                .submit(crate::api::Command::Chat { request: input })
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        assert_eq!(engine.service.load_document("tasks").unwrap(), None);
    }
    #[test]
    fn image_count_and_text_policy_are_enforced_for_typed_requests() {
        let mut input = request();
        input.attachments = vec![
            ChatAttachment::Image {
                name: "red.png".into(),
                mime_type: "image/png".into(),
                data: include_bytes!("../tests/fixtures/red-square.png").to_vec()
            };
            5
        ];
        assert_eq!(input.validate().unwrap_err().code, ErrorCode::InvalidInput);
        input.attachments = vec![ChatAttachment::Text {
            name: "oversized.md".into(),
            text: "x".repeat(mikomai_core::attachment_policy::MAX_NATIVE_TEXT_ATTACHMENT_BYTES + 1),
        }];
        assert_eq!(input.validate().unwrap_err().code, ErrorCode::InvalidInput);
    }
}
