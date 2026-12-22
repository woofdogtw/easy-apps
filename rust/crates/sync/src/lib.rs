//! Everything that the Easy apps need to synchronize a file with a remote host: the settings, the
//! passwords and tokens, logging in with the browser, and the connections. What the file contains,
//! and so what to do with it, is up to each app. See section 8 of
//! `doc/easycashaccount/rust-spec.md`.

pub mod background;
pub mod config;
pub mod gate;
mod http;
pub mod oauth;
pub mod remote;
pub mod secret;
pub mod store;
pub mod veil;

pub use config::{Config, Method};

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
    /// The files are not meant for each other, such as books of two languages.
    #[error("the files of both sides do not belong together")]
    Incompatible,
    /// The user has decided to leave both sides as they are.
    #[error("stopped by the user")]
    Stopped,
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
