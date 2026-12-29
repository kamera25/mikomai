use super::mtp::MTP_N_MAX;
use super::{LoadedModel, LoadedMtpModel};
use llama_cpp_2::context::params::{KvCacheType, LlamaContextParams, LlamaContextType};
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::speculative::{MtpSpeculative, MtpSpeculativeParams};
use llama_cpp_2::token::LlamaToken;
use mikomai_core::error::{CoreError, CoreResult};
use std::path::PathBuf;

pub(super) enum CachedContext<'a> {
    Standard {
        ctx: LlamaContext<'a>,
        tokens: Vec<LlamaToken>,
        n_ctx: u32,
        flash_attn: bool,
        gpu_offload: bool,
    },
    Mtp {
        spec: MtpSpeculative<'a>,
        mtp_path: PathBuf,
        tokens: Vec<LlamaToken>,
        n_ctx: u32,
        flash_attn: bool,
    },
}

pub(super) fn reusable_prefix(previous: &[LlamaToken], next: &[LlamaToken]) -> usize {
    // Re-evaluate the final token even for an identical/shorter prompt, so its
    // logits always describe this request rather than the previous generation.
    previous
        .iter()
        .zip(next)
        .take_while(|(a, b)| a == b)
        .count()
        .min(next.len().saturating_sub(1))
}

pub(super) const MAX_PREFILL_BATCH: u32 = 2048;

pub(super) fn effective_batch_size(n_ctx: u32) -> u32 {
    n_ctx.clamp(512, MAX_PREFILL_BATCH)
}

pub(super) fn make_context_params(
    n_ctx: u32,
    _is_vision: bool,
    flash_attn: bool,
    gpu_offload: bool,
    context_type: LlamaContextType,
) -> LlamaContextParams {
    // mtmd temporarily switches image decode to non-causal attention. In that
    // mode llama.cpp requires n_ubatch to hold the entire evaluation batch;
    // using a 512-token batch with n_ubatch=256 aborts the process.
    let n_batch = effective_batch_size(n_ctx);
    let n_ubatch = 512.min(n_batch);
    let n_threads = super::policy::optimal_cpu_threads();
    LlamaContextParams::default()
        .with_n_ctx(std::num::NonZeroU32::new(n_ctx))
        .with_n_batch(n_batch)
        .with_n_ubatch(n_ubatch)
        .with_n_threads(n_threads)
        .with_n_threads_batch(n_threads)
        .with_no_perf(true)
        .with_flash_attention_policy(if flash_attn { 1 } else { 0 })
        .with_offload_kqv(gpu_offload)
        .with_op_offload(gpu_offload)
        // F16 avoids the Q4 cache's quantization drift on prefix reuse and is
        // faster with this backend's Metal flash-attention kernels.
        .with_type_k(KvCacheType::F16)
        .with_type_v(KvCacheType::F16)
        .with_context_type(context_type)
}

pub(super) fn create_standard_context<'a>(
    loaded: &'a LoadedModel,
    n_ctx: u32,
    is_vision: bool,
    flash_attn: bool,
    gpu_offload: bool,
) -> CoreResult<LlamaContext<'a>> {
    let effective_gpu_offload = gpu_offload && loaded.gpu_layers > 0;
    let params = make_context_params(
        n_ctx,
        is_vision,
        flash_attn,
        effective_gpu_offload,
        LlamaContextType::Default,
    );
    match loaded.model.new_context(loaded.backend.as_ref(), params) {
        Ok(c) => Ok(c),
        Err(_) if flash_attn => {
            let fallback_params = make_context_params(
                n_ctx,
                is_vision,
                false,
                effective_gpu_offload,
                LlamaContextType::Default,
            );
            loaded
                .model
                .new_context(loaded.backend.as_ref(), fallback_params)
                .map_err(|e| CoreError::internal(format!("inference context creation failed: {e}")))
        }
        Err(e) => Err(CoreError::internal(format!(
            "inference context creation failed: {e}"
        ))),
    }
}

