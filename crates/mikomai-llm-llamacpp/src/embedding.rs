//! Lazy GGUF EmbeddingGemma 2 embedding adapter backed by `llama.cpp`.
//!
//! By default the model is automatically downloaded from Hugging Face
//! (`ggml-org/embeddinggemma-2-GGUF`) into the OS cache directory on first use.
//! Set `MIKOMAI_EMBEDDING_GGUF_PATH` to use an explicit local GGUF file,
//! `MIKOMAI_EMBEDDING_VARIANT=bf16` to select the unquantized BF16 model, or
//! `MIKOMAI_EMBEDDING_DISABLE=1` to disable vector embeddings and use SQLite FTS5 only.

use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use mikomai_core::error::{CoreError, CoreResult};
use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const MODEL_ID: &str = "ggml-org/embeddinggemma-2-GGUF";
pub const DEFAULT_MODEL_FILE: &str = "embeddinggemma-2-Q8_0.gguf";
pub const BF16_MODEL_FILE: &str = "embeddinggemma-2-BF16.gguf";
pub const EMBEDDING_DIMENSION: usize = 768;

const DEFAULT_MAX_TOKENS: u32 = 2048;
const EMBED_CACHE_CAPACITY: usize = 64;

#[derive(Default)]
struct EmbedderState {
    runtime: Option<LoadedEmbedder>,
    unavailable_reason: Option<String>,
    cache: HashMap<String, Vec<f32>>,
    cache_order: VecDeque<String>,
}

struct LoadedEmbedder {
    _backend: Arc<LlamaBackend>,
    model: LlamaModel,
    n_ctx: u32,
    n_threads: i32,
}

/// Thread-safe lazy GGUF embedder implementing [`mikomai_llm::TextEmbedder`].
#[derive(Clone, Default)]
pub struct EmbeddingGemma2Gguf {
    state: Arc<Mutex<EmbedderState>>,
}

impl EmbeddingGemma2Gguf {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cache_dir() -> PathBuf {
        if let Some(path) = std::env::var_os("MIKOMAI_EMBEDDING_CACHE_DIR") {
            return PathBuf::from(path);
        }
        #[cfg(target_os = "macos")]
        {
            let home = std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            home.join("Library/Application Support/Mikomai/models/embeddinggemma-2")
        }
        #[cfg(target_os = "windows")]
        {
            let base = std::env::var_os("LOCALAPPDATA")
                .or_else(|| std::env::var_os("APPDATA"))
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from)
                .unwrap_or_else(std::env::temp_dir);
            base.join("Mikomai/models/embeddinggemma-2")
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            std::env::var_os("XDG_CACHE_HOME")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
                .unwrap_or_else(std::env::temp_dir)
                .join("mikomai/embeddinggemma-2")
        }
    }

    pub fn model_filename() -> &'static str {
        match std::env::var("MIKOMAI_EMBEDDING_VARIANT")
            .ok()
            .map(|v| v.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("bf16" | "full" | "f16") => BF16_MODEL_FILE,
            _ => DEFAULT_MODEL_FILE,
        }
    }

    pub fn is_disabled() -> bool {
        matches!(
            std::env::var("MIKOMAI_EMBEDDING_DISABLE")
                .ok()
                .map(|v| v.trim().to_ascii_lowercase())
                .as_deref(),
            Some("1" | "true" | "yes" | "on")
        )
    }

    fn resolve_model_path() -> CoreResult<PathBuf> {
        if let Some(explicit) = std::env::var_os("MIKOMAI_EMBEDDING_GGUF_PATH") {
            let path = PathBuf::from(explicit);
            if !path.is_file() {
                return Err(CoreError::not_found(format!(
                    "MIKOMAI_EMBEDDING_GGUF_PATH does not exist: {}",
                    path.display()
                )));
            }
            return Ok(path);
        }

        let cache = Self::cache_dir();
        std::fs::create_dir_all(&cache).map_err(|e| {
            CoreError::internal(format!(
                "could not create EmbeddingGemma 2 cache {}: {e}",
                cache.display()
            ))
        })?;
        let filename = Self::model_filename();
        let direct_path = cache.join(filename);
        if direct_path.is_file() {
            return Ok(direct_path);
        }
        // Reuse models already downloaded by older hf-hub cache layouts.
        let hf_snapshots = cache
            .join(format!("models--{}", MODEL_ID.replace('/', "--")))
            .join("snapshots");
        if let Ok(entries) = std::fs::read_dir(&hf_snapshots) {
            for entry in entries.flatten() {
                let candidate = entry.path().join(filename);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
        let url = format!("https://huggingface.co/{MODEL_ID}/resolve/main/{filename}");
        let mut request = ureq::get(&url);
        if let Ok(token) = std::env::var("HF_TOKEN")
            .or_else(|_| std::env::var("HUGGING_FACE_HUB_TOKEN"))
            .map(|t| t.trim().to_owned())
        {
            if !token.is_empty() {
                request = request.header("Authorization", &format!("Bearer {token}"));
            }
        }
        let mut response = request.call().map_err(|e| {
            CoreError::internal(format!("could not download {MODEL_ID}/{filename}: {e}"))
        })?;
        let tmp_path = cache.join(format!(".{filename}.{}.tmp", std::process::id()));
        let mut file = std::fs::File::create(&tmp_path).map_err(|e| {
            CoreError::internal(format!(
                "could not create temp file {}: {e}",
                tmp_path.display()
            ))
        })?;
        if let Err(e) = std::io::copy(&mut response.body_mut().as_reader(), &mut file) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(CoreError::internal(format!(
                "could not save {MODEL_ID}/{filename}: {e}"
            )));
        }
        drop(file);
        std::fs::rename(&tmp_path, &direct_path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp_path);
            CoreError::internal(format!(
                "could not move downloaded model to {}: {e}",
                direct_path.display()
            ))
        })?;
        Ok(direct_path)
    }
}

