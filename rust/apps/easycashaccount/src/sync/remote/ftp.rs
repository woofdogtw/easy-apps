//! FTP, with or without TLS.

use super::{Remote, Server, in_time, old_name};
use crate::sync::{
    Error, Result,
    config::{self, Tls},
    http,
};
use rustls::{
    DigitallySignedStruct, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use rustls_platform_verifier::Verifier;
use sha2::{Digest as _, Sha256};
use std::sync::{Arc, Mutex, PoisonError};
use suppaftp::{
    FtpError, Mode, Status,
    tokio::{AsyncRustlsConnector, AsyncRustlsFtpStream},
    types::FileType,
};
use tokio::{io::AsyncReadExt as _, net::TcpStream};

pub struct Ftp {
    config: config::Ftp,
    server: Server,
    stream: Option<AsyncRustlsFtpStream>,
}

impl Ftp {
    pub fn new(config: &config::Ftp, server: Server) -> Self {
        Self {
            config: config.clone(),
            server,
            stream: None,
        }
    }

    fn stream(&mut self) -> Result<&mut AsyncRustlsFtpStream> {
        self.stream
            .as_mut()
            .ok_or_else(|| Error::Network("not connected".into()))
    }

    async fn open(&self) -> Result<AsyncRustlsFtpStream> {
        let config = &self.config;
        let host = config.host.trim();
        let stream = TcpStream::connect((host, config.port))
            .await
            .map_err(|e| Error::Connect(e.to_string()))?;
        let is_v6 = stream.peer_addr().is_ok_and(|a| a.is_ipv6());
        let seen = Seen::default();
        let mut ftp = match config.tls {
            Tls::Off => AsyncRustlsFtpStream::connect_with_stream(stream)
                .await
                .map_err(connecting)?,
            Tls::Explicit => {
                let tls = connector(self.server.trusted.clone(), seen.clone())?;
                let plain = AsyncRustlsFtpStream::connect_with_stream(stream)
                    .await
                    .map_err(connecting)?;
                let secure = plain.into_secure(tls, host).await;
                secure.map_err(|e| self.refused_tls(e, &seen))?
            }
            Tls::Implicit => {
                let tls = connector(self.server.trusted.clone(), seen.clone())?;
                #[allow(deprecated)]
                let secure =
                    AsyncRustlsFtpStream::connect_secure_implicit_with_stream(stream, tls, host);
                secure.await.map_err(|e| self.refused_tls(e, &seen))?
            }
        };
        if is_v6 {
            ftp.set_mode(Mode::ExtendedPassive);
        }
        // Servers behind a router often report an address that only works in their own network.
        ftp.set_passive_nat_workaround(true);
        let login = ftp.login(config.user.trim(), &self.server.secret).await;
        login.map_err(|e| match e {
            FtpError::UnexpectedResponse(_) => Error::Login,
            other => connecting(other),
        })?;
        if config.tls == Tls::Implicit {
            // Unlike the explicit mode, this does not encrypt the data connections by itself.
            for command in ["PBSZ 0", "PROT P"] {
                ftp.custom_command(command, &[Status::CommandOk])
                    .await
                    .map_err(|e| Error::NoTls(e.to_string()))?;
            }
        }
        // Not every server knows this, and most that do not use UTF-8 anyway.
        match ftp
            .custom_command("OPTS UTF8 ON", &[Status::CommandOk])
            .await
        {
            Ok(_) | Err(FtpError::UnexpectedResponse(_)) => {}
            Err(e) => return Err(connecting(e)),
        }
        ftp.transfer_type(FileType::Binary)
            .await
            .map_err(connecting)?;
        let folder = config.folder.trim();
        if !folder.is_empty() {
            ftp.cwd(folder).await.map_err(|e| match e {
                FtpError::UnexpectedResponse(_) => Error::Folder,
                other => connecting(other),
            })?;
        }
        Ok(ftp)
    }

    /// Tells a certificate that only the user can accept from other problems.
    fn refused_tls(&self, error: FtpError, seen: &Seen) -> Error {
        if let Some(fingerprint) = seen.take() {
            return self.server.untrusted(fingerprint);
        }
        match error {
            FtpError::UnexpectedResponse(response) => Error::NoTls(response.to_string()),
            other => connecting(other),
        }
    }
}

impl Remote for Ftp {
    async fn connect(&mut self) -> Result<()> {
        self.stream = None;
        self.stream = Some(in_time(self.open()).await?);
        Ok(())
    }

    fn trust(&mut self, fingerprint: &str) {
        self.server.trusted = Some(fingerprint.into());
    }

    async fn download(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
        let ftp = self.stream()?;
        let mut stream = match ftp.retr_as_stream(name).await {
            Ok(stream) => stream,
            Err(FtpError::UnexpectedResponse(response)) => {
                // The same answer may mean that the file must not be read. Taking that for a
                // missing file would overwrite it.
                return match ftp.nlst(None).await {
                    Ok(names) if names.iter().any(|n| is_name(n, name)) => {
                        Err(Error::Refused(response.to_string()))
                    }
                    // Some servers refuse to list an empty folder.
                    Ok(_) | Err(FtpError::UnexpectedResponse(_)) => Ok(None),
                    Err(e) => Err(transfer(e)),
                };
            }
            Err(e) => return Err(transfer(e)),
        };
        let mut content = Vec::new();
        stream
            .read_to_end(&mut content)
            .await
            .map_err(|e| Error::Network(e.to_string()))?;
        stream.finish().await.map_err(transfer)?;
        Ok(Some(content))
    }

    async fn upload(&mut self, name: &str, mut content: &[u8]) -> Result<()> {
        let ftp = self.stream()?;
        ftp.put_file(name, &mut content).await.map_err(transfer)?;
        Ok(())
    }

    async fn remove(&mut self, name: &str) -> Result<()> {
        match self.stream()?.rm(name).await {
            Ok(()) | Err(FtpError::UnexpectedResponse(_)) => Ok(()),
            Err(e) => Err(transfer(e)),
        }
    }

    async fn replace(&mut self, from: &str, to: &str) -> Result<()> {
        let ftp = self.stream()?;
        match ftp.rename(from, to).await {
            Err(FtpError::UnexpectedResponse(_)) => {}
            other => return other.map_err(transfer),
        }
        // This server does not replace existing files: move the old one out of the way.
        let old = old_name(to);
        let _ = ftp.rm(&old).await;
        ftp.rename(to, &old).await.map_err(transfer)?;
        if let Err(e) = ftp.rename(from, to).await {
            let _ = ftp.rename(&*old, to).await;
            return Err(transfer(e));
        }
        let _ = ftp.rm(&old).await;
        Ok(())
    }

    async fn close(&mut self) {
        if let Some(mut ftp) = self.stream.take() {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), ftp.quit()).await;
        }
    }
}

