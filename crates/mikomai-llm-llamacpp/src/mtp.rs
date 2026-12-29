use super::context::{
    build_sampler, create_mtp_context, effective_batch_size, emit_token, reusable_prefix,
    CachedContext,
};
use super::{InferenceState, InferenceStats, LoadedModel, LoadedMtpModel};
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::token::LlamaToken;
use mikomai_core::error::CoreError;
use std::sync::atomic::Ordering;

pub(super) const MTP_N_MAX: usize = 4;

pub(super) enum MtpAttemptError {
    Retryable { reason: String, emitted_any: bool },
    Fatal(CoreError),
}

pub(super) struct MtpInferConfig {
    pub(super) n_ctx: u32,
    pub(super) max_new: usize,
    pub(super) temperature: f32,
    pub(super) repetition_penalty: f32,
    pub(super) flash_attn: bool,
    pub(super) cache_enabled: bool,
    pub(super) started: std::time::Instant,
}

pub(super) fn infer_with_mtp<'a, F: FnMut(&str, bool)>(
    state: &InferenceState,
    loaded: &'a LoadedModel,
    mtp: &'a LoadedMtpModel,
    cached: &mut Option<CachedContext<'a>>,
    tokens: &[LlamaToken],
    cfg: &MtpInferConfig,
    on_token: &mut F,
) -> Result<(String, InferenceStats), MtpAttemptError> {
    let MtpInferConfig {
        n_ctx,
        max_new,
        temperature,
        repetition_penalty,
        flash_attn,
        cache_enabled,
        started,
    } = *cfg;
    let model = loaded.model.as_ref();
    let n_ctx_val = (n_ctx as usize).max(512);
    let context_reused = cache_enabled
        && matches!(
            cached.as_ref(),
            Some(CachedContext::Mtp {
                mtp_path,
                n_ctx: c_ctx,
                flash_attn: c_fa,
                ..
            }) if *mtp_path == mtp.path && *c_ctx == n_ctx && *c_fa == flash_attn
        );
    if !context_reused {
        *cached = None;
        let spec = create_mtp_context(loaded, mtp, n_ctx, flash_attn).map_err(|reason| {
            MtpAttemptError::Retryable {
                reason: reason.into(),
                emitted_any: false,
            }
        })?;
        *cached = Some(CachedContext::Mtp {
            spec,
            mtp_path: mtp.path.clone(),
            tokens: Vec::new(),
            n_ctx,
            flash_attn,
        });
    }
    let Some(CachedContext::Mtp {
        spec,
        tokens: cached_tokens,
        ..
    }) = cached.as_mut()
    else {
        unreachable!()
    };
    let mut reused = if cache_enabled {
        reusable_prefix(cached_tokens, tokens)
    } else {
        0
    };
    if reused == 0 {
        spec.target_context_mut().clear_kv_cache();
    } else if !spec
        .target_context_mut()
        .clear_kv_cache_seq(Some(0), Some(reused as u32), None)
        .map_err(|e| MtpAttemptError::Retryable {
            reason: e.to_string(),
            emitted_any: false,
        })?
    {
        spec.target_context_mut().clear_kv_cache();
        reused = 0;
    }
    cached_tokens.clear();
    let mut stats = InferenceStats {
        context_reused,
        prompt_tokens: tokens.len(),
        reused_tokens: reused,
        evaluated_tokens: tokens.len() - reused,
        flash_attn,
        mtp_used: true,
        ..Default::default()
    };
    let batch_size = effective_batch_size(n_ctx) as usize;
    let mut batch = LlamaBatch::new(batch_size, 1);
    for (chunk_index, chunk) in tokens[reused..].chunks(batch_size).enumerate() {
        batch.clear();
        let base = reused + chunk_index * batch_size;
        for (offset, token) in chunk.iter().copied().enumerate() {
            let absolute = base + offset;
            batch
                .add(token, absolute as i32, &[0], absolute + 1 == tokens.len())
                .map_err(|e| MtpAttemptError::Retryable {
                    reason: format!("prompt decode setup failed: {e}"),
                    emitted_any: false,
                })?;
        }
        spec.target_context_mut()
            .decode(&mut batch)
            .map_err(|e| MtpAttemptError::Retryable {
                reason: format!("prompt evaluation failed: {e}"),
                emitted_any: false,
            })?;
        spec.process(&batch)
            .map_err(|e| MtpAttemptError::Retryable {
                reason: format!("MTP prefill process failed: {e}"),
                emitted_any: false,
            })?;
    }
    spec.begin(tokens).map_err(|e| MtpAttemptError::Retryable {
        reason: format!("MTP begin failed: {e}"),
        emitted_any: false,
    })?;

    let mut pos = tokens.len() as i32;
    let actual_max_new = max_new.min(n_ctx_val.saturating_sub(pos as usize));
    if actual_max_new == 0 {
        return Err(MtpAttemptError::Retryable {
            reason: "prompt filled entire context window".into(),
            emitted_any: false,
        });
    }
    let mut sampler = build_sampler(model, None, temperature, repetition_penalty)
        .map_err(MtpAttemptError::Fatal)?;
    let vocab = model.vocab();
    let end = vocab.tokenize(b"<turn|>", false, true).first().copied();
    let mut out = String::new();
    let mut pending_utf8 = Vec::new();
    let mut emitted_any = false;
    let mut kv_tokens = tokens.to_vec();

    let first_token = sampler.sample(spec.target_context(), -1);
    if vocab.is_eog(first_token) || Some(first_token) == end {
        on_token("", true);
        return Err(MtpAttemptError::Fatal(CoreError::internal(
            "model returned an empty response",
        )));
    }
    stats.first_token_ms = started.elapsed().as_secs_f64() * 1000.0;
    emit_token(
        &vocab,
        first_token,
        &mut pending_utf8,
        &mut out,
        &mut emitted_any,
        on_token,
    )
    .map_err(MtpAttemptError::Fatal)?;
    let mut cur_token = first_token;
    let mut generated = 1usize;

    while generated < actual_max_new {
        if state.cancelled.load(Ordering::Relaxed) {
            if out.trim().is_empty() {
                let msg = "生成を停止しました。";
                on_token(msg, true);
                return Ok((msg.into(), stats));
            }
            let notice = "\n\n(生成を停止しました)";
            out.push_str(notice);
            on_token(notice, true);
            break;
        }
        let pos0 = pos;
        let draft_cap = (actual_max_new - generated)
            .saturating_sub(1)
            .min(MTP_N_MAX);
        kv_tokens.push(cur_token);
        let mut drafts = if draft_cap > 0 {
            spec.draft(pos0, cur_token, &kv_tokens)
                .map_err(|e| MtpAttemptError::Retryable {
                    reason: format!("MTP draft failed: {e}"),
                    emitted_any,
                })?
        } else {
            Vec::new()
        };
        if drafts.len() > draft_cap {
            drafts.truncate(draft_cap);
        }
        stats.mtp_drafted_tokens += drafts.len();

        batch.clear();
        batch
            .add(cur_token, pos0, &[0], true)
            .map_err(|e| MtpAttemptError::Retryable {
                reason: format!("MTP verify batch setup failed: {e}"),
                emitted_any,
            })?;
        for (k, &draft_tok) in drafts.iter().enumerate() {
            batch
                .add(draft_tok, pos0 + 1 + k as i32, &[0], true)
                .map_err(|e| MtpAttemptError::Retryable {
                    reason: format!("MTP verify batch setup failed: {e}"),
                    emitted_any,
                })?;
        }
        spec.target_context_mut()
            .decode(&mut batch)
            .map_err(|e| MtpAttemptError::Retryable {
                reason: format!("MTP verify decode failed: {e}"),
                emitted_any,
            })?;
        spec.process(&batch)
            .map_err(|e| MtpAttemptError::Retryable {
                reason: format!("MTP verify process failed: {e}"),
                emitted_any,
            })?;

        let mut n_accepted = 0usize;
        let mut next_token = None;
        let mut stopped = false;
        for (k, &draft_tok) in drafts.iter().enumerate() {
            let sampled = sampler.sample(spec.target_context(), k as i32);
            if sampled == draft_tok {
                n_accepted += 1;
                stats.mtp_accepted_tokens += 1;
                kv_tokens.push(draft_tok);
                generated += 1;
                if vocab.is_eog(draft_tok) || Some(draft_tok) == end {
                    stopped = true;
                    break;
                }
                emit_token(
                    &vocab,
                    draft_tok,
                    &mut pending_utf8,
                    &mut out,
                    &mut emitted_any,
                    on_token,
                )
                .map_err(MtpAttemptError::Fatal)?;
            } else {
                next_token = Some(sampled);
                break;
            }
        }
        if !stopped && next_token.is_none() {
            next_token = Some(sampler.sample(spec.target_context(), drafts.len() as i32));
        }
        if !drafts.is_empty() {
            spec.accept(n_accepted as u16)
                .map_err(|e| MtpAttemptError::Retryable {
                    reason: format!("MTP accept failed: {e}"),
                    emitted_any,
                })?;
        }
        let new_pos = pos0 + 1 + n_accepted as i32;
        if n_accepted < drafts.len() {
            spec.target_context_mut()
                .clear_kv_cache_seq(Some(0), Some(new_pos as u32), None)
                .map_err(|e| MtpAttemptError::Retryable {
                    reason: format!("MTP KV rollback failed: {e}"),
                    emitted_any,
                })?;
        }
        pos = new_pos;
        if stopped {
            break;
        }
        let nt = next_token.expect("next token resolved");
        if vocab.is_eog(nt) || Some(nt) == end {
            break;
        }
        emit_token(
            &vocab,
            nt,
            &mut pending_utf8,
            &mut out,
            &mut emitted_any,
            on_token,
        )
        .map_err(MtpAttemptError::Fatal)?;
        generated += 1;
        cur_token = nt;
    }

    if !pending_utf8.is_empty() {
        let remaining = std::str::from_utf8(&pending_utf8).map_err(|_| {
            MtpAttemptError::Fatal(CoreError::internal("model response ended mid-character"))
        })?;
        out.push_str(remaining);
        on_token(remaining, false);
    }
    on_token("", true);
    if out.trim().is_empty() {
        return Err(MtpAttemptError::Fatal(CoreError::internal(
            "model returned an empty response",
        )));
    }
    if cache_enabled {
        // Keep only tokens actually evaluated into the KV cache.
        kv_tokens.truncate(pos as usize);
        *cached_tokens = kv_tokens;
    }
    stats.total_ms = started.elapsed().as_secs_f64() * 1000.0;
    Ok((out.trim().to_string(), stats))
}
