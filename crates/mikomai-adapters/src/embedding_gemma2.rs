//! Lazy portable EmbeddingGemma 2 (ONNX text-only) embedding adapter used by vector RAG.

use hf_hub::api::sync::ApiBuilder;
use ndarray::Array2;
use ort::{
    environment::Environment,
    session::{
        builder::{AutoDevicePolicy, GraphOptimizationLevel},
        Session,
    },
    value::Value,
};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tokenizers::{EncodeOptions, Tokenizer};

pub const MODEL_ID: &str = "onnx-community/embeddinggemma-2-ONNX";
pub const EMBEDDING_DIMENSION: usize = 768;
const MULTIMODAL_FEATURE_DIM: usize = 512;
const MAX_SEQUENCE_LENGTH: usize = 8192;
const EMBED_CACHE_CAPACITY: usize = 64;

#[derive(Default)]
struct EmbedderState {
    runtime: Option<LoadedEmbedder>,
    cache: HashMap<String, Vec<f32>>,
    cache_order: VecDeque<String>,
}

struct LoadedEmbedder {
    tokenizer: Tokenizer,
    session: Session,
}

pub struct EmbeddingGemma2 {
    state: Mutex<EmbedderState>,
}

impl Default for EmbeddingGemma2 {
    fn default() -> Self {
        Self {
            state: Mutex::new(EmbedderState::default()),
        }
    }
}

impl EmbeddingGemma2 {
    pub fn new() -> Self {
        Self::default()
    }

    fn cache_path() -> PathBuf {
        if let Some(path) = std::env::var_os("MIKOMAI_EMBEDDING_CACHE_DIR")
            .or_else(|| std::env::var_os("MIKOMAI_E5_CACHE_DIR"))
        {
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

    fn variant_files() -> (&'static str, &'static str) {
        match std::env::var("MIKOMAI_EMBEDDING_VARIANT")
            .ok()
            .map(|v| v.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("fp32" | "full") => ("onnx/model.onnx", "onnx/model.onnx_data"),
            Some("q4") => ("onnx/model_q4.onnx", "onnx/model_q4.onnx_data"),
            _ => (
                "onnx/model_quantized.onnx",
                "onnx/model_quantized.onnx_data",
            ),
        }
    }
}

fn ort_environment() -> Result<Environment, String> {
    static ENV: OnceLock<Result<Environment, String>> = OnceLock::new();
    ENV.get_or_init(|| {
        ort::environment::init()
            .with_name("mikomai-embeddinggemma2")
            .build()
            .map_err(|e| format!("could not initialize ONNX Runtime environment: {e}"))
    })
    .clone()
}

fn auto_device_policy() -> AutoDevicePolicy {
    match std::env::var("MIKOMAI_EMBEDDING_DEVICE")
        .or_else(|_| std::env::var("MIKOMAI_E5_DEVICE"))
        .ok()
        .map(|v| v.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("auto" | "coreml" | "gpu" | "max_efficiency") => AutoDevicePolicy::MaxEfficiency,
        Some("cpu" | "prefer_cpu") => AutoDevicePolicy::PreferCPU,
        _ => {
            // CoreML compiles a separate MLModel graph per padded sequence length, causing
            // multi-minute stalls and multi-GB memory growth on variable-length RAG batches.
            #[cfg(target_os = "macos")]
            {
                AutoDevicePolicy::PreferCPU
            }
            #[cfg(not(target_os = "macos"))]
            {
                AutoDevicePolicy::MaxEfficiency
            }
        }
    }
}

fn intra_threads() -> usize {
    if let Some(n) = std::env::var("MIKOMAI_EMBEDDING_THREADS")
        .or_else(|_| std::env::var("MIKOMAI_E5_THREADS"))
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|n| *n > 0 && *n <= 64)
    {
        return n;
    }
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn sysctlbyname(
                name: *const std::ffi::c_char,
                oldp: *mut std::ffi::c_void,
                oldlenp: *mut usize,
                newp: *const std::ffi::c_void,
                newlen: usize,
            ) -> std::ffi::c_int;
        }
        let mut count: i32 = 0;
        let mut size = std::mem::size_of::<i32>();
        let rc = unsafe {
            sysctlbyname(
                c"hw.perflevel0.physicalcpu".as_ptr(),
                (&raw mut count).cast::<std::ffi::c_void>(),
                &raw mut size,
                std::ptr::null(),
                0,
            )
        };
        if rc == 0 && count > 0 {
            return count as usize;
        }
    }
    std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 8))
        .unwrap_or(4)
}

