//! The kinds of remote hosts.

mod folder;
mod ftp;
pub mod google;
pub mod onedrive;
mod sftp;

use crate::{Config, Error, Identity, Method, Result, oauth::Session};
use std::time::Duration;

/// For everything before the first transfer. After that the user sees the progress and can cancel.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

/// A folder on a remote host. Names have no path.
#[allow(
    async_fn_in_trait,
    reason = "only the Easy apps use it, each on a runtime of its own"
)]
pub trait Remote {
    /// Connects and logs in, or does it again after a break. It fails with `Untrusted` before it
    /// sends any user name or password, if the server is not trusted.
    async fn connect(&mut self) -> Result<()>;
    /// Accepts a fingerprint for the next `connect`.
    fn trust(&mut self, fingerprint: &str);
    /// `None` if there is no such file.
    async fn download(&mut self, name: &str) -> Result<Option<Vec<u8>>>;
    async fn upload(&mut self, name: &str, content: &[u8]) -> Result<()>;
    /// It is not an error when there is no such file.
    async fn remove(&mut self, name: &str) -> Result<()>;
    /// Gives `from` the name `to`, which may exist already. When it fails, `to` is still there.
    async fn replace(&mut self, from: &str, to: &str) -> Result<()>;
    async fn close(&mut self);
}

/// The host that the user has chosen.
pub enum Any {
    Ftp(ftp::Ftp),
    Sftp(sftp::Sftp),
    Google(google::Google),
    OneDrive(onedrive::OneDrive),
    Folder(folder::Folder),
}

impl Any {
    /// `secret` is the password or token, `trusted` the fingerprint that the user has accepted for
    /// this server before, and `renewed` gets each new token, which has to be kept instead.
    pub fn new(
        config: &Config,
        secret: &str,
        trusted: Option<String>,
        renewed: impl Fn(String) + 'static,
    ) -> Result<Self> {
        if let Some(folder) = &config.test_folder {
            return Ok(Self::Folder(folder::Folder::new(folder)));
        }
        let server = Server {
            name: config.server(),
            secret: secret.into(),
            trusted,
        };
        let session = || Session::new(config, secret, renewed);
        Ok(match config.method {
            Method::Google => Self::Google(google::Google::new(session()?, &config.google.folder)),
            Method::OneDrive => {
                Self::OneDrive(onedrive::OneDrive::new(session()?, &config.onedrive.folder))
            }
            Method::Sftp => Self::Sftp(sftp::Sftp::new(&config.sftp, server)),
            Method::Ftp | Method::Off => Self::Ftp(ftp::Ftp::new(&config.ftp, server)),
        })
    }
}

macro_rules! each {
    ($any:expr, $remote:ident => $call:expr) => {
        match $any {
            Any::Ftp($remote) => $call,
            Any::Sftp($remote) => $call,
            Any::Google($remote) => $call,
            Any::OneDrive($remote) => $call,
            Any::Folder($remote) => $call,
        }
    };
}

impl Remote for Any {
    async fn connect(&mut self) -> Result<()> {
        each!(self, remote => remote.connect().await)
    }

    fn trust(&mut self, fingerprint: &str) {
        each!(self, remote => remote.trust(fingerprint));
    }

    async fn download(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
        each!(self, remote => remote.download(name).await)
    }

    async fn upload(&mut self, name: &str, content: &[u8]) -> Result<()> {
        each!(self, remote => remote.upload(name, content).await)
    }

    async fn remove(&mut self, name: &str) -> Result<()> {
        each!(self, remote => remote.remove(name).await)
    }

    async fn replace(&mut self, from: &str, to: &str) -> Result<()> {
        each!(self, remote => remote.replace(from, to).await)
    }

    async fn close(&mut self) {
        each!(self, remote => remote.close().await);
    }
}

/// What is needed to log in to a server and to recognize it.
pub struct Server {
    name: String,
    secret: String,
    trusted: Option<String>,
}

impl Server {
    fn untrusted(&self, fingerprint: String) -> Error {
        Error::Untrusted(Identity {
            server: self.name.clone(),
            fingerprint,
            previous: self.trusted.clone(),
        })
    }
}

async fn in_time<T>(connect: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(CONNECT_TIMEOUT, connect)
        .await
        .unwrap_or_else(|_| Err(Error::Connect("timeout".into())))
}

/// The name under which a file is kept while another one takes its place.
fn old_name(name: &str) -> String {
    format!(".{name}.old")
}

/// The names in a path that the user has entered.
fn folders(path: &str) -> impl Iterator<Item = &str> {
    let names = path.split(['/', '\\']).map(str::trim);
    names.filter(|name| !matches!(*name, "" | "." | ".."))
}
