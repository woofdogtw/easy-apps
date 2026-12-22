//! Synchronizing one file with a remote host. See chapter 10 of `doc/easyvocabook/rust-spec.md`.
//!
//! Nothing here depends on the UI or on what the file contains: `vocab::merge` compares and merges
//! the content, and `Format` has the functions for that.
//!
//! The settings, passwords, logging in and connections are shared by all Easy apps, in the crate
//! `easy-sync` (`rust/crates/sync`).

mod decide;
mod engine;
mod state;
mod task;

pub use crate::vocab::merge::{Merged, Side, Stamp};
pub use decide::Question;
pub use easy_sync::{
    Config, Error, Identity, Method, Result, background, config, gate, oauth, remote, secret, veil,
};
pub use engine::{Outcome, Step};
pub use task::{Answer, Message, Sync, Task, start};

use std::path::Path;

/// The functions that know the file format.
#[derive(Clone, Copy)]
pub struct Format {
    /// The newest version that this program can open.
    pub version: i64,
    /// `None` when the file has another format.
    pub inspect: fn(&Path) -> std::result::Result<Option<Stamp>, String>,
    /// Copies a file that may be in use.
    pub copy: fn(from: &Path, to: &Path) -> std::result::Result<(), String>,
    /// See `vocab::merge::merge`.
    pub merge: fn(
        local: &Path,
        remote: &Path,
        out: &Path,
        words: Side,
        renew: bool,
    ) -> std::result::Result<Merged, String>,
}

/// Tells the shared code how this program is known to Google and Microsoft, from what `build.rs`
/// has hidden in the program. Called once when the program starts.
pub fn register_clients() {
    macro_rules! built_in {
        ($name:literal) => {
            option_env!(concat!("HIDDEN_", $name))
                .and_then(|hidden| veil::reveal(const { veil::tag($name) }, hidden))
        };
    }
    oauth::register(oauth::Clients {
        google_id: built_in!("SYNC_GOOGLE_CLIENT_ID"),
        google_secret: built_in!("SYNC_GOOGLE_CLIENT_SECRET"),
        microsoft_id: built_in!("SYNC_MICROSOFT_CLIENT_ID"),
    });
}
