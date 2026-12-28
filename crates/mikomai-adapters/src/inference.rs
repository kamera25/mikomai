//! LLM and embedding adapters. Concrete llama.cpp implementations stay
//! behind this boundary so the core never owns model lifetime.
use mikomai_core::error::CoreResult;
pub struct FnInference<F>(pub F);
impl<F> mikomai_core::port::InferencePort for FnInference<F>
where
    F: Fn(&str) -> CoreResult<String> + Send + Sync,
{
    fn complete<'a>(&'a self, prompt: &'a str) -> mikomai_core::port::PortFuture<'a, String> {
        Box::pin(async move { (self.0)(prompt) })
    }
}
