use super::mtp::MTP_N_MAX;
use super::{LoadedModel, LoadedMtpModel};
use llama_cpp_2::context::params::{KvCacheType, LlamaContextParams, LlamaContextType};
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::speculative::{MtpSpeculative, MtpSpeculativeParams};
use llama_cpp_2::token::LlamaToken;
use std::path::PathBuf;

pub(super) enum CachedContext<'a> {
    Standard {
        ctx: LlamaContext<'a>,
        tokens: Vec<LlamaToken>,
        n_ctx: u32,
        flash_attn: bool,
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

pub(super) fn make_context_params(
    n_ctx: u32,
    is_vision: bool,
    flash_attn: bool,
    gpu_offload: bool,
    context_type: LlamaContextType,
) -> LlamaContextParams {
    // mtmd temporarily switches image decode to non-causal attention. In that
    // mode llama.cpp requires n_ubatch to hold the entire evaluation batch;
    // using a 512-token batch with n_ubatch=256 aborts the process.
    LlamaContextParams::default()
        .with_n_ctx(std::num::NonZeroU32::new(n_ctx))
        .with_n_batch(512)
        .with_n_ubatch(if is_vision { 512 } else { 256 })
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
) -> Result<LlamaContext<'a>, String> {
    let params = make_context_params(
        n_ctx,
        is_vision,
        flash_attn,
        loaded.gpu_layers > 0,
        LlamaContextType::Default,
    );
    match loaded.model.new_context(loaded.backend.as_ref(), params) {
        Ok(c) => Ok(c),
        Err(_) if flash_attn => {
            let fallback_params = make_context_params(
                n_ctx,
                is_vision,
                false,
                loaded.gpu_layers > 0,
                LlamaContextType::Default,
            );
            loaded
                .model
                .new_context(loaded.backend.as_ref(), fallback_params)
                .map_err(|e| format!("inference context creation failed: {e}"))
        }
        Err(e) => Err(format!("inference context creation failed: {e}")),
    }
}

pub(super) fn create_mtp_context<'a>(
    loaded: &'a LoadedModel,
    mtp: &'a LoadedMtpModel,
    n_ctx: u32,
    flash_attn: bool,
) -> Result<MtpSpeculative<'a>, String> {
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
        .map_err(|e| format!("MTP target context creation failed: {e}"))?;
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
        .map_err(|e| format!("MTP draft context creation failed: {e}"))?;
    MtpSpeculative::new(
        target_ctx,
        draft_ctx,
        MtpSpeculativeParams {
            n_max: MTP_N_MAX as i32,
            n_min: 0,
            p_min: 0.0,
        },
    )
    .map_err(|e| format!("MTP speculative initialization failed: {e}"))
}

pub(super) fn emit_token<F: FnMut(&str, bool)>(
    vocab: &llama_cpp_2::vocab::LlamaVocab<'_>,
    token: LlamaToken,
    pending_utf8: &mut Vec<u8>,
    out: &mut String,
    emitted_any: &mut bool,
    on_token: &mut F,
) -> Result<(), String> {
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
                return Err("model generated invalid UTF-8 text".into());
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
) -> Result<LlamaSampler, String> {
    let mut samplers = Vec::new();
    if let Some(grammar) = grammar {
        samplers.push(
            LlamaSampler::grammar(model, grammar, "root")
                .map_err(|e| format!("Invalid canonicalization grammar: {e}"))?,
        );
    }
    samplers.extend([
        LlamaSampler::penalties(model.n_vocab(), 64, repetition_penalty, 0.0, 0.0),
        LlamaSampler::temp(temperature),
        LlamaSampler::dist(42),
    ]);
    Ok(LlamaSampler::chain_simple(samplers))
}
