//! Lets the user think about cancelling without losing the work, and keeps files from being
//! replaced meanwhile.

use std::sync::{Mutex, MutexGuard, PoisonError};
use tokio::sync::Notify;

#[derive(Debug, Default)]
struct State {
    paused: bool,
    committed: bool,
}

/// Every step passes this gate before it starts.
#[derive(Debug, Default)]
pub struct Gate {
    state: Mutex<State>,
    opened: Notify,
}

impl Gate {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// No further step starts until `resume`. Returns false when it is too late, because files are
    /// being replaced.
    pub fn pause(&self) -> bool {
        let mut state = self.state();
        state.paused = !state.committed;
        state.paused
    }

    pub fn resume(&self) {
        self.state().paused = false;
        self.opened.notify_waiters();
    }

    pub async fn pass(&self) {
        self.enter(false).await;
    }

    /// From here on, `pause` fails.
    pub async fn commit(&self) {
        self.enter(true).await;
    }

    async fn enter(&self, commit: bool) {
        loop {
            // It has to exist before the check, or a `resume` in between would be missed.
            let opened = self.opened.notified();
            tokio::pin!(opened);
            opened.as_mut().enable();
            {
                let mut state = self.state();
                if !state.paused {
                    state.committed |= commit;
                    return;
                }
            }
            opened.await;
        }
    }
}
