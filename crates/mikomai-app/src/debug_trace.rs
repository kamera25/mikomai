//! Request-scoped, callback-only diagnostics. Nothing is persisted.

use crate::error::AppError;
tokio::task_local! { static LISTENER: Option<std::sync::Arc<dyn crate::chat::ChatListener>>; }

pub fn with_listener<T>(
    listener: Option<std::sync::Arc<dyn crate::chat::ChatListener>>,
    job: impl FnOnce() -> T,
) -> T {
    LISTENER.sync_scope(listener, job)
}

pub fn current_listener() -> Option<std::sync::Arc<dyn crate::chat::ChatListener>> {
    LISTENER.try_with(Clone::clone).ok().flatten()
}

pub async fn with_listener_async<F>(
    listener: Option<std::sync::Arc<dyn crate::chat::ChatListener>>,
    fut: F,
) -> F::Output
where
    F: std::future::Future,
{
    LISTENER.scope(listener, fut).await
}

pub fn emit(kind: &str, payload: serde_json::Value) {
    let _ = LISTENER.try_with(|listener| {
        if let Some(listener) = listener {
            let now = chrono::Utc::now();
            if let Ok(category) = crate::event_kind::TaskEventKind::from_wire(kind) {
                let tool_result = if category == crate::event_kind::TaskEventKind::ToolResponse {
                    match (
                        payload.get("tool").and_then(serde_json::Value::as_str),
                        payload.get("output").and_then(serde_json::Value::as_str),
                        payload.get("success").and_then(serde_json::Value::as_bool),
                    ) {
                        (Some(tool), Some(output), Some(succeeded)) => {
                            Some(crate::event_payload::ToolObservation {
                                tool: tool.to_owned(),
                                output: output.to_owned(),
                                succeeded,
                            })
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                let typed = crate::event_payload::TaskEventPayload::Diagnostic {
                    record: crate::event_payload::DiagnosticRecord {
                        timestamp: Some(now.to_rfc3339()),
                        kind: category,
                        data: payload.clone().into(),
                        tool_result,
                    },
                };
                if listener.emit_typed(crate::event_kind::TaskEventKind::Debug, typed) {
                    return;
                }
            }
            let record = serde_json::json!({"timestamp": now, "kind": kind, "payload": payload});
            listener.stream(&format!("__MIKOMAI_DEBUG__{record}"), false);
        }
    });
}

pub struct StreamingInference(pub std::sync::Arc<crate::MikomaiService>);
impl mikomai_core::port::StreamingInferencePort for StreamingInference {
    fn complete_streaming(
        &self,
        prompt: &str,
        callback: &mut dyn FnMut(&str, bool),
    ) -> mikomai_core::error::CoreResult<String> {
        let _lease = crate::scheduling::inference_lease(crate::scheduling::Priority::FinalAnswer)
            .map_err(AppError::into_core)?;
        emit(
            "llm_request",
            serde_json::json!({"backend":"llamacpp", "prompt":prompt}),
        );
        let result = mikomai_core::port::StreamingInferencePort::complete_streaming(
            self.0.llama.as_ref(),
            prompt,
            callback,
        );
        emit("llm_response", serde_json::json!({"result":result}));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collector(
        records: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    ) -> std::sync::Arc<dyn crate::chat::ChatListener> {
        std::sync::Arc::new(move |text: &str, done: bool| {
            assert!(!done);
            records.lock().unwrap().push(text.into());
        })
    }

    #[test]
    fn native_listener_scopes_restore_and_isolate_concurrent_requests() {
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let handles = (0..2).map(|request| {
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let outer = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
                let inner = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
                let payload = serde_json::json!({"request":request, "prompt":"日本語\n\"quoted\"\u{0000}text"});
                with_listener(Some(collector(outer.clone())), || {
                    barrier.wait();
                    emit("llm_request", payload.clone());
                    with_listener(Some(collector(inner.clone())), || emit("nested", payload.clone()));
                    std::thread::spawn(|| emit("other_thread", serde_json::json!({}))).join().unwrap();
                    emit("llm_response", payload.clone());
                });
                emit("after_request", payload.clone());
                let outer = outer.lock().unwrap();
                let inner = inner.lock().unwrap();
                assert_eq!(outer.len(), 2);
                assert_eq!(inner.len(), 1);
                for text in outer.iter().chain(inner.iter()) {
                    let record: serde_json::Value = serde_json::from_str(text.strip_prefix("__MIKOMAI_DEBUG__").unwrap()).unwrap();
                    assert_eq!(record["payload"], payload);
                    assert!(record["timestamp"].is_string());
                }
            })
        }).collect::<Vec<_>>();
        for handle in handles {
            handle.join().unwrap();
        }
    }

    #[test]
    fn records_are_valid_json_preserve_prompt_and_restore_nested_scope() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            let outer = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
            let inner = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
            let payload =
                serde_json::json!({"prompt":"日本語\n\"quoted\"\u{0000}text", "query":"VLAN"});
            with_listener(Some(collector(outer.clone())), || {
                emit("llm_request", payload.clone());
                with_listener(Some(collector(inner.clone())), || {
                    emit("agent_query", payload.clone());
                });
                emit("llm_response", serde_json::json!({"answer":"ok"}));
            });
            emit("after_request", payload.clone());
            let outer = outer.lock().unwrap();
            let inner = inner.lock().unwrap();
            assert_eq!(outer.len(), 2);
            assert_eq!(inner.len(), 1);
            let record: serde_json::Value =
                serde_json::from_str(outer[0].strip_prefix("__MIKOMAI_DEBUG__").unwrap()).unwrap();
            assert_eq!(record["payload"], payload);
            assert_eq!(record["kind"], "llm_request");
            assert!(record["timestamp"].is_string());
        })
    }

    #[test]
    fn embedding_fallback_emits_typed_diagnostic_without_stream_prefix() {
        struct RecordingListener {
            streamed: std::sync::Mutex<Vec<String>>,
            typed: std::sync::Mutex<
                Vec<(
                    crate::event_kind::TaskEventKind,
                    crate::event_payload::TaskEventPayload,
                )>,
            >,
        }
        impl crate::chat::ChatListener for RecordingListener {
            fn stream(&self, text: &str, _done: bool) {
                self.streamed.lock().unwrap().push(text.to_owned());
            }
            fn emit_typed(
                &self,
                kind: crate::event_kind::TaskEventKind,
                payload: crate::event_payload::TaskEventPayload,
            ) -> bool {
                self.typed.lock().unwrap().push((kind, payload));
                true
            }
        }
        let listener = std::sync::Arc::new(RecordingListener {
            streamed: std::sync::Mutex::new(Vec::new()),
            typed: std::sync::Mutex::new(Vec::new()),
        });
        let reason = "EmbeddingGemma 2 GGUF architecture 'gemma-embedding2' is not supported";
        with_listener(Some(listener.clone()), || {
            emit(
                "embedding_fallback",
                serde_json::json!({ "reason": reason }),
            );
        });
        assert!(listener.streamed.lock().unwrap().is_empty());
        let typed = listener.typed.lock().unwrap();
        assert_eq!(typed.len(), 1);
        assert_eq!(typed[0].0, crate::event_kind::TaskEventKind::Debug);
        match &typed[0].1 {
            crate::event_payload::TaskEventPayload::Diagnostic { record } => {
                assert_eq!(
                    record.kind,
                    crate::event_kind::TaskEventKind::EmbeddingFallback
                );
                let data: serde_json::Value = record.data.clone().into();
                assert_eq!(data["reason"], reason);
                assert!(record.timestamp.is_some());
            }
            other => panic!("expected Diagnostic payload, got {other:?}"),
        }
    }

    #[test]
    fn scope_cannot_leak_to_other_threads_or_after_return() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            let records = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
            with_listener(Some(collector(records.clone())), || {
                std::thread::spawn(|| emit("other_request", serde_json::json!({})))
                    .join()
                    .unwrap();
                emit("this_request", serde_json::json!({}));
            });
            emit("after_return", serde_json::json!({}));
            assert_eq!(records.lock().unwrap().len(), 1);
        })
    }
}
