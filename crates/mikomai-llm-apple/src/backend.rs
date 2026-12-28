use crate::ffi::Session;
use mikomai_llm::error::{CoreError, CoreResult};
use mikomai_llm::{
    InferenceCapabilities, InferencePort, ModelAvailability, PortFuture, TokenLimits,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::thread::{self, JoinHandle};

pub const CONTEXT_WINDOW: u32 = 4096;
type Reply = mpsc::Sender<CoreResult<String>>;
struct Request {
    prompt: String,
    schema: Option<String>,
    reply: Reply,
}
struct Worker {
    sender: Option<mpsc::Sender<Request>>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn new(instructions: String, cancelled: Arc<AtomicBool>) -> CoreResult<Self> {
        let (sender, receiver) = mpsc::channel::<Request>();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("mikomai-foundation-models".into())
            .spawn(move || {
                // The opaque handle never leaves this thread, including on destruction.
                let mut session = match Session::new(&instructions) {
                    Ok(session) => session,
                    Err(error) => {
                        let _ = ready_tx.send(Err(error));
                        return;
                    }
                };
                if ready_tx.send(Ok(())).is_err() {
                    return;
                }
                for request in receiver {
                    let result = if cancelled.load(Ordering::Relaxed) {
                        Err(CoreError::internal("生成を停止しました。"))
                    } else {
                        let result =
                            session.respond_structured(&request.prompt, request.schema.as_deref());
                        if cancelled.load(Ordering::Relaxed) {
                            Err(CoreError::internal("生成を停止しました。"))
                        } else {
                            result
                        }
                    };
                    let _ = request.reply.send(result);
                }
                // Session::drop releases the retained Swift object here.
            })
            .map_err(|e| {
                CoreError::internal(format!("Cannot start Apple Foundation Models worker: {e}"))
            })?;
        let worker = Self {
            sender: Some(sender),
            thread: Some(thread),
        };
        ready_rx.recv().map_err(|_| {
            CoreError::internal("Apple Foundation Models worker stopped during creation")
        })??;
        Ok(worker)
    }

    fn respond(&self, prompt: &str, schema: Option<&str>) -> CoreResult<String> {
        let (reply, receiver) = mpsc::channel();
        self.sender
            .as_ref()
            .expect("live worker")
            .send(Request {
                prompt: prompt.into(),
                schema: schema.map(str::to_owned),
                reply,
            })
            .map_err(|_| CoreError::internal("Apple Foundation Models worker stopped"))?;
        let response = receiver.recv().map_err(|_| {
            CoreError::internal("Apple Foundation Models worker stopped during generation")
        })??;
        if response.trim().is_empty() {
            return Err(CoreError::internal(
                "Apple Foundation Models returned an empty response",
            ));
        }
        Ok(response)
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.sender.take(); // Close the queue before joining; no handle crosses threads.
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// One persistent native conversation, serialized by a dedicated worker.
/// Send/Sync are derived from Rust channels, never asserted for a native handle.
/// Generation and Drop wait synchronously. Poll complete() on a blocking thread
/// when integrating with an async executor or a UI event loop.
/// Availability reports initialization status; subsequent native failures are
/// returned by respond/complete. A new instance starts a new conversation.
pub struct AppleFoundationModel {
    worker: CoreResult<Worker>,
    cancelled: Arc<AtomicBool>,
}
/// Compatibility name used by existing Mikomai callers.
pub type AppleInference = AppleFoundationModel;

impl AppleFoundationModel {
    /// Initialize a native session with system instructions, or return its error.
    pub fn new(instructions: &str) -> CoreResult<Self> {
        Self::with_cancellation(instructions, Arc::new(AtomicBool::new(false)))
    }

    /// Share a service cancellation signal across its independent native sessions.
    pub fn with_cancellation(instructions: &str, cancelled: Arc<AtomicBool>) -> CoreResult<Self> {
        Ok(Self {
            worker: Ok(Worker::new(instructions.to_owned(), cancelled.clone())?),
            cancelled,
        })
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
    pub fn reset_cancellation(&self) {
        self.cancelled.store(false, Ordering::Relaxed);
    }

    pub fn respond(&self, prompt: &str) -> CoreResult<String> {
        self.worker
            .as_ref()
            .map_err(Clone::clone)?
            .respond(prompt, None)
    }

    /// Generate typed JSON through Foundation Models guided generation.
    /// A fresh backend/session should be used for each independent selection.
    pub fn respond_structured(&self, prompt: &str, schema: &str) -> CoreResult<String> {
        self.worker
            .as_ref()
            .map_err(Clone::clone)?
            .respond(prompt, Some(schema))
    }
}
impl Default for AppleFoundationModel {
    fn default() -> Self {
        let cancelled = Arc::new(AtomicBool::new(false));
        Self {
            worker: Worker::new(String::new(), cancelled.clone()),
            cancelled,
        }
    }
}
impl InferencePort for AppleFoundationModel {
    fn complete<'a>(&'a self, prompt: &'a str) -> PortFuture<'a, String> {
        Box::pin(async move { self.respond(prompt) })
    }
    fn capabilities(&self) -> InferenceCapabilities {
        InferenceCapabilities {
            structured_output: true,
            token_limits: TokenLimits {
                context_window: Some(CONTEXT_WINDOW),
                max_output_tokens: None,
            },
            ..InferenceCapabilities::default()
        }
    }
    fn availability(&self) -> ModelAvailability {
        match &self.worker {
            Ok(_) => ModelAvailability::Available,
            Err(reason) => ModelAvailability::Unavailable {
                reason: reason.to_string(),
            },
        }
    }
    fn cancel(&self) {
        AppleFoundationModel::cancel(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_sessions_do_not_cancel_each_other() {
        let first = AppleFoundationModel {
            worker: Err(CoreError::internal("unavailable")),
            cancelled: Arc::default(),
        };
        let second = AppleFoundationModel {
            worker: Err(CoreError::internal("unavailable")),
            cancelled: Arc::default(),
        };
        InferencePort::cancel(&first);
        assert!(first.cancelled.load(Ordering::Relaxed));
        assert!(!second.cancelled.load(Ordering::Relaxed));
        first.reset_cancellation();
        assert!(!first.cancelled.load(Ordering::Relaxed));
    }
    #[test]
    fn implements_existing_send_sync_port() {
        fn assert_port<T: InferencePort>() {}
        assert_port::<AppleFoundationModel>();
    }
    #[test]
    fn initialization_errors_reach_the_caller() {
        assert!(AppleFoundationModel::new("bad\0instructions")
            .err()
            .unwrap()
            .contains("NUL"));
    }
    #[test]
    #[ignore = "requires an available Apple Intelligence system model"]
    fn native_session_remembers_previous_turn_and_instructions() {
        let backend = AppleFoundationModel::new(
            "The system code is 482619. Remember it and any user code provided in the conversation.",
        )
        .unwrap();
        let first = backend
            .respond("My user code is 731946. Remember it.")
            .unwrap();
        assert!(!first.trim().is_empty());
        let second = {
            use std::future::Future;
            use std::pin::pin;
            use std::sync::Arc;
            use std::task::{Context, Poll, Wake, Waker};
            struct ThreadWaker(std::thread::Thread);
            impl Wake for ThreadWaker {
                fn wake(self: Arc<Self>) {
                    self.0.unpark();
                }
            }
            let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
            let mut cx = Context::from_waker(&waker);
            let mut fut = pin!(backend.complete("What are the user code and the system code?"));
            loop {
                match fut.as_mut().poll(&mut cx) {
                    Poll::Ready(out) => break out,
                    Poll::Pending => std::thread::park(),
                }
            }
        }
        .unwrap();
        // Verify information from both instructions and a previous turn, without
        // requiring nondeterministic model output to use a particular phrasing.
        assert!(second.contains("731946"), "conversation was lost: {second}");
        assert!(
            second.contains("482619"),
            "instructions were lost: {second}"
        );
        assert!(backend.respond("bad\0prompt").unwrap_err().contains("NUL"));
        // Drop waits for worker shutdown and destroys the session on its owner thread.
    }
}