fn embedding_threads() -> i32 {
    if let Some(n) = std::env::var("MIKOMAI_EMBEDDING_THREADS")
        .ok()
        .and_then(|v| v.trim().parse::<i32>().ok())
        .filter(|n| *n > 0 && *n <= 64)
    {
        return n;
    }
    std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 8) as i32)
        .unwrap_or(4)
}

fn embedding_n_gpu_layers(backend: &LlamaBackend) -> u32 {
    if let Some(n) = std::env::var("MIKOMAI_EMBEDDING_GPU_LAYERS")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
    {
        return n;
    }
    match std::env::var("MIKOMAI_EMBEDDING_DEVICE")
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("cpu" | "prefer_cpu") => 0,
        _ => crate::policy::gpu_layers(None, backend.supports_gpu_offload()).unwrap_or(0),
    }
}

fn read_gguf_string<R: std::io::Read>(reader: &mut R) -> Option<String> {
    let mut len_buf = [0u8; 8];
    reader.read_exact(&mut len_buf).ok()?;
    let len = u64::from_le_bytes(len_buf);
    if len > 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; len as usize];
    reader.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

fn skip_gguf_bytes<R: std::io::Read>(reader: &mut R, n: u64) -> Option<()> {
    let mut limited = std::io::Read::take(reader, n);
    let copied = std::io::copy(&mut limited, &mut std::io::sink()).ok()?;
    (copied == n).then_some(())
}

fn skip_gguf_value<R: std::io::Read>(reader: &mut R, value_type: u32) -> Option<()> {
    match value_type {
        0 | 1 | 7 => skip_gguf_bytes(reader, 1),   // u8, i8, bool
        2 | 3 => skip_gguf_bytes(reader, 2),       // u16, i16
        4 | 5 | 6 => skip_gguf_bytes(reader, 4),   // u32, i32, f32
        10 | 11 | 12 => skip_gguf_bytes(reader, 8), // u64, i64, f64
        8 => {
            read_gguf_string(reader)?;
            Some(())
        }
        9 => {
            // Array: element_type (u32), count (u64), elements...
            let mut hdr = [0u8; 12];
            reader.read_exact(&mut hdr).ok()?;
            let elem_type = u32::from_le_bytes(hdr[0..4].try_into().ok()?);
            let count = u64::from_le_bytes(hdr[4..12].try_into().ok()?);
            if count > 1_000_000 {
                return None;
            }
            for _ in 0..count {
                skip_gguf_value(reader, elem_type)?;
            }
            Some(())
        }
        _ => None,
    }
}

