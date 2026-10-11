//! LLM and embedding adapters. Concrete llama/fastembed implementations stay
//! behind this boundary so the core never owns model lifetime.
pub struct FnInference<F>(pub F);
impl<F> mikomai_core::port::InferencePort for FnInference<F>
where
    F: Fn(&str) -> Result<String, String> + Send + Sync,
{
    fn complete<'a>(&'a self, prompt: &'a str) -> mikomai_core::port::PortFuture<'a, String> {
        Box::pin(async move { (self.0)(prompt) })
    }
}
