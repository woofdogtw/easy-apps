//! Requests to Google and Microsoft.

use crate::{Config, Error, Result};
use reqwest::{
    Client, RequestBuilder, StatusCode, Url,
    header::{HeaderMap, LOCATION},
};
use rustls::{ClientConfig, crypto::CryptoProvider};
use rustls_platform_verifier::BuilderVerifierExt as _;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{error::Error as _, sync::Arc, time::Duration};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// Only for requests without a file. Those take as long as they take, and the user can cancel.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Deprecated for not having post-quantum algorithms. The provider that has them needs a C compiler
/// and more tools to build.
pub fn crypto() -> Arc<CryptoProvider> {
    #[allow(deprecated)]
    Arc::new(rustls::crypto::ring::default_provider())
}

#[derive(Clone)]
pub struct Http {
    pub client: Client,
    test_server: Option<String>,
}

impl Http {
    pub fn new(config: &Config) -> Result<Self> {
        let failed = |e: rustls::Error| Error::Connect(e.to_string());
        let tls = ClientConfig::builder_with_provider(crypto())
            .with_safe_default_protocol_versions()
            .map_err(failed)?
            .with_platform_verifier()
            .map_err(failed)?
            .with_no_client_auth();
        let mut client = Client::builder()
            .tls_backend_preconfigured(tls)
            .connect_timeout(CONNECT_TIMEOUT);
        if config.test_server.is_some() {
            client = client.no_proxy();
        } else {
            client = client.https_only(true);
        }
        Ok(Self {
            client: client.build().map_err(failure)?,
            test_server: config.test_server.clone(),
        })
    }

    /// Tests have one server for all hosts, so there the host becomes the first folder.
    pub fn url(&self, url: &str) -> Url {
        let replaced = match (&self.test_server, url.strip_prefix("https://")) {
            (Some(server), Some(rest)) => format!("{server}/{rest}"),
            _ => url.into(),
        };
        Url::parse(&replaced).expect("only used with constants")
    }
}

/// A complete answer, which may also be an error.
pub struct Reply {
    pub status: StatusCode,
    headers: HeaderMap,
    pub body: Vec<u8>,
}

/// For requests with small answers.
pub async fn ask(request: RequestBuilder) -> Result<Reply> {
    transfer(request.timeout(TIMEOUT)).await
}

/// For requests that send or receive a file.
pub async fn transfer(request: RequestBuilder) -> Result<Reply> {
    let response = request.send().await.map_err(failure)?;
    Ok(Reply {
        status: response.status(),
        headers: response.headers().clone(),
        body: response.bytes().await.map_err(failure)?.into(),
    })
}

impl Reply {
    pub fn success(self) -> Result<Self> {
        if self.status.is_success() {
            Ok(self)
        } else {
            Err(refusal(self.status, &self.body))
        }
    }

    pub fn json<T: DeserializeOwned>(self) -> Result<T> {
        let reply = self.success()?;
        serde_json::from_slice(&reply.body).map_err(|e| Error::Refused(e.to_string()))
    }

    pub fn location(&self) -> Option<&str> {
        self.headers.get(LOCATION)?.to_str().ok()
    }
}

/// The address is left out, because it may be secret.
fn failure(error: reqwest::Error) -> Error {
    let error = error.without_url();
    let connecting = error.is_connect();
    // The outer errors only tell that sending has failed.
    let mut reason = error.source();
    while let Some(inner) = reason.and_then(|e| e.source()) {
        reason = Some(inner);
    }
    let text = reason.map_or_else(|| error.to_string(), ToString::to_string);
    if connecting {
        Error::Connect(text)
    } else {
        Error::Network(text)
    }
}

/// Both services put the details in different places, and the login has yet another format.
fn refusal(status: StatusCode, body: &[u8]) -> Error {
    let body: Value = serde_json::from_slice(body).unwrap_or_default();
    let error = &body["error"];
    let login = error.as_str();
    let logged_out = match login {
        Some(code) => matches!(
            code,
            "invalid_grant" | "interaction_required" | "login_required" | "consent_required"
        ),
        None => status == StatusCode::UNAUTHORIZED,
    };
    if logged_out {
        return Error::LoggedOut;
    }
    let codes = [&error["code"], &error["errors"][0]["reason"]];
    let is_full = |code: &&Value| matches!(code.as_str(), Some("storageQuotaExceeded"));
    if status == StatusCode::INSUFFICIENT_STORAGE || codes.iter().any(is_full) {
        return Error::Full;
    }
    let texts = [
        error["message"].as_str(),
        body["error_description"].as_str(),
    ];
    let text = texts.into_iter().flatten().chain(login).next();
    // Microsoft adds lines with numbers that only help its own support.
    let text = text.and_then(|t| t.lines().next()).unwrap_or_default();
    Error::Refused(format!("{status} {text}").trim_end().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_refusals() {
        let refused = |status, body: &str| {
            refusal(StatusCode::from_u16(status).unwrap(), body.as_bytes()).to_string()
        };
        let logged_out = Error::LoggedOut.to_string();
        assert_eq!(refused(400, r#"{"error": "invalid_grant"}"#), logged_out);
        let expired = r#"{"error": {"code": "InvalidAuthenticationToken", "message": "x"}}"#;
        assert_eq!(refused(401, expired), logged_out);
        let client = r#"{"error": "invalid_client", "error_description": "Wrong.\r\nTrace: 1"}"#;
        assert!(refused(401, client).ends_with("401 Unauthorized Wrong."));
        let full = r#"{"error": {"code": 403, "errors": [{"reason": "storageQuotaExceeded"}]}}"#;
        assert_eq!(refused(403, full), Error::Full.to_string());
        assert_eq!(refused(507, ""), Error::Full.to_string());
        let disabled = r#"{"error": {"code": 403, "message": "The API is disabled."}}"#;
        assert!(refused(403, disabled).ends_with("403 Forbidden The API is disabled."));
        assert!(refused(502, "<html>").ends_with("502 Bad Gateway"));
    }
}
