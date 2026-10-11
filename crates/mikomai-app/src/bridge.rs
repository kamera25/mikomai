//! Legacy callback contracts and result ownership.
use std::ffi::{c_char, CStr, CString};

pub type MikomaiWatchNotificationCallback =
    unsafe extern "C" fn(notification_json: *const c_char, context: *mut std::ffi::c_void);

pub type MikomaiStreamCallback =
    unsafe extern "C" fn(chunk: *const c_char, is_done: i32, context: *mut std::ffi::c_void);
pub type MikomaiToolCallback = unsafe extern "C" fn(
    tool_id: *const c_char,
    target_json: *const c_char,
    args_json: *const c_char,
    output: *mut c_char,
    output_capacity: usize,
    context: *mut std::ffi::c_void,
) -> i32;
pub type MikomaiPlanCallback = unsafe extern "C" fn(
    target: *const c_char,
    tool_id: *const c_char,
    args_json: *const c_char,
    rationale: *const c_char,
    output: *mut c_char,
    output_capacity: usize,
    context: *mut std::ffi::c_void,
) -> i32;

#[repr(C)]
pub struct MikomaiResult {
    pub status: i32,
    pub message: *mut c_char,
}
/// Releases the message returned in `MikomaiResult`.
pub unsafe fn mikomai_result_free(result: MikomaiResult) {
    if !result.message.is_null() {
        drop(CString::from_raw(result.message));
    }
}

pub(super) fn consume_result(response: MikomaiResult) -> Result<String, String> {
    if response.message.is_null() {
        return Err("LLM runtime returned an empty result".into());
    }
    let status = response.status;
    let message = unsafe {
        CStr::from_ptr(response.message)
            .to_string_lossy()
            .into_owned()
    };
    unsafe { mikomai_result_free(response) };
    if status == 0 {
        Ok(message)
    } else {
        Err(message)
    }
}

pub(super) fn error_result(message: String) -> MikomaiResult {
    result(1, message)
}

pub(super) fn result(status: i32, message: String) -> MikomaiResult {
    let message = CString::new(message.replace('\0', "�"))
        .unwrap_or_else(|_| CString::new("mikomai returned invalid text").unwrap());
    MikomaiResult {
        status,
        message: message.into_raw(),
    }
}