fn load_model() -> Result<LoadedEmbedder, String> {
    let cache = EmbeddingGemma2::cache_path();
    std::fs::create_dir_all(&cache)
        .map_err(|e| format!("could not create EmbeddingGemma 2 cache {}: {e}", cache.display()))?;

    let api = ApiBuilder::new()
        .with_cache_dir(cache)
        .with_progress(true)
        .build()
        .map_err(|e| format!("could not initialize Hugging Face API client: {e}"))?;
    let repo = api.model(MODEL_ID.to_owned());

    let tokenizer_path = repo
        .get("tokenizer.json")
        .map_err(|e| format!("could not download {MODEL_ID} tokenizer.json: {e}"))?;
    let (model_file, data_file) = EmbeddingGemma2::variant_files();
    // Ensure the external weights file sits alongside the graph file in the snapshot directory.
    let _data_path = repo
        .get(data_file)
        .map_err(|e| format!("could not download {MODEL_ID} {data_file}: {e}"))?;
    let model_path = repo
        .get(model_file)
        .map_err(|e| format!("could not download {MODEL_ID} {model_file}: {e}"))?;

    let mut tokenizer_json: serde_json::Value = serde_json::from_slice(
        &std::fs::read(&tokenizer_path)
            .map_err(|e| format!("could not read EmbeddingGemma 2 tokenizer.json: {e}"))?,
    )
    .map_err(|e| format!("could not parse EmbeddingGemma 2 tokenizer.json: {e}"))?;
    let pad_id = tokenizer_json["model"]["vocab"]
        .get("<pad>")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    tokenizer_json["padding"] = serde_json::json!({
        "strategy": "BatchLongest",
        "direction": "Right",
        "pad_to_multiple_of": null,
        "pad_id": pad_id,
        "pad_type_id": 0,
        "pad_token": "<pad>"
    });
    tokenizer_json["truncation"] = serde_json::json!({
        "direction": "Right",
        "max_length": MAX_SEQUENCE_LENGTH,
        "strategy": "LongestFirst",
        "stride": 0
    });
    let patched_bytes = serde_json::to_vec(&tokenizer_json)
        .map_err(|e| format!("could not serialize EmbeddingGemma 2 tokenizer config: {e}"))?;
    let tokenizer = tokenizers::from_bytes(&patched_bytes)
        .map_err(|e| format!("could not load EmbeddingGemma 2 tokenizer: {e}"))?;

    let env = ort_environment()?;
    let session = Session::builder(&env)
        .map_err(|e| format!("could not create ONNX session builder: {e}"))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| format!("could not set ONNX optimization level: {e}"))?
        .with_intra_threads(intra_threads())
        .map_err(|e| format!("could not set ONNX thread count: {e}"))?
        .with_auto_device(auto_device_policy())
        .map_err(|e| format!("could not configure ONNX device policy: {e}"))?
        .commit_from_file(&model_path)
        .map_err(|e| format!("could not load EmbeddingGemma 2 model {model_file}: {e}"))?;

    Ok(LoadedEmbedder { tokenizer, session })
}

fn l2_normalize(vector: &mut [f32]) {
    let norm = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm.is_finite() && norm > 1e-12 {
        for value in vector.iter_mut() {
            *value /= norm;
        }
    }
}

