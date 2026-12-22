//! Runs network code on a thread of its own, so that it can be cancelled at once.
//!
//! Dropping a future is not enough: some libraries keep their connection in a task of their own,
//! which goes on when sending is stuck. So each thread has its own runtime, which closes all
//! sockets when it is dropped.

use crate::{Error, Result};
use std::thread;
use tokio::{runtime::Builder, sync::oneshot};

/// Dropping it cancels the work and closes the connections at once.
pub struct Background {
    _cancel: oneshot::Sender<()>,
}

/// Hands the result to `done`, unless it was cancelled.
pub fn start<T, F: Future<Output = Result<T>>>(
    work: impl FnOnce() -> F + Send + 'static,
    done: impl FnOnce(Result<T>) + Send + 'static,
) -> Background {
    let (cancel, cancelled) = oneshot::channel::<()>();
    thread::spawn(move || {
        let runtime = match Builder::new_current_thread().enable_all().build() {
            Ok(runtime) => runtime,
            Err(e) => return done(Err(Error::local(e))),
        };
        let result = runtime.block_on(async {
            tokio::select! {
                result = work() => Some(result),
                _ = cancelled => None,
            }
        });
        // Does not wait for things like a name lookup.
        runtime.shutdown_background();
        if let Some(result) = result {
            done(result);
        }
    });
    Background { _cancel: cancel }
}
