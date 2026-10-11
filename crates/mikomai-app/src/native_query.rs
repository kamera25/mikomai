//! Compatibility entry point for native policy queries.
use crate::bridge::{error_result, result, MikomaiResult};
use crate::native_features;
use std::ffi::{c_char, CStr};

/// Transitional synchronous policy query shared by native frontends.
pub unsafe fn mikomai_native_query(request: *const c_char) -> MikomaiResult {
    if request.is_null() {
        return error_result("native query must not be null".into());
    }
    let caught = std::panic::catch_unwind(|| {
        let input = CStr::from_ptr(request)
            .to_str()
            .map_err(|e| e.to_string())?;
        let value = serde_json::from_str(input).map_err(|e| e.to_string())?;
        serde_json::to_string(&native_features::query(&value)?).map_err(|e| e.to_string())
    });
    match caught {
        Ok(Ok(value)) => result(0, value),
        Ok(Err(error)) => error_result(error),
        Err(_) => error_result("native query failed unexpectedly".into()),
    }
}
