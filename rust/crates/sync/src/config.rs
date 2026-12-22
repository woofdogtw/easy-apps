//! What the user has set up. Passwords are not part of it.

use crate::{oauth, secret::Place};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub method: Method,
    pub ftp: Ftp,
    pub sftp: Sftp,
    pub google: Cloud,
    pub onedrive: Cloud,
    /// Where passwords are kept.
    pub secrets: Place,
    /// Stands in for a server in tests; there is no way to choose it in the program.
    #[serde(skip)]
    pub test_folder: Option<PathBuf>,
    /// The address of a server that stands in for Google and Microsoft, also only in tests.
    #[serde(skip)]
    pub test_server: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    #[default]
    Off,
    Ftp,
    Sftp,
    Google,
    OneDrive,
}

impl Method {
    /// Whether the user logs in with a browser. What is kept instead of a password is a token.
    pub fn is_cloud(self) -> bool {
        matches!(self, Self::Google | Self::OneDrive)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tls {
    #[default]
    Explicit,
    Implicit,
    /// Everything is sent in plain text.
    Off,
}

impl Tls {
    pub fn port(self) -> u16 {
        match self {
            Self::Implicit => 990,
            Self::Explicit | Self::Off => 21,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ftp {
    pub host: String,
    pub port: u16,
    pub tls: Tls,
    pub user: String,
    pub folder: String,
}

impl Default for Ftp {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: Tls::default().port(),
            tls: Tls::default(),
            user: String::new(),
            folder: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sftp {
    pub host: String,
    pub port: u16,
    pub user: String,
    /// Logs in with this private key instead of a password. The file stays where it is.
    pub key: Option<PathBuf>,
    pub folder: String,
}

impl Default for Sftp {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 22,
            user: String::new(),
            key: None,
            folder: String::new(),
        }
    }
}

/// Google Drive or OneDrive.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cloud {
    pub account: Account,
    pub folder: String,
}

/// Who has logged in. Empty when nobody has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Account {
    /// Never changes, unlike the name.
    pub id: String,
    /// The mail address if it is known, to show it to the user.
    pub name: String,
}

impl Config {
    /// Whether there is enough to connect to a server. The program asks for logins when it needs
    /// them.
    pub fn is_complete(&self) -> bool {
        match self.method {
            Method::Google | Method::OneDrive => oauth::is_available(self, self.method),
            Method::Off => false,
            Method::Ftp => !self.ftp.host.is_empty() && !self.ftp.user.is_empty(),
            Method::Sftp => !self.sftp.host.is_empty() && !self.sftp.user.is_empty(),
        }
    }

    /// The server without the folder. Fingerprints and passwords belong to it.
    pub fn server(&self) -> String {
        match self.method {
            Method::Off => String::new(),
            Method::Ftp => format!("ftp://{}:{}", self.ftp.host, self.ftp.port),
            Method::Sftp => format!("sftp://{}:{}", self.sftp.host, self.sftp.port),
            Method::Google => "Google Drive".into(),
            Method::OneDrive => "OneDrive".into(),
        }
    }

    fn user(&self) -> &str {
        match self.method {
            Method::Off => "",
            Method::Ftp => &self.ftp.user,
            Method::Sftp => &self.sftp.user,
            Method::Google => &self.google.account.id,
            Method::OneDrive => &self.onedrive.account.id,
        }
    }

    /// Tells one remote file from all others, to remember when it was synchronized.
    pub fn location(&self, name: &str) -> String {
        let folder = match self.method {
            Method::Off => "",
            Method::Ftp => &self.ftp.folder,
            Method::Sftp => &self.sftp.folder,
            Method::Google => &self.google.folder,
            Method::OneDrive => &self.onedrive.folder,
        };
        let folder = folder.trim_end_matches('/');
        format!("{} {} {folder}/{name}", self.server(), self.user())
    }

    /// The settings of a service that the user logs in to with a browser.
    pub fn cloud_mut(&mut self, method: Method) -> Option<&mut Cloud> {
        match method {
            Method::Google => Some(&mut self.google),
            Method::OneDrive => Some(&mut self.onedrive),
            _ => None,
        }
    }

    pub fn cloud(&self, method: Method) -> Option<&Cloud> {
        match method {
            Method::Google => Some(&self.google),
            Method::OneDrive => Some(&self.onedrive),
            _ => None,
        }
    }

    /// The name under which the password, the passphrase of the key or the token is kept.
    pub fn secret_name(&self) -> String {
        match &self.sftp.key {
            Some(key) if self.method == Method::Sftp => format!("key {}", key.display()),
            // There is only one account, whose name is not known before the login.
            _ if self.method.is_cloud() => self.server(),
            _ => format!("{} {}", self.server(), self.user()),
        }
    }

    /// A key may have no passphrase, but a login always has a password.
    pub fn needs_secret(&self) -> bool {
        match self.method {
            Method::Off => false,
            Method::Ftp | Method::Google | Method::OneDrive => true,
            Method::Sftp => self.sftp.key.is_none(),
        }
    }
}
