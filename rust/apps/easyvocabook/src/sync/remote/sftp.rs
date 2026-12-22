//! SFTP, with a password or a key file.

use super::{Remote, Server, in_time, old_name};
use crate::sync::{Error, Result, config};
use russh::{
    client::{self, AuthResult, Handle, KeyboardInteractiveAuthResponse as Reply},
    keys::{self, HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate},
};
use russh_sftp::{
    client::{SftpSession, error::Error as SftpError},
    protocol::StatusCode,
};
use std::sync::{Arc, Mutex, PoisonError};
use tokio::io::AsyncWriteExt as _;

/// How long to wait for a single answer, in seconds.
const ANSWER_TIMEOUT: u64 = 30;
/// Some servers ask more than one question, but none asks forever.
const MAX_PROMPTS: usize = 5;

pub struct Sftp {
    config: config::Sftp,
    server: Server,
    session: Option<Session>,
}

struct Session {
    files: SftpSession,
    /// The full path of the folder.
    folder: String,
    ssh: Handle<HostKey>,
}

impl Session {
    fn path(&self, name: &str) -> String {
        format!("{}/{name}", self.folder.trim_end_matches('/'))
    }
}

/// Remembers the key of the server, and accepts only the one that the user trusts.
struct HostKey {
    trusted: Option<String>,
    refused: Arc<Mutex<Option<String>>>,
}

impl client::Handler for HostKey {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        key: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, russh::Error> {
        let fingerprint = match key {
            PublicKeyOrCertificate::PublicKey { key, .. } => {
                key.fingerprint(HashAlg::Sha256).to_string()
            }
            // We never ask for certificates.
            _ => return Ok(false),
        };
        if self.trusted.as_ref() == Some(&fingerprint) {
            return Ok(true);
        }
        let mut refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
        *refused = Some(fingerprint);
        Ok(false)
    }
}

impl Sftp {
    pub fn new(config: &config::Sftp, server: Server) -> Self {
        Self {
            config: config.clone(),
            server,
            session: None,
        }
    }

    fn session(&self) -> Result<&Session> {
        self.session
            .as_ref()
            .ok_or_else(|| Error::Network("not connected".into()))
    }

    async fn open(&self) -> Result<Session> {
        let refused = Arc::new(Mutex::new(None));
        let handler = HostKey {
            trusted: self.server.trusted.clone(),
            refused: refused.clone(),
        };
        let address = (self.config.host.trim(), self.config.port);
        let mut ssh = match client::connect(Default::default(), address, handler).await {
            Ok(ssh) => ssh,
            Err(e) => {
                let mut refused = refused.lock().unwrap_or_else(PoisonError::into_inner);
                return Err(match refused.take() {
                    Some(fingerprint) => self.server.untrusted(fingerprint),
                    None => connecting(e),
                });
            }
        };
        if !self.log_in(&mut ssh).await? {
            return Err(Error::Login);
        }
        let channel = ssh.channel_open_session().await.map_err(connecting)?;
        let subsystem = channel.request_subsystem(true, "sftp").await;
        subsystem.map_err(connecting)?;
        let files = SftpSession::new(channel.into_stream())
            .await
            .map_err(|e| Error::Connect(e.to_string()))?;
        files.set_timeout(ANSWER_TIMEOUT);
        let folder = match self.config.folder.trim() {
            "" => ".",
            folder => folder,
        };
        let folder = match files.canonicalize(folder).await {
            Ok(folder) => folder.to_string(),
            Err(SftpError::Status(_)) => return Err(Error::Folder),
            Err(e) => return Err(Error::Connect(e.to_string())),
        };
        match files.metadata(&*folder).await {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) | Err(SftpError::Status(_)) => return Err(Error::Folder),
            Err(e) => return Err(Error::Connect(e.to_string())),
        }
        Ok(Session { files, folder, ssh })
    }

    async fn log_in(&self, ssh: &mut Handle<HostKey>) -> Result<bool> {
        let user = self.config.user.trim();
        let secret = &self.server.secret;
        if let Some(path) = &self.config.key {
            let passphrase = Some(&**secret).filter(|s| !s.is_empty());
            let key = keys::load_secret_key(path, passphrase).map_err(|e| match e {
                keys::Error::KeyIsEncrypted => Error::Passphrase,
                // A wrong passphrase gives all kinds of errors.
                _ if passphrase.is_some() && path.is_file() => Error::Passphrase,
                e => Error::KeyFile(e.to_string()),
            })?;
            let hash = ssh.best_supported_rsa_hash().await.map_err(connecting)?;
            let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash.flatten());
            let result = ssh.authenticate_publickey(user, key).await;
            return Ok(result.map_err(connecting)?.success());
        }
        let result = ssh.authenticate_password(user, &**secret).await;
        let remaining = match result.map_err(connecting)? {
            AuthResult::Success => return Ok(true),
            AuthResult::Failure {
                remaining_methods, ..
            } => remaining_methods,
        };
        // Some servers only take the password as the answer to a question.
        if !remaining.contains(&russh::MethodKind::KeyboardInteractive) {
            return Ok(false);
        }
        let started = ssh.authenticate_keyboard_interactive_start(user, None);
        let mut reply = started.await.map_err(connecting)?;
        for _ in 0..MAX_PROMPTS {
            let prompts = match reply {
                Reply::Success => return Ok(true),
                Reply::Failure { .. } => return Ok(false),
                Reply::InfoRequest { prompts, .. } => prompts,
            };
            let answers = prompts.iter().map(|_| secret.clone()).collect();
            let answered = ssh.authenticate_keyboard_interactive_respond(answers);
            reply = answered.await.map_err(connecting)?;
        }
        Ok(false)
    }
}

