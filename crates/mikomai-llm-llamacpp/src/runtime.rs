//! A single native inference thread owns the model and its borrowed contexts.
//! This keeps llama contexts on their creating thread, without extending
//! lifetimes or declaring native pointers Send. Callbacks run on the caller.
use super::*;
use std::sync::mpsc::{self, Receiver, Sender};

enum Request {
    Load(PathBuf, Sender<Result<String, String>>),
    Shutdown(Sender<()>),
    Unload(Sender<()>),
    Infer {
        prompt: String,
        vision: Option<mikomai_core::vision::VisionRequest>,
        grammar: Option<String>,
        reply: Sender<Event>,
    },
}

// llama.cpp permits exactly one native backend initialization per process.
// This registry owns only that library lifetime and weak shutdown handles, never
// a model, inference configuration, cancellation flag or prompt/cache state.
#[derive(Default)]
struct NativeLifetime {
    backend: Option<Arc<LlamaBackend>>,
    workers: Vec<std::sync::Weak<Worker>>,
    registered: bool,
}
fn native_lifetime() -> &'static Mutex<NativeLifetime> {
    static LIFETIME: OnceLock<Mutex<NativeLifetime>> = OnceLock::new();
    LIFETIME.get_or_init(Default::default)
}
extern "C" {
    fn atexit(callback: extern "C" fn()) -> std::ffi::c_int;
}
extern "C" fn shutdown_at_exit() {
    let workers = native_lifetime()
        .lock()
        .map(|lifetime| {
            lifetime
                .workers
                .iter()
                .filter_map(std::sync::Weak::upgrade)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    for worker in workers {
        worker.shutdown();
    }
    if let Ok(mut lifetime) = native_lifetime().lock() {
        lifetime.backend.take();
    }
}
fn native_backend() -> Result<Arc<LlamaBackend>, String> {
    let mut lifetime = native_lifetime()
        .lock()
        .map_err(|_| "native lifecycle unavailable")?;
    if lifetime.backend.is_none() {
        lifetime.backend =
            Some(Arc::new(LlamaBackend::init().map_err(|e| {
                format!("llama.cpp backend initialization failed: {e}")
            })?));
    }
    Ok(lifetime.backend.as_ref().unwrap().clone())
}
fn register_shutdown() -> Result<(), String> {
    let mut lifetime = native_lifetime()
        .lock()
        .map_err(|_| "native lifecycle unavailable")?;
    if !lifetime.registered {
        // Register AFTER model initialization so retained contexts are dropped
        // before Metal's C++ static device destructors (reverse atexit order).
        if unsafe { atexit(shutdown_at_exit) } != 0 {
            return Err("could not register inference worker shutdown".into());
        }
        lifetime.registered = true;
    }
    Ok(())
}
enum Event {
    Token(String, bool),
    Done(Result<String, String>),
}

pub(super) struct Worker {
    sender: Sender<Request>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
    state: Arc<InferenceState>,
}
impl Worker {
    pub(super) fn new(state: Arc<InferenceState>) -> Result<Arc<Self>, String> {
        let (sender, receiver) = mpsc::channel();
        let worker_state = state.clone();
        let thread = std::thread::Builder::new()
            .name("mikomai-llama".into())
            .spawn(move || run(receiver, worker_state))
            .map_err(|e| format!("inference worker initialization failed: {e}"))?;
        let worker = Arc::new(Self {
            sender,
            thread: Mutex::new(Some(thread)),
            state,
        });
        let mut lifetime = native_lifetime()
            .lock()
            .map_err(|_| "native lifecycle unavailable")?;
        lifetime.workers.retain(|worker| worker.strong_count() > 0);
        lifetime.workers.push(Arc::downgrade(&worker));
        Ok(worker)
    }
    fn shutdown(&self) {
        if let Ok(mut thread) = self.thread.lock() {
            if let Some(thread) = thread.take() {
                self.state.cancelled.store(true, Ordering::Relaxed);
                let (tx, rx) = mpsc::channel();
                if self.sender.send(Request::Shutdown(tx)).is_ok() {
                    let _ = rx.recv();
                }
                let _ = thread.join();
            }
        }
    }
    pub(super) fn unload(&self) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .send(Request::Unload(tx))
            .map_err(|_| "inference worker stopped")?;
        rx.recv()
            .map_err(|_| "inference worker stopped".to_string())
    }
    pub(super) fn load(&self, path: &Path) -> Result<String, String> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .send(Request::Load(path.to_path_buf(), tx))
            .map_err(|_| "inference worker stopped")?;
        rx.recv().map_err(|_| "inference worker stopped")?
    }
    pub(super) fn infer<F: FnMut(&str, bool)>(
        &self,
        prompt: &str,
        vision: Option<&mikomai_core::vision::VisionRequest>,
        grammar: Option<&str>,
        mut on_token: F,
    ) -> Result<String, String> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .send(Request::Infer {
                prompt: prompt.into(),
                vision: vision.map(|v| mikomai_core::vision::VisionRequest {
                    prompt: v.prompt.clone(),
                    images: v.images.clone(),
                }),
                grammar: grammar.map(str::to_owned),
                reply: tx,
            })
            .map_err(|_| "inference worker stopped")?;
        while let Ok(event) = rx.recv() {
            match event {
                Event::Token(text, done) => on_token(&text, done),
                Event::Done(result) => return result,
            }
        }
        Err("inference worker stopped".into())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn load_native(backend: Arc<LlamaBackend>, path: PathBuf) -> Result<LoadedModel, String> {
    let explicit = std::env::var("MIKOMAI_N_GPU_LAYERS").ok();
    let layers = gpu_layers(explicit.as_deref(), backend.supports_gpu_offload())?;
    let try_load = |n_layers: u32| -> Result<LlamaModel, String> {
        let mut params = LlamaModelParams::default().with_n_gpu_layers(n_layers);
        if n_layers == 0 {
            params = params.with_devices(&[]).map_err(|e| e.to_string())?;
        }
        let params = std::pin::pin!(params);
        LlamaModel::load_from_file(&backend, &path, &params)
            .map_err(|e| format!("model load failed: {e}"))
    };
    let (model, used_layers) = match try_load(layers) {
        Ok(model) => (model, layers),
        Err(gpu_error) if explicit.is_none() && layers > 0 => {
            eprintln!(
                "mikomai-llm-llamacpp: GPU offload ({}) failed ({gpu_error}); falling back to CPU",
                compiled_gpu_backend_label()
            );
            let model = try_load(0)?;
            (model, 0)
        }
        Err(error) => return Err(error),
    };
    Ok(LoadedModel {
        backend,
        model: Arc::new(model),
        path,
        gpu_layers: used_layers,
    })
}

fn run(rx: Receiver<Request>, state: Arc<InferenceState>) {
    let mut backend = None;
    let mut loaded = None;
    let mut pending = None;
    loop {
        let Some(request) = pending.take().or_else(|| rx.recv().ok()) else {
            return;
        };
        match request {
            Request::Load(path, reply) => {
                let result = (|| {
                    if backend.is_none() {
                        backend = Some(native_backend()?);
                    }
                    let next = load_native(backend.as_ref().unwrap().clone(), path);
                    register_shutdown()?;
                    let next = next?;
                    let label = if next.gpu_layers > 0 {
                        compiled_gpu_backend_label().to_string()
                    } else {
                        "cpu".to_string()
                    };
                    *state
                        .model_path
                        .lock()
                        .map_err(|_| "model state is unavailable")? = Some(next.path.clone());
                    if let Ok(mut active) = state.active_backend.lock() {
                        *active = Some(label);
                    }
                    loaded = Some(next);
                    state.cancelled.store(false, Ordering::Relaxed);
                    Ok("モデルを読み込みました".into())
                })();
                let _ = reply.send(result);
            }
            Request::Unload(reply) => {
                drop(loaded.take());
                if let Ok(mut path) = state.model_path.lock() {
                    *path = None;
                }
                if let Ok(mut active) = state.active_backend.lock() {
                    *active = None;
                }
                let _ = reply.send(());
            }
            Request::Shutdown(reply) => {
                // All borrowed contexts have already dropped on leaving the
                // inner loop. Model must drop before backend, then acknowledge.
                drop(loaded.take());
                drop(backend.take());
                if let Ok(mut path) = state.model_path.lock() {
                    *path = None;
                }
                if let Ok(mut active) = state.active_backend.lock() {
                    *active = None;
                }
                let _ = reply.send(());
                return;
            }
            request @ Request::Infer { .. } => {
                let Some(model) = loaded.as_ref() else {
                    if let Request::Infer { reply, .. } = request {
                        let _ = reply.send(Event::Done(Err(
                            "モデルが未ロードです。設定から GGUF モデルを読み込んでください。"
                                .into(),
                        )));
                    }
                    continue;
                };
                // Two bounded slots keep answer and constrained agent prefixes
                // separate. Vision is never token-only cached.
                let mut answer = None;
                let mut constrained = None;
                let mut next = Some(request);
                loop {
                    let Some(request) = next.take().or_else(|| rx.recv().ok()) else {
                        return;
                    };
                    match request {
                        control @ (Request::Load(..)
                        | Request::Unload(..)
                        | Request::Shutdown(..)) => {
                            pending = Some(control);
                            break;
                        }
                        Request::Infer {
                            prompt,
                            vision,
                            grammar,
                            reply,
                        } => {
                            let mut vision_context = None;
                            let cache = if vision.is_some() {
                                &mut vision_context
                            } else if grammar.is_some() {
                                &mut constrained
                            } else {
                                &mut answer
                            };
                            let result = infer_loaded(
                                &state,
                                model,
                                cache,
                                &prompt,
                                vision.as_ref(),
                                grammar.as_deref(),
                                |text, done| {
                                    let _ = reply.send(Event::Token(text.to_owned(), done));
                                },
                            );
                            // On errors, no partially decoded prefix is reusable.
                            if result.is_err() || state.cancelled.load(Ordering::Relaxed) {
                                *cache = None;
                            }
                            let _ = reply.send(Event::Done(result));
                        }
                    }
                }
                // Borrowed contexts drop here, before model replacement.
            }
        }
    }
}