fn run_batch(loaded: &mut LoadedEmbedder, batch: &[&str]) -> Result<Vec<Vec<f32>>, String> {
    let encodings = loaded
        .tokenizer
        .encode(batch, &EncodeOptions::default())
        .wait()
        .map_err(|e| format!("EmbeddingGemma 2 tokenization failed: {e}"))?;
    let batch_size = encodings.len();
    let seq_len = encodings.first().map(|enc| enc.len()).unwrap_or(0);
    if batch_size == 0 || seq_len == 0 {
        return Ok(Vec::new());
    }

    let mut input_ids = Vec::with_capacity(batch_size * seq_len);
    let mut attention_mask = Vec::with_capacity(batch_size * seq_len);
    for enc in &encodings {
        input_ids.extend(enc.ids().iter().map(|&id| i64::from(id)));
        match enc.attention_mask() {
            Some(mask) => attention_mask.extend(mask.iter().map(|&m| i64::from(m))),
            None => attention_mask.extend(std::iter::repeat_n(1_i64, enc.len())),
        }
    }
    let input_ids = Array2::from_shape_vec((batch_size, seq_len), input_ids)
        .map_err(|e| format!("invalid input_ids shape: {e}"))?;
    let attention_mask = Array2::from_shape_vec((batch_size, seq_len), attention_mask)
        .map_err(|e| format!("invalid attention_mask shape: {e}"))?;
    let empty_media = Array2::<f32>::zeros((0, MULTIMODAL_FEATURE_DIM));

    let inputs = ort::inputs![
        "input_ids" => Value::from_array(input_ids).map_err(|e| format!("input_ids tensor error: {e}"))?,
        "attention_mask" => Value::from_array(attention_mask).map_err(|e| format!("attention_mask tensor error: {e}"))?,
        "image_features" => Value::from_array(empty_media.clone()).map_err(|e| format!("image_features tensor error: {e}"))?,
        "video_features" => Value::from_array(empty_media.clone()).map_err(|e| format!("video_features tensor error: {e}"))?,
        "audio_features" => Value::from_array(empty_media).map_err(|e| format!("audio_features tensor error: {e}"))?,
    ];

    let outputs = loaded
        .session
        .run(inputs)
        .map_err(|e| format!("EmbeddingGemma 2 inference failed: {e}"))?;
    let value = outputs
        .get("sentence_embedding")
        .ok_or_else(|| "EmbeddingGemma 2 output missing 'sentence_embedding'".to_owned())?;
    let (shape, data) = value
        .try_extract_tensor::<f32>()
        .map_err(|e| format!("EmbeddingGemma 2 output extraction failed: {e}"))?;
    if shape.len() != 2 || shape[0] as usize != batch_size || shape[1] as usize != EMBEDDING_DIMENSION
    {
        return Err(format!(
            "EmbeddingGemma 2 returned unexpected shape {:?} (expected [{batch_size}, {EMBEDDING_DIMENSION}])",
            shape
        ));
    }

    let mut vectors = Vec::with_capacity(batch_size);
    for row in data.chunks_exact(EMBEDDING_DIMENSION) {
        let mut vector = row.to_vec();
        l2_normalize(&mut vector);
        vectors.push(vector);
    }
    Ok(vectors)
}

impl crate::portable_rag::RagEmbedder for EmbeddingGemma2 {
    fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, String> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let mut state = self
            .state
            .lock()
            .map_err(|_| "EmbeddingGemma 2 model lock is poisoned".to_string())?;
        if inputs.len() == 1 {
            if let Some(cached) = state.cache.get(&inputs[0]) {
                return Ok(vec![cached.clone()]);
            }
        }
        if state.runtime.is_none() {
            state.runtime = Some(load_model()?);
        }

        let mut missing_indices = Vec::new();
        let mut missing_texts = Vec::new();
        let mut results: Vec<Option<Vec<f32>>> = vec![None; inputs.len()];
        for (idx, text) in inputs.iter().enumerate() {
            if let Some(cached) = state.cache.get(text) {
                results[idx] = Some(cached.clone());
            } else {
                missing_indices.push(idx);
                missing_texts.push(text.as_str());
            }
        }

        if !missing_texts.is_empty() {
            let batch_size = missing_texts.len().clamp(1, 16);
            let loaded = state.runtime.as_mut().expect("model initialized");
            let mut computed = Vec::with_capacity(missing_texts.len());
            for chunk in missing_texts.chunks(batch_size) {
                computed.extend(run_batch(loaded, chunk)?);
            }
            for (idx, vec) in missing_indices.into_iter().zip(computed) {
                if inputs.len() <= 4 {
                    let key = inputs[idx].clone();
                    if !state.cache.contains_key(&key) {
                        if state.cache_order.len() >= EMBED_CACHE_CAPACITY {
                            if let Some(evicted) = state.cache_order.pop_front() {
                                state.cache.remove(&evicted);
                            }
                        }
                        state.cache_order.push_back(key.clone());
                        state.cache.insert(key, vec.clone());
                    }
                }
                results[idx] = Some(vec);
            }
        }

        Ok(results
            .into_iter()
            .map(|entry| entry.expect("all embeddings populated"))
            .collect())
    }
}