/// Some servers list names with their folder.
fn is_name(listed: &str, name: &str) -> bool {
    listed.trim_end().rsplit(['/', '\\']).next() == Some(name)
}

fn connecting(error: FtpError) -> Error {
    Error::Connect(error.to_string())
}

fn transfer(error: FtpError) -> Error {
    match error {
        FtpError::UnexpectedResponse(response) => Error::Refused(response.to_string()),
        other => Error::Network(other.to_string()),
    }
}

/// The fingerprint of a certificate that was not accepted.
#[derive(Debug, Clone, Default)]
struct Seen(Arc<Mutex<Option<String>>>);

impl Seen {
    fn set(&self, fingerprint: String) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(fingerprint);
    }

    fn take(&self) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// Accepts what the system accepts, and the one certificate that the user trusts.
#[derive(Debug)]
struct Pinned {
    system: Verifier,
    trusted: Option<String>,
    seen: Seen,
}

fn connector(trusted: Option<String>, seen: Seen) -> Result<AsyncRustlsConnector> {
    let failed = |e: rustls::Error| Error::Connect(e.to_string());
    let provider = http::crypto();
    let verifier = Pinned {
        system: Verifier::new(provider.clone()).map_err(failed)?,
        trusted,
        seen,
    };
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(failed)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    Ok(tokio_rustls::TlsConnector::from(Arc::new(config)).into())
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        certificate: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        let fingerprint = fingerprint(certificate);
        if self.trusted.as_ref() == Some(&fingerprint) {
            return Ok(ServerCertVerified::assertion());
        }
        let system = &self.system;
        system
            .verify_server_cert(certificate, intermediates, name, ocsp, now)
            .inspect_err(|_| self.seen.set(fingerprint))
    }

    // Anybody can copy a certificate, so the server has to prove that it has the private key.
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.system
            .verify_tls12_signature(message, certificate, signature)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        self.system
            .verify_tls13_signature(message, certificate, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.system.supported_verify_schemes()
    }
}

/// SHA-256 the way other programs show it, such as `3F:A1:09`.
fn fingerprint(certificate: &[u8]) -> String {
    let digest = Sha256::digest(certificate);
    let bytes: Vec<_> = digest.iter().map(|b| format!("{b:02X}")).collect();
    bytes.join(":")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_listed_names() {
        for listed in ["a.db", "a.db\r", "./a.db", "/home/me/a.db", "C:\\x\\a.db"] {
            assert!(is_name(listed, "a.db"), "{listed}");
        }
        assert!(!is_name("aa.db", "a.db"));
        assert!(!is_name(".a.db", "a.db"));
    }

    #[test]
    fn formats_fingerprints() {
        let text = fingerprint(b"abc");
        assert!(text.starts_with("BA:78:16:BF:"));
        assert_eq!(text.len(), 32 * 3 - 1);
    }
}
