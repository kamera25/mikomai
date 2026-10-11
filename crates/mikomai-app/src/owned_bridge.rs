use std::ffi::CString;

pub(crate) trait LegacyListener: Send + Sync {
    fn event(&self, kind: String, text: String, done: bool);
}
pub(crate) fn invoke(
    op: &str,
    args: &[String],
    listener: Option<std::sync::Arc<dyn LegacyListener>>,
) -> Result<String, String> {
    let strings: Vec<CString> = args
        .iter()
        .map(|s| CString::new(s.as_str()).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let p = |i: usize| {
        strings
            .get(i)
            .map(|s| s.as_ptr())
            .unwrap_or(std::ptr::null())
    };
    let context = listener
        .as_ref()
        .map(|l| l as *const std::sync::Arc<dyn LegacyListener> as *mut std::ffi::c_void)
        .unwrap_or(std::ptr::null_mut());
    let raw = unsafe {
        match op {
            "mikomai_agent_chat_streaming" => crate::mikomai_agent_chat_streaming(
                p(0),
                p(1),
                p(2),
                p(3),
                p(4),
                p(5),
                Some(stream_callback),
                Some(crate::native_execution::tool_callback),
                Some(crate::native_execution::plan_callback),
                context,
            ),
            "mikomai_assistant_chat_streaming" => crate::mikomai_assistant_chat_streaming(
                p(0),
                p(1),
                p(2),
                p(3),
                p(4),
                Some(stream_callback),
                context,
            ),
            _ => return Err("unsupported bridge operation".into()),
        }
    };
    crate::bridge::consume_result(raw)
}
extern "C" fn stream_callback(
    text: *const std::ffi::c_char,
    done: i32,
    context: *mut std::ffi::c_void,
) {
    unsafe {
        if !context.is_null() {
            let sink = &*(context as *const std::sync::Arc<dyn LegacyListener>);
            let text = std::ffi::CStr::from_ptr(text)
                .to_string_lossy()
                .into_owned();
            sink.event("stream".into(), text, done != 0);
        }
    }
}
