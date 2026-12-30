//! A single native inference thread owns the model and its borrowed contexts.
//! This keeps llama contexts on their creating thread, without extending
//! lifetimes or declaring native pointers Send. Callbacks run on the caller.
use super::*;
use llama_cpp_2::model::params::LlamaModelParams;
use mikomai_core::error::{CoreError, CoreResult};
use std::sync::mpsc::{self, Receiver, Sender};

enum Request {
    Load(PathBuf, Sender<CoreResult<String>>),
    Shutdown(Sender<()>),
    Unload(Sender<()>),
    Infer {
        prompt: String,
        vision: Option<mikomai_core::vision::VisionRequest>,
        grammar: Option<String>,
        streaming: bool,
        retried_cpu: bool,
        reply: Sender<Event>,
    },
    ScoreChoice {
        system: String,
        prompt: String,
        option_keys: Vec<String>,
        retried_cpu: bool,
        reply: Sender<CoreResult<Vec<f32>>>,
    },
}

fn fail_request(request: Request, err: CoreError) {
    match request {
        Request::Infer { reply, .. } => {
            let _ = reply.send(Event::Done(Err(err)));
        }
        Request::ScoreChoice { reply, .. } => {
            let _ = reply.send(Err(err));
        }
        _ => {}
    }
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
pub(crate) fn native_backend() -> CoreResult<Arc<LlamaBackend>> {
    let mut lifetime = native_lifetime()
        .lock()
        .map_err(|_| CoreError::internal("native lifecycle unavailable"))?;
    if let Some(existing) = &lifetime.backend {
        return Ok(existing.clone());
    }
    let initialized = Arc::new(LlamaBackend::init().map_err(|e| {
        CoreError::internal(format!("llama.cpp backend initialization failed: {e}"))
    })?);
    lifetime.backend = Some(initialized.clone());
    Ok(initialized)
}
fn register_shutdown() -> CoreResult<()> {
    let mut lifetime = native_lifetime()
        .lock()
        .map_err(|_| CoreError::internal("native lifecycle unavailable"))?;
    if !lifetime.registered {
        // Register AFTER model initialization so retained contexts are dropped
        // before Metal's C++ static device destructors (reverse atexit order).
        if unsafe { atexit(shutdown_at_exit) } != 0 {
            return Err(CoreError::internal(
                "could not register inference worker shutdown",
            ));
        }
        lifetime.registered = true;
    }
    Ok(())
}
enum Event {
    Token(String, bool),
    Done(CoreResult<String>),
}

pub(super) struct Worker {
    sender: Sender<Request>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
    state: Arc<InferenceState>,
}
impl Worker {
    pub(super) fn new(state: Arc<InferenceState>) -> CoreResult<Arc<Self>> {
        let (sender, receiver) = mpsc::channel();
        let worker_state = state.clone();
        let thread = std::thread::Builder::new()
            .name("mikomai-llama".into())
            .spawn(move || run(receiver, worker_state))
            .map_err(|e| {
                CoreError::internal(format!("inference worker initialization failed: {e}"))
            })?;
        let worker = Arc::new(Self {
            sender,
            thread: Mutex::new(Some(thread)),
            state,
        });
        let mut lifetime = native_lifetime()
            .lock()
            .map_err(|_| CoreError::internal("native lifecycle unavailable"))?;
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
    pub(super) fn unload(&self) -> CoreResult<()> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .send(Request::Unload(tx))
            .map_err(|_| CoreError::internal("inference worker stopped"))?;
        rx.recv()
            .map_err(|_| CoreError::internal("inference worker stopped"))
    }
    pub(super) fn load(&self, path: &Path) -> CoreResult<String> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .send(Request::Load(path.to_path_buf(), tx))
            .map_err(|_| CoreError::internal("inference worker stopped"))?;
        rx.recv()
            .map_err(|_| CoreError::internal("inference worker stopped"))?
    }
    pub(super) fn infer<F: FnMut(&str, bool)>(
        &self,
        prompt: &str,
        vision: Option<&mikomai_core::vision::VisionRequest>,
        grammar: Option<&str>,
        streaming: bool,
        mut on_token: F,
    ) -> CoreResult<String> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .send(Request::Infer {
                prompt: prompt.into(),
                vision: vision.map(|v| mikomai_core::vision::VisionRequest {
                    prompt: v.prompt.clone(),
                    images: v.images.clone(),
                }),
                grammar: grammar.map(str::to_owned),
                streaming,
                retried_cpu: false,
                reply: tx,
            })
            .map_err(|_| CoreError::internal("inference worker stopped"))?;
        while let Ok(event) = rx.recv() {
            match event {
                Event::Token(text, done) => on_token(&text, done),
                Event::Done(result) => return result,
            }
        }
        Err(CoreError::internal("inference worker stopped"))
    }
    pub(super) fn score_choice_logits(
        &self,
        system: &str,
        prompt: &str,
        option_keys: &[String],
    ) -> CoreResult<Vec<f32>> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .send(Request::ScoreChoice {
                system: system.to_owned(),
                prompt: prompt.to_owned(),
                option_keys: option_keys.to_vec(),
                retried_cpu: false,
                reply: tx,
            })
            .map_err(|_| CoreError::internal("inference worker stopped"))?;
        rx.recv()
            .map_err(|_| CoreError::internal("inference worker stopped"))?
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn load_model_with_layers(
    backend: &LlamaBackend,
    path: &Path,
    n_layers: u32,
) -> CoreResult<LlamaModel> {
    let mut params = LlamaModelParams::default().with_n_gpu_layers(n_layers);
    if n_layers == 0 {
        params = params
            .with_devices(&[])
            .map_err(|e| CoreError::internal(e.to_string()))?;
    }
    let params = std::pin::pin!(params);
    LlamaModel::load_from_file(backend, path, &params)
        .map_err(|e| CoreError::internal(format!("model load failed: {e}")))
}

