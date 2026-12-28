#[cfg(target_os = "macos")]
fn main() -> mikomai_llm::error::CoreResult<()> {
    use mikomai_llm::{InferencePort, ModelAvailability};
    use mikomai_llm_apple::AppleInference;
    let backend = AppleInference::default();
    let availability = backend.availability();
    println!("Availability: {availability:?}");
    println!("Capabilities: {:?}", backend.capabilities());
    if availability != ModelAvailability::Available {
        return Err("Apple model is unavailable".into());
    }
    let response = {
        use std::future::Future;
        use std::pin::pin;
        use std::sync::Arc;
        use std::task::{Context, Poll, Wake, Waker};
        struct ThreadWaker(std::thread::Thread);
        impl Wake for ThreadWaker {
            fn wake(self: Arc<Self>) {
                self.0.unpark();
            }
        }
        let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
        let mut cx = Context::from_waker(&waker);
        let mut fut = pin!(backend.complete("日本語で短く挨拶してください。"));
        loop {
            match fut.as_mut().poll(&mut cx) {
                Poll::Ready(out) => break out,
                Poll::Pending => std::thread::park(),
            }
        }
    }?;
    println!("{response}");
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {}
