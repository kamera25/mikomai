//! Request-scoped, callback-only diagnostics. Nothing is persisted.
use crate::MikomaiStreamCallback;
use std::cell::Cell;
use std::ffi::CString;

tokio::task_local! { static LISTENER: Option<std::sync::Arc<dyn crate::chat::ChatListener>>; }

pub(crate) fn with_listener<T>(
    listener: Option<std::sync::Arc<dyn crate::chat::ChatListener>>,
    job: impl FnOnce() -> T,
) -> T {
    LISTENER.sync_scope(listener, job)
}

type Sink = (MikomaiStreamCallback, usize);
thread_local! { static SINK: Cell<Option<Sink>> = const { Cell::new(None) }; }
pub struct Scope(Option<Sink>);
impl Scope {
    pub fn enter(callback: Option<MikomaiStreamCallback>, context: *mut std::ffi::c_void) -> Self {
        Self(SINK.with(|sink| sink.replace(callback.map(|cb| (cb, context as usize)))))
    }
}
impl Drop for Scope {
    fn drop(&mut self) {
        SINK.with(|sink| sink.set(self.0));
    }
}
pub fn emit(kind: &str, payload: serde_json::Value) {
    if LISTENER.try_with(|listener| {
        if let Some(listener) = listener {
            let record = serde_json::json!({"timestamp": chrono::Utc::now(), "kind": kind, "payload": payload});
            listener.stream(&format!("__MIKOMAI_DEBUG__{record}"), false);
        }
    }).is_ok() {
        return;
    }
    SINK.with(|sink| {
        if let Some((callback, context)) = sink.get() {
            let record = serde_json::json!({"timestamp": chrono::Utc::now(), "kind": kind, "payload": payload});
            if let Ok(text) = CString::new(format!("__MIKOMAI_DEBUG__{}", record)) {
                unsafe { callback(text.as_ptr(), 0, context as *mut std::ffi::c_void); }
            }
        }
    });
}

pub struct StreamingInference;
impl mikomai_core::port::StreamingInferencePort for StreamingInference {
    fn complete_streaming(
        &self,
        prompt: &str,
        callback: &mut dyn FnMut(&str, bool),
    ) -> Result<String, String> {
        let _lease = crate::scheduling::inference_lease(crate::scheduling::Priority::FinalAnswer)?;
        emit(
            "llm_request",
            serde_json::json!({"backend":"llamacpp", "prompt":prompt}),
        );
        let result = mikomai_core::port::StreamingInferencePort::complete_streaming(
            &crate::shared_service().llama,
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
    use std::ffi::CStr;

    #[test]
    fn native_listener_scopes_restore_and_isolate_concurrent_requests() {
        fn collector(
            records: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
        ) -> std::sync::Arc<dyn crate::chat::ChatListener> {
            std::sync::Arc::new(move |text: &str, done: bool| {
                assert!(!done);
                records.lock().unwrap().push(text.into());
            })
        }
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

    unsafe extern "C" fn capture(
        text: *const std::ffi::c_char,
        done: i32,
        context: *mut std::ffi::c_void,
    ) {
        assert_eq!(done, 0);
        let records = &mut *(context as *mut Vec<String>);
        records.push(CStr::from_ptr(text).to_str().unwrap().to_owned());
    }

    #[test]
    fn records_are_valid_json_preserve_prompt_and_restore_nested_scope() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            let mut outer = Vec::<String>::new();
            let mut inner = Vec::<String>::new();
            let payload =
                serde_json::json!({"prompt":"日本語\n\"quoted\"\u{0000}text", "query":"VLAN"});
            {
                let _scope = Scope::enter(Some(capture), &mut outer as *mut _ as *mut _);
                emit("llm_request", payload.clone());
                {
                    let _nested = Scope::enter(Some(capture), &mut inner as *mut _ as *mut _);
                    emit("agent_query", payload.clone());
                }
                emit("llm_response", serde_json::json!({"answer":"ok"}));
            }
            emit("after_request", payload.clone());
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
    fn scope_cannot_leak_to_other_threads_or_after_return() {
        let test_engine = crate::api::test_engine();
        test_engine.with_scope(|| {
            let mut records = Vec::<String>::new();
            {
                let _scope = Scope::enter(Some(capture), &mut records as *mut _ as *mut _);
                std::thread::spawn(|| emit("other_request", serde_json::json!({})))
                    .join()
                    .unwrap();
                emit("this_request", serde_json::json!({}));
            }
            emit("after_return", serde_json::json!({}));
            assert_eq!(records.len(), 1);
        })
    }
}
