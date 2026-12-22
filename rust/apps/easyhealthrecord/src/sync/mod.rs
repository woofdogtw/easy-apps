//! Synchronizing one file with a remote host. See section 8 of `doc/easyhealthrecord/rust-spec.md`.
//!
//! Nothing here depends on the UI or on what the file contains: `Format` has the few functions that
//! know about the content.

pub mod background;
pub mod config;
mod decide;
mod engine;
mod gate;
mod http;
pub mod oauth;
mod remote;
pub mod secret;
mod state;
mod task;
mod veil;

pub use config::{Config, Method};
pub use decide::{Question, Stamp};
pub use engine::{Outcome, Step};
pub use task::{Answer, Message, Sync, Task, start};

use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot connect: {0}")]
    Connect(String),
    /// The user has asked for encryption, so it must not go on without it.
    #[error("the server does not support TLS: {0}")]
    NoTls(String),
    #[error("wrong user name or password")]
    Login,
    /// The service does not accept the token any more.
    #[error("not logged in any more")]
    LoggedOut,
    /// The user did not allow the access in the browser.
    #[error("the access was not allowed")]
    Denied,
    #[error("the identity of the server is not trusted")]
    Untrusted(Identity),
    #[error("cannot read the key file: {0}")]
    KeyFile(String),
    #[error("the passphrase of the key file is missing or wrong")]
    Passphrase,
    #[error("the remote folder does not exist")]
    Folder,
    /// Google Drive allows that, but nobody knows which one is meant.
    #[error("there are several folders with the name {0}")]
    SeveralFolders(String),
    /// Only for a new local file, which has nothing to upload.
    #[error("there is no remote file {0}")]
    Missing(String),
    #[error("the connection was interrupted: {0}")]
    Network(String),
    #[error("the server refused: {0}")]
    Refused(String),
    #[error("there is no space left")]
    Full,
    #[error("the uploaded file differs")]
    Damaged,
    #[error("the remote file is not a valid database")]
    RemoteInvalid,
    #[error("the local file is not a valid database")]
    LocalInvalid,
    #[error("the local file has changed meanwhile")]
    LocalChanged,
    #[error("local file: {0}")]
    Local(String),
    /// The user has decided to leave both sides as they are.
    #[error("stopped by the user")]
    Stopped(Question),
}

impl Error {
    pub fn local(error: impl std::fmt::Display) -> Self {
        Self::Local(error.to_string())
    }

    /// Whether changing the settings may help.
    pub fn is_about_settings(&self) -> bool {
        matches!(
            self,
            Self::Connect(_)
                | Self::NoTls(_)
                | Self::Login
                | Self::KeyFile(_)
                | Self::Passphrase
                | Self::Folder
                | Self::Missing(_)
        )
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Who the server claims to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// The name under which the fingerprint is remembered.
    pub server: String,
    pub fingerprint: String,
    /// What was trusted until now, if it was something else.
    pub previous: Option<String>,
}

/// The functions that know the file format.
#[derive(Clone, Copy)]
pub struct Format {
    /// The newest version that this program can open.
    pub version: i64,
    /// `None` when the file has another format.
    pub inspect: fn(&Path) -> std::result::Result<Option<Stamp>, String>,
    /// Copies a file that may be in use.
    pub copy: fn(from: &Path, to: &Path) -> std::result::Result<(), String>,
    /// Sets the time of the last change.
    pub stamp: fn(&Path, last_modify: i64) -> std::result::Result<(), String>,
}