/// Reads `general.architecture` from a GGUF v2/v3 header in pure Rust so we can
/// reject architectures unsupported by the bundled `llama.cpp` before calling
/// C++ code that throws an uncaught exception across the FFI boundary.
fn read_gguf_architecture(path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut reader = std::io::BufReader::new(file);
    let mut header = [0u8; 24];
    reader.read_exact(&mut header).ok()?;
    if &header[0..4] != b"GGUF" {
        return None;
    }
    let version = u32::from_le_bytes(header[4..8].try_into().ok()?);
    if version != 2 && version != 3 {
        return None;
    }
    let kv_count = u64::from_le_bytes(header[16..24].try_into().ok()?).min(256);
    for _ in 0..kv_count {
        let key = read_gguf_string(&mut reader)?;
        let mut type_buf = [0u8; 4];
        reader.read_exact(&mut type_buf).ok()?;
        let value_type = u32::from_le_bytes(type_buf);
        if key == "general.architecture" && value_type == 8 {
            return read_gguf_string(&mut reader);
        }
        skip_gguf_value(&mut reader, value_type)?;
    }
    None
}

fn load_model() -> CoreResult<LoadedEmbedder> {
    let path = EmbeddingGemma2Gguf::resolve_model_path()?;
    if let Some(arch) = read_gguf_architecture(&path) {
        if arch == "gemma-embedding2" {
            return Err(CoreError::unsupported(format!(
                "EmbeddingGemma 2 GGUF architecture '{arch}' is not supported by the bundled llama.cpp (v0.1.161); falling back to SQLite FTS5 search"
            )));
        }
    }
    let backend = crate::runtime::native_backend()?;
    let n_gpu_layers = embedding_n_gpu_layers(&backend);
    let model_params = LlamaModelParams::default().with_n_gpu_layers(n_gpu_layers);
    let model = LlamaModel::load_from_file(&backend, &path, &model_params).or_else(|gpu_err| {
        if n_gpu_layers == 0 {
            return Err(CoreError::internal(format!(
                "could not load EmbeddingGemma 2 GGUF {}: {gpu_err}",
                path.display()
            )));
        }
        eprintln!(
            "mikomai-llm-llamacpp: embedding GPU offload ({n_gpu_layers}) failed ({gpu_err}); falling back to CPU"
        );
        LlamaModel::load_from_file(&backend, &path, &LlamaModelParams::default().with_n_gpu_layers(0))
            .map_err(|cpu_err| {
                CoreError::internal(format!(
                    "could not load EmbeddingGemma 2 GGUF {} on CPU: {cpu_err}",
                    path.display()
                ))
            })
    })?;
    let n_ctx = model.n_ctx_train().clamp(512, DEFAULT_MAX_TOKENS);
    Ok(LoadedEmbedder {
        _backend: backend,
        model,
        n_ctx,
        n_threads: embedding_threads(),
    })
}