pub(super) fn create_mtp_context<'a>(
    loaded: &'a LoadedModel,
    mtp: &'a LoadedMtpModel,
    n_ctx: u32,
    flash_attn: bool,
) -> CoreResult<MtpSpeculative<'a>> {
    let target_params = make_context_params(
        n_ctx,
        false,
        flash_attn,
        loaded.gpu_layers > 0,
        LlamaContextType::Default,
    )
    .with_n_rs_seq(MTP_N_MAX as u32 + 1);
    let target_ctx = loaded
        .model
        .new_context(loaded.backend.as_ref(), target_params)
        .map_err(|e| CoreError::internal(format!("MTP target context creation failed: {e}")))?;
    let draft_params = make_context_params(
        n_ctx,
        false,
        flash_attn,
        loaded.gpu_layers > 0,
        LlamaContextType::Mtp,
    );
    let draft_ctx = mtp
        .model
        .new_context_with_ctx_other(loaded.backend.as_ref(), draft_params, &target_ctx)
        .map_err(|e| CoreError::internal(format!("MTP draft context creation failed: {e}")))?;
    MtpSpeculative::new(
        target_ctx,
        draft_ctx,
        MtpSpeculativeParams {
            n_max: MTP_N_MAX as i32,
            n_min: 0,
            p_min: 0.0,
        },
    )
    .map_err(|e| CoreError::internal(format!("MTP speculative initialization failed: {e}")))
}

pub(super) fn emit_token<F: FnMut(&str, bool)>(
    vocab: &llama_cpp_2::vocab::LlamaVocab<'_>,
    token: LlamaToken,
    pending_utf8: &mut Vec<u8>,
    out: &mut String,
    emitted_any: &mut bool,
    on_token: &mut F,
) -> CoreResult<()> {
    pending_utf8.extend(vocab.token_to_piece(token, false, None));
    match std::str::from_utf8(pending_utf8) {
        Ok(valid) => {
            out.push_str(valid);
            if !valid.is_empty() {
                *emitted_any = true;
            }
            on_token(valid, false);
            pending_utf8.clear();
        }
        Err(error) => {
            let valid_len = error.valid_up_to();
            if valid_len > 0 {
                let valid_str =
                    std::str::from_utf8(&pending_utf8[..valid_len]).expect("valid prefix");
                out.push_str(valid_str);
                *emitted_any = true;
                on_token(valid_str, false);
                pending_utf8.drain(..valid_len);
            }
            if error.error_len().is_some() {
                return Err(CoreError::internal("model generated invalid UTF-8 text"));
            }
        }
    }
    Ok(())
}

pub(super) fn build_sampler(
    model: &LlamaModel,
    grammar: Option<&str>,
    temperature: f32,
    repetition_penalty: f32,
) -> CoreResult<LlamaSampler> {
    let mut samplers = Vec::with_capacity(6);
    if let Some(grammar) = grammar {
        samplers.push(
            LlamaSampler::grammar(model, grammar, "root").map_err(|e| {
                CoreError::internal(format!("Invalid canonicalization grammar: {e}"))
            })?,
        );
    } else if (repetition_penalty - 1.0).abs() > 1e-6 {
        // Pre-filter the 262K vocabulary before penalties so llama_sampler_penalties_apply
        // only checks top candidates instead of hashing all 262K tokens per step.
        samplers.push(LlamaSampler::top_k(if temperature <= 1e-6 {
            256
        } else {
            64
        }));
    } else if temperature > 1e-6 {
        samplers.push(LlamaSampler::top_k(64));
    }
    if (repetition_penalty - 1.0).abs() > 1e-6 {
        samplers.push(LlamaSampler::penalties(
            model.n_vocab(),
            64,
            repetition_penalty,
            0.0,
            0.0,
        ));
    }
    if temperature <= 1e-6 {
        // Direct argmax avoids scanning/exponentiating all 262K Gemma logits in temp + dist.
        samplers.push(LlamaSampler::greedy());
    } else {
        samplers.extend([
            LlamaSampler::min_p(0.05, 1),
            LlamaSampler::temp(temperature),
            LlamaSampler::dist(42),
        ]);
    }
    Ok(LlamaSampler::chain(samplers, true))
}