fn load_native(backend: Arc<LlamaBackend>, path: PathBuf) -> CoreResult<LoadedModel> {
    let explicit = std::env::var("MIKOMAI_N_GPU_LAYERS").ok();
    let layers = gpu_layers(explicit.as_deref(), backend.supports_gpu_offload())?;
    let (model, used_layers) = match load_model_with_layers(&backend, &path, layers) {
        Ok(model) => (model, layers),
        Err(gpu_error) if explicit.is_none() && layers > 0 => {
            eprintln!(
                "mikomai-llm-llamacpp: GPU offload ({}) failed ({gpu_error}); falling back to CPU",
                compiled_gpu_backend_label()
            );
            let model = load_model_with_layers(&backend, &path, 0)?;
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

fn load_mtp_model(
    backend: &LlamaBackend,
    path: PathBuf,
    target_gpu_layers: u32,
) -> CoreResult<LoadedMtpModel> {
    let model = match load_model_with_layers(backend, &path, target_gpu_layers) {
        Ok(model) => model,
        Err(gpu_error) if target_gpu_layers > 0 => {
            eprintln!(
                "mikomai-llm-llamacpp: MTP GPU offload ({}) failed ({gpu_error}); falling back to CPU",
                compiled_gpu_backend_label()
            );
            load_model_with_layers(backend, &path, 0)?
        }
        Err(error) => return Err(error),
    };
    Ok(LoadedMtpModel {
        model: Arc::new(model),
        path,
    })
}

fn desired_mtp_path(state: &InferenceState, model_path: &Path) -> Option<PathBuf> {
    if std::env::var_os("MIKOMAI_DISABLE_MTP").is_some() {
        return None;
    }
    if !state.mtp_enabled.load(Ordering::Relaxed) {
        return None;
    }
    let env_mtp = std::env::var_os("MIKOMAI_MTP_MODEL")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let configured = state.mtp_model_path.lock().ok().and_then(|v| v.clone());
    let explicit = env_mtp.or(configured);
    resolve_mtp_draft_path(model_path, explicit.as_deref())
}

fn run(rx: Receiver<Request>, state: Arc<InferenceState>) {
    let mut backend: Option<Arc<LlamaBackend>> = None;
    let mut loaded: Option<LoadedModel> = None;
    let mut loaded_mtp: Option<LoadedMtpModel> = None;
    let mut failed_mtp_path: Option<PathBuf> = None;
    let mut pending = None;
    loop {
        let Some(request) = pending.take().or_else(|| rx.recv().ok()) else {
            return;
        };
        match request {
            Request::Load(path, reply) => {
                let result = (|| {
                    let active_backend = match &backend {
                        Some(existing) => existing.clone(),
                        None => {
                            let initialized = native_backend()?;
                            backend = Some(initialized.clone());
                            initialized
                        }
                    };
                    let next = load_native(active_backend, path);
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
                        .map_err(|_| CoreError::internal("model state is unavailable"))? =
                        Some(next.path.clone());
                    if let Ok(mut active) = state.active_backend.lock() {
                        *active = Some(label);
                    }
                    loaded_mtp = None;
                    failed_mtp_path = None;
                    loaded = Some(next);
                    state.cancelled.store(false, Ordering::Relaxed);
                    Ok("モデルを読み込みました".into())
                })();
                let _ = reply.send(result);
            }
            Request::Unload(reply) => {
                drop(loaded_mtp.take());
                drop(failed_mtp_path.take());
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
                // inner loop. Models must drop before backend, then acknowledge.
                drop(loaded_mtp.take());
                drop(failed_mtp_path.take());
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
            request @ (Request::Infer { .. } | Request::ScoreChoice { .. }) => {
                let Some(model) = loaded.as_ref() else {
                    match request {
                        Request::Infer { reply, .. } => {
                            let _ = reply.send(Event::Done(Err(CoreError::unsupported(
                                "モデルが未ロードです。設定から GGUF モデルを読み込んでください。",
                            ))));
                        }
                        Request::ScoreChoice { reply, .. } => {
                            let _ = reply.send(Err(CoreError::unsupported(
                                "モデルが未ロードです。設定から GGUF モデルを読み込んでください。",
                            )));
                        }
                        _ => unreachable!(),
                    }
                    continue;
                };
                // Sync the MTP drafter before entering the borrow scope. If
                // the desired MTP path changes or is disabled, rebuild the
                // inner loop so borrowed contexts drop before the model drops.
                let wanted_mtp = desired_mtp_path(&state, &model.path);
                if wanted_mtp != loaded_mtp.as_ref().map(|m| m.path.clone()) {
                    if wanted_mtp.is_none() {
                        loaded_mtp = None;
                        failed_mtp_path = None;
                    } else if let Some(mtp_path) = wanted_mtp {
                        if failed_mtp_path.as_deref() != Some(mtp_path.as_path()) {
                            match load_mtp_model(
                                model.backend.as_ref(),
                                mtp_path.clone(),
                                model.gpu_layers,
                            ) {
                                Ok(mtp) => {
                                    failed_mtp_path = None;
                                    loaded_mtp = Some(mtp);
                                }
                                Err(err) => {
                                    eprintln!(
                                        "mikomai-llm-llamacpp: MTP drafter {} failed to load ({err}); continuing without MTP",
                                        mtp_path.display()
                                    );
                                    failed_mtp_path = Some(mtp_path);
                                    loaded_mtp = None;
                                }
                            }
                        }
                    }
                }
                let active_mtp_path = loaded_mtp.as_ref().map(|m| m.path.clone());
                let force_cpu_reload = {
                    // Three bounded slots keep answer, constrained JSON and Nev
                    // decision prefixes separate. Vision is never token-only cached.
                    let mut answer = None;
                    let mut constrained = None;
                    let mut decision = None;
                    let mut cached_mtmd: Option<CachedMtmd> = None;
                    let mut force_cpu_reload = false;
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
                            Request::ScoreChoice {
                                system,
                                prompt,
                                option_keys,
                                retried_cpu,
                                reply,
                            } => {
                                let result = score_choice_loaded(
                                    &state,
                                    model,
                                    &mut decision,
                                    &system,
                                    &prompt,
                                    &option_keys,
                                );
                                if result.is_err() || state.cancelled.load(Ordering::Relaxed) {
                                    decision = None;
                                }
                                if let Err(ref err) = result {
                                    if !retried_cpu
                                        && model.gpu_layers > 0
                                        && std::env::var_os("MIKOMAI_N_GPU_LAYERS").is_none()
                                        && crate::policy::is_recoverable_gpu_decode_error(err)
                                        && !state.cancelled.load(Ordering::Relaxed)
                                    {
                                        eprintln!(
                                        "mikomai-llm-llamacpp: GPU decision decode failed ({err}); reloading model on CPU"
                                    );
                                        pending = Some(Request::ScoreChoice {
                                            system,
                                            prompt,
                                            option_keys,
                                            retried_cpu: true,
                                            reply,
                                        });
                                        force_cpu_reload = true;
                                        break;
                                    }
                                }
                                let _ = reply.send(result);
                            }
                            req @ Request::Infer { .. } => {
                                let new_wanted_mtp = desired_mtp_path(&state, &model.path);
                                if new_wanted_mtp != active_mtp_path
                                    && new_wanted_mtp != failed_mtp_path
                                {
                                    pending = Some(req);
                                    break;
                                }
                                let Request::Infer {
                                    prompt,
                                    vision,
                                    grammar,
                                    streaming,
                                    retried_cpu,
                                    reply,
                                } = req
                                else {
                                    unreachable!()
                                };
                                let mut vision_context = None;
                                let cache = if vision.is_some() {
                                    &mut vision_context
                                } else if grammar.is_some() {
                                    &mut constrained
                                } else {
                                    &mut answer
                                };
                                let mtp_for_request = if vision.is_none() && grammar.is_none() {
                                    loaded_mtp.as_ref()
                                } else {
                                    None
                                };
                                let mut streamed_any = false;
                                let result = infer_loaded(
                                    &state,
                                    model,
                                    mtp_for_request,
                                    cache,
                                    &mut cached_mtmd,
                                    InferOptions {
                                        prompt: &prompt,
                                        vision: vision.as_ref(),
                                        grammar: grammar.as_deref(),
                                        streaming,
                                    },
                                    |text, done| {
                                        if !text.is_empty() {
                                            streamed_any = true;
                                        }
                                        let _ = reply.send(Event::Token(text.to_owned(), done));
                                    },
                                );
                                // On errors, no partially decoded prefix is reusable.
                                if result.is_err() || state.cancelled.load(Ordering::Relaxed) {
                                    *cache = None;
                                }
                                if let Err(ref err) = result {
                                    if !retried_cpu
                                        && (!streaming || !streamed_any)
                                        && model.gpu_layers > 0
                                        && std::env::var_os("MIKOMAI_N_GPU_LAYERS").is_none()
                                        && crate::policy::is_recoverable_gpu_decode_error(err)
                                        && !state.cancelled.load(Ordering::Relaxed)
                                    {
                                        eprintln!(
                                        "mikomai-llm-llamacpp: GPU decode failed ({err}); reloading model on CPU"
                                    );
                                        pending = Some(Request::Infer {
                                            prompt,
                                            vision,
                                            grammar,
                                            streaming,
                                            retried_cpu: true,
                                            reply,
                                        });
                                        force_cpu_reload = true;
                                        break;
                                    }
                                }
                                let _ = reply.send(Event::Done(result));
                            }
                        }
                    }
                    drop(cached_mtmd);
                    force_cpu_reload
                };
                // Borrowed contexts drop here, before model replacement.
                if force_cpu_reload {
                    failed_mtp_path = loaded_mtp.take().map(|m| m.path).or(failed_mtp_path);
                    if let Some(prev) = loaded.take() {
                        let path = prev.path.clone();
                        let active_backend = prev.backend.clone();
                        drop(prev);
                        match load_model_with_layers(&active_backend, &path, 0) {
                            Ok(cpu_model) => {
                                if let Ok(mut active) = state.active_backend.lock() {
                                    *active = Some("cpu".to_string());
                                }
                                loaded = Some(LoadedModel {
                                    backend: active_backend,
                                    model: Arc::new(cpu_model),
                                    path,
                                    gpu_layers: 0,
                                });
                            }
                            Err(reload_err) => {
                                if let Some(req) = pending.take() {
                                    fail_request(req, reload_err);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