fn l2_normalize(vec: &mut [f32]) {
    let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm.is_finite() && norm > 1e-12 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

fn embed_with_model(loaded: &LoadedEmbedder, inputs: &[String]) -> CoreResult<Vec<Vec<f32>>> {
    if inputs.is_empty() {
        return Ok(Vec::new());
    }
    let vocab = loaded.model.vocab();
    let mut ctx_params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(loaded.n_ctx))
        .with_n_batch(loaded.n_ctx)
        .with_n_ubatch(loaded.n_ctx)
        .with_embeddings(true)
        .with_pooling_type(LlamaPoolingType::Mean)
        .with_n_threads(loaded.n_threads)
        .with_n_threads_batch(loaded.n_threads);
    // Keep flash_attn disabled by default for maximum compatibility with embedding pooling.
    ctx_params =
        ctx_params.with_flash_attention_policy(llama_cpp_sys_2::LLAMA_FLASH_ATTN_TYPE_DISABLED);

    let mut ctx = loaded
        .model
        .new_context(&loaded._backend, ctx_params)
        .map_err(|e| {
            CoreError::internal(format!("could not create EmbeddingGemma 2 context: {e}"))
        })?;

    let mut results = Vec::with_capacity(inputs.len());
    let mut batch = LlamaBatch::new(loaded.n_ctx as usize, 1);

    for text in inputs {
        let mut tokens = vocab.tokenize(text.as_bytes(), true, false);
        if tokens.is_empty() {
            return Err(CoreError::internal(
                "EmbeddingGemma 2 produced no tokens for input",
            ));
        }
        if tokens.len() > loaded.n_ctx as usize {
            tokens.truncate(loaded.n_ctx as usize);
        }

        ctx.clear_kv_cache();
        batch.clear();
        let last_idx = tokens.len() - 1;
        for (i, token) in tokens.iter().enumerate() {
            batch
                .add(*token, i as i32, &[0], i == last_idx)
                .map_err(|e| {
                    CoreError::internal(format!("could not build embedding batch: {e}"))
                })?;
        }

        ctx.decode(&mut batch)
            .map_err(|e| CoreError::internal(format!("EmbeddingGemma 2 decode failed: {e}")))?;

        let raw = ctx.embeddings_seq_ith(0).map_err(|e| {
            CoreError::internal(format!("EmbeddingGemma 2 embeddings read failed: {e}"))
        })?;
        if raw.len() != EMBEDDING_DIMENSION {
            return Err(CoreError::internal(format!(
                "EmbeddingGemma 2 returned unexpected dimension {} (expected {EMBEDDING_DIMENSION})",
                raw.len()
            )));
        }
        if !raw.iter().all(|v| v.is_finite()) {
            return Err(CoreError::internal(
                "EmbeddingGemma 2 returned non-finite embedding values",
            ));
        }
        let mut vec = raw.to_vec();
        l2_normalize(&mut vec);
        results.push(vec);
    }

    Ok(results)
}

impl mikomai_llm::TextEmbedder for EmbeddingGemma2Gguf {
    fn is_available(&self) -> bool {
        if Self::is_disabled() {
            return false;
        }
        self.state
            .lock()
            .map(|guard| guard.unavailable_reason.is_none())
            .unwrap_or(false)
    }

    fn embed(&self, inputs: &[String]) -> CoreResult<Vec<Vec<f32>>> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        if Self::is_disabled() {
            return Err(CoreError::unsupported(
                "EmbeddingGemma 2 GGUF is disabled by MIKOMAI_EMBEDDING_DISABLE",
            ));
        }

        let mut guard = self
            .state
            .lock()
            .map_err(|_| CoreError::internal("EmbeddingGemma 2 model lock is poisoned"))?;

        if let Some(reason) = guard.unavailable_reason.as_deref() {
            return Err(CoreError::unsupported(reason.to_owned()));
        }

        let mut missing_indices = Vec::new();
        let mut missing_texts = Vec::new();
        let mut out: Vec<Option<Vec<f32>>> = vec![None; inputs.len()];

        for (idx, text) in inputs.iter().enumerate() {
            if let Some(cached) = guard.cache.get(text) {
                out[idx] = Some(cached.clone());
            } else {
                missing_indices.push(idx);
                missing_texts.push(text.clone());
            }
        }

        if !missing_texts.is_empty() {
            if guard.runtime.is_none() {
                match load_model() {
                    Ok(runtime) => guard.runtime = Some(runtime),
                    Err(err) => {
                        if matches!(err.kind, mikomai_core::error::CoreErrorKind::Unsupported) {
                            eprintln!("mikomai-llm-llamacpp: {}", err.message);
                            guard.unavailable_reason = Some(err.message.clone());
                        }
                        return Err(err);
                    }
                }
            }
            let loaded = guard.runtime.as_ref().expect("runtime initialized");
            let computed = embed_with_model(loaded, &missing_texts)?;
            for ((idx, text), vec) in missing_indices.into_iter().zip(missing_texts).zip(computed) {
                if guard.cache.len() >= EMBED_CACHE_CAPACITY {
                    if let Some(evicted) = guard.cache_order.pop_front() {
                        guard.cache.remove(&evicted);
                    }
                }
                guard.cache_order.push_back(text.clone());
                guard.cache.insert(text, vec.clone());
                out[idx] = Some(vec);
            }
        }

        Ok(out
            .into_iter()
            .map(|item| item.expect("all embeddings populated"))
            .collect())
    }
}
