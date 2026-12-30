//! The sole foreign-language boundary, generated for Swift and C# from this crate.
use std::collections::HashMap;
use std::sync::Arc;

mod adapters;
pub use adapters::wire_default_adapters;
mod watch_contract;
pub use watch_contract::*;

// Domain files are included into the crate root so UniFFI's `module_path!()`-based
// API checksums remain byte-for-byte identical to the checked-in Swift/C# bindings.
include!("error.rs");
include!("chat.rs");
include!("connections.rs");
include!("sessions.rs");
include!("settings.rs");
include!("events.rs");
include!("queries.rs");
include!("service.rs");

uniffi::setup_scaffolding!();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_error_maps_all_error_codes_and_preserves_metadata() {
        use mikomai_app::error::ErrorCode as Src;
        let cases = [
            (Src::InvalidInput, false, "invalid"),
            (Src::NotFound, false, "missing"),
            (Src::InvalidState, false, "bad state"),
            (Src::Cancelled, false, "cancelled"),
            (Src::Timeout, true, "timeout"),
            (Src::Unknown, false, "unknown"),
            (Src::Storage, false, "storage"),
            (Src::Internal, false, "internal"),
        ];
        for (src_code, retryable, msg) in cases {
            let mapped =
                AppError::from(mikomai_app::error::AppError::new(src_code, retryable, msg));
            let AppError::Failure {
                code,
                retryable: mapped_retryable,
                user_message,
            } = mapped;
            assert_eq!(mapped_retryable, retryable);
            assert_eq!(user_message, msg);
            let matches_expected = matches!(
                (src_code, code),
                (Src::InvalidInput, ErrorCode::InvalidInput)
                    | (Src::NotFound, ErrorCode::NotFound)
                    | (Src::InvalidState, ErrorCode::InvalidState)
                    | (Src::Cancelled, ErrorCode::Cancelled)
                    | (Src::Timeout, ErrorCode::Timeout)
                    | (Src::Unknown, ErrorCode::Unknown)
                    | (Src::Storage, ErrorCode::Storage)
                    | (Src::Internal, ErrorCode::Internal)
            );
            assert!(matches_expected, "unexpected mapping for {src_code:?}");
        }
    }

    #[test]
    fn structured_value_converts_all_variants() {
        use mikomai_app::event_payload::StructuredValue as Src;
        let mut fields = HashMap::new();
        fields.insert("null".into(), Src::Null);
        fields.insert("bool".into(), Src::Boolean { value: true });
        fields.insert(
            "text".into(),
            Src::Text {
                value: "日本語".into(),
            },
        );
        fields.insert("int".into(), Src::Integer { value: -42 });
        fields.insert("uint".into(), Src::Unsigned { value: u64::MAX });
        fields.insert("float".into(), Src::Float { value: 3.5 });
        fields.insert(
            "arr".into(),
            Src::Array {
                items: vec![Src::Integer { value: 1 }],
            },
        );
        let converted = StructuredValue::from(Src::Object { fields });
        let StructuredValue::Object { fields } = converted else {
            panic!("expected object");
        };
        assert!(matches!(fields["null"], StructuredValue::Null));
        assert!(matches!(
            fields["bool"],
            StructuredValue::Boolean { value: true }
        ));
        assert!(matches!(
            &fields["text"],
            StructuredValue::Text { value } if value == "日本語"
        ));
        assert!(matches!(
            fields["int"],
            StructuredValue::Integer { value: -42 }
        ));
        assert!(matches!(
            fields["uint"],
            StructuredValue::Unsigned { value } if value == u64::MAX
        ));
        assert!(matches!(
            fields["float"],
            StructuredValue::Float { value } if (value - 3.5).abs() < f64::EPSILON
        ));
        assert!(matches!(
            &fields["arr"],
            StructuredValue::Array { items } if items.len() == 1
        ));
    }

    #[test]
    fn chat_request_conversion_preserves_history_attachments_devices_and_agent() {
        let req = ChatRequest {
            version: 1,
            message: "check r1".into(),
            history: vec![
                HistoryEntry {
                    role: ChatRole::User,
                    text: "hello".into(),
                },
                HistoryEntry {
                    role: ChatRole::Assistant,
                    text: "hi".into(),
                },
            ],
            documents_dir: "/docs".into(),
            knowledge_dir: "/knowledge".into(),
            attachments: vec![
                ChatAttachment::Text {
                    name: "notes.md".into(),
                    text: "body".into(),
                },
                ChatAttachment::Image {
                    name: "shot.png".into(),
                    mime_type: "image/png".into(),
                    data: vec![1, 2, 3],
                },
            ],
            devices: vec![RegisteredDevice {
                id: "dev-1".into(),
                hostname: "r1".into(),
                ip: "192.0.2.1".into(),
                device_type: "cisco_ios".into(),
            }],
            agent: true,
        };
        let converted = mikomai_app::chat_input::ChatRequest::from(req);
        assert_eq!(converted.version, 1);
        assert_eq!(converted.message, "check r1");
        assert!(converted.agent);
        assert_eq!(converted.history.len(), 2);
        assert_eq!(
            converted.history[0].role,
            mikomai_app::chat_input::ChatRole::User
        );
        assert_eq!(
            converted.history[1].role,
            mikomai_app::chat_input::ChatRole::Assistant
        );
        assert_eq!(converted.attachments.len(), 2);
        assert!(matches!(
            &converted.attachments[1],
            mikomai_app::chat_input::ChatAttachment::Image { name, mime_type, data }
            if name == "shot.png" && mime_type == "image/png" && data == &vec![1, 2, 3]
        ));
        assert_eq!(converted.devices[0].hostname, "r1");
    }

    #[test]
    fn task_event_payload_converts_core_variants() {
        use mikomai_app::event_payload as src;
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Stream {
                text: "chunk".into(),
                done: true,
            }),
            TaskEventPayload::Stream { text, done: true } if text == "chunk"
        ));
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Progress {
                progress: src::AgentProgress {
                    phase: "p".into(),
                    next_action: "n".into(),
                    detail: "d".into(),
                },
            }),
            TaskEventPayload::Progress { .. }
        ));
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Diagnostic {
                record: src::DiagnosticRecord {
                    timestamp: Some("2026-01-01T00:00:00Z".into()),
                    kind: mikomai_app::event_kind::TaskEventKind::ToolResponse,
                    data: src::StructuredValue::Null,
                    tool_result: Some(src::ToolObservation {
                        tool: "get_state".into(),
                        output: "ok".into(),
                        succeeded: true,
                    }),
                },
            }),
            TaskEventPayload::Diagnostic { .. }
        ));
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Approval {
                request: src::ApprovalRequest {
                    id: "id".into(),
                    plan_hash: "hash".into(),
                    tool_id: "network_config".into(),
                    target: Some("r1".into()),
                    rationale: "why".into(),
                    status: serde_json::from_str("\"pending\"").unwrap(),
                    args: src::StructuredValue::Null,
                    message: "approve".into(),
                },
            }),
            TaskEventPayload::Approval { .. }
        ));
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Response {
                status: 0,
                text: "done".into(),
            }),
            TaskEventPayload::Response { status: 0, text } if text == "done"
        ));
        assert!(matches!(
            TaskEventPayload::from(src::TaskEventPayload::Lifecycle {
                text: "queued".into(),
            }),
            TaskEventPayload::Lifecycle { text } if text == "queued"
        ));
    }

    #[test]
    fn service_submit_rejects_invalid_watch_params_json_before_engine_dispatch() {
        let service = MikomaiService::new();
        let command = Command::MutateWatch {
            mutation: WatchMutation::Create {
                request: WatchCreateRequest {
                    name: "invalid".into(),
                    ir: WatchProgram {
                        version: 1,
                        schedule: TaskSchedule::Interval { every_seconds: 60 },
                        steps: vec![TaskStep {
                            id: "s1".into(),
                            tool: TaskTool::GetState,
                            device: None,
                            command: None,
                            resource: None,
                            interface: None,
                            host: None,
                            destination: None,
                            scope: None,
                            count: None,
                            size: None,
                            df: None,
                            port: None,
                            params_json: Some("{invalid".into()),
                        }],
                        success_rules: vec![SuccessRule::NoError],
                        semantic_criterion: None,
                        extractors: Vec::new(),
                        answer_template: None,
                        notification: NotificationPolicy {
                            enabled: false,
                            on_failure: false,
                            on_condition_match: false,
                            message: String::new(),
                        },
                    },
                },
            },
        };
        let err = service.submit(command).unwrap_err();
        assert!(matches!(
            err,
            AppError::Failure {
                code: ErrorCode::InvalidInput,
                retryable: false,
                ..
            }
        ));
    }
}