impl Remote for Sftp {
    async fn connect(&mut self) -> Result<()> {
        self.session = None;
        self.session = Some(in_time(self.open()).await?);
        Ok(())
    }

    fn trust(&mut self, fingerprint: &str) {
        self.server.trusted = Some(fingerprint.into());
    }

    async fn download(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
        let session = self.session()?;
        match session.files.read(session.path(name)).await {
            Ok(content) => Ok(Some(content)),
            Err(e) if is_missing(&e) => Ok(None),
            Err(e) => Err(transfer(e)),
        }
    }

    async fn upload(&mut self, name: &str, content: &[u8]) -> Result<()> {
        let session = self.session()?;
        let file = session.files.create(session.path(name)).await;
        let mut file = file.map_err(transfer)?;
        let failed = |e: std::io::Error| Error::Network(e.to_string());
        file.write_all(content).await.map_err(failed)?;
        file.shutdown().await.map_err(failed)
    }

    async fn remove(&mut self, name: &str) -> Result<()> {
        let session = self.session()?;
        match session.files.remove_file(session.path(name)).await {
            Ok(()) | Err(SftpError::Status(_)) => Ok(()),
            Err(e) => Err(transfer(e)),
        }
    }

    async fn replace(&mut self, from: &str, to: &str) -> Result<()> {
        let session = self.session()?;
        let files = &session.files;
        let (from, old) = (session.path(from), session.path(&old_name(to)));
        let to = session.path(to);
        match files.posix_rename(&*from, &*to).await {
            Ok(true) => return Ok(()),
            Ok(false) | Err(SftpError::Status(_)) => {}
            Err(e) => return Err(transfer(e)),
        }
        // The standard command does not replace existing files: move the old one out of the way.
        let _ = files.remove_file(&*old).await;
        match files.rename(&*to, &*old).await {
            Err(e) if !is_missing(&e) => return Err(transfer(e)),
            _ => {}
        }
        if let Err(e) = files.rename(&*from, &*to).await {
            let _ = files.rename(&*old, &*to).await;
            return Err(transfer(e));
        }
        let _ = files.remove_file(&*old).await;
        Ok(())
    }

    async fn close(&mut self) {
        if let Some(session) = self.session.take() {
            let goodbye = session
                .ssh
                .disconnect(russh::Disconnect::ByApplication, "", "");
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), goodbye).await;
        }
    }
}

fn is_missing(error: &SftpError) -> bool {
    matches!(error, SftpError::Status(s) if s.status_code == StatusCode::NoSuchFile)
}

fn connecting(error: russh::Error) -> Error {
    Error::Connect(error.to_string())
}

fn transfer(error: SftpError) -> Error {
    match error {
        SftpError::Status(status) => Error::Refused(format!(
            "{:?}: {}",
            status.status_code, status.error_message
        )),
        other => Error::Network(other.to_string()),
    }
}
