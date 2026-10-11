//! Model selection, inference parameters and Vision configuration.
use crate::bridge::{error_result, result, MikomaiResult};
use crate::llm_runtime;
use crate::llm_runtime::infer;
use crate::runtime_support::expand_tilde;
use std::ffi::{c_char, CStr};
use std::path::Path;

pub unsafe fn mikomai_set_inference_params(
    temperature: f32,
    repetition_penalty: f32,
    n_ctx: u32,
    max_new_tokens: u32,
) -> MikomaiResult {
    let caught = std::panic::catch_unwind(|| {
        mikomai_adapters::local_llama::set_params(
            temperature,
            repetition_penalty,
            n_ctx,
            max_new_tokens,
        )
    });
    match caught {
        Ok(Ok(val)) => result(0, val),
        Ok(Err(err)) => error_result(err),
        Err(_) => error_result("failed to set inference params".into()),
    }
}

pub unsafe fn mikomai_model_load(path: *const c_char) -> MikomaiResult {
    if path.is_null() {
        return error_result("model path must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let raw_str = CStr::from_ptr(path).to_str().map_err(|e| e.to_string())?;
        let path = expand_tilde(Path::new(raw_str));
        let loaded = mikomai_adapters::local_llama::load(&path)?;
        llm_runtime::select("llamacpp")?;
        Ok::<_, String>(loaded)
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("model load failed unexpectedly".into()),
    }
}

pub unsafe fn mikomai_model_status() -> MikomaiResult {
    match llm_runtime::status() {
        Ok(path) => result(0, path),
        Err(error) => error_result(error),
    }
}

/// Selects the application backend without encoding it as a GGUF path.
pub unsafe fn mikomai_model_select_backend(name: *const c_char) -> MikomaiResult {
    if name.is_null() {
        return error_result("backend must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let name = CStr::from_ptr(name).to_str().map_err(|e| e.to_string())?;
        llm_runtime::select(name)
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("backend selection failed unexpectedly".into()),
    }
}

pub unsafe fn mikomai_model_cancel() -> MikomaiResult {
    llm_runtime::cancel();
    result(0, "生成を停止しています".into())
}

/// Reads only non-secret device metadata from a selected Tauri connections.json file.
pub unsafe fn mikomai_model_chat(prompt: *const c_char) -> MikomaiResult {
    if prompt.is_null() {
        return error_result("chat prompt must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let prompt = CStr::from_ptr(prompt).to_str().map_err(|e| e.to_string())?;

        infer(prompt)
    });
    match caught {
        Ok(Ok(answer)) => result(0, answer),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("model inference failed unexpectedly".into()),
    }
}

pub unsafe fn mikomai_configure_vision(
    enabled: i32,
    projector_path: *const c_char,
) -> MikomaiResult {
    let caught = std::panic::catch_unwind(|| {
        let path = if projector_path.is_null() {
            None
        } else {
            let value = CStr::from_ptr(projector_path)
                .to_str()
                .map_err(|e| e.to_string())?;
            (!value.is_empty()).then(|| expand_tilde(Path::new(value)))
        };
        mikomai_adapters::local_llama::configure_vision(enabled != 0, path.as_deref())
    });
    match caught {
        Ok(Ok(message)) => result(0, message),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("Vision configuration failed unexpectedly".into()),
    }
}
