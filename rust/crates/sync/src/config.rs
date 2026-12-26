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

    /// The ways of synchronizing that can start at once, in the order of the options: complete,
    /// and logged in to the clouds.
    pub fn ready(&self) -> Vec<Method> {
        let ready = |method: &Method| match method {
            Method::Google => self.can_log_in(*method) && !self.google.account.id.is_empty(),
            Method::OneDrive => self.can_log_in(*method) && !self.onedrive.account.id.is_empty(),
            Method::Off => false,
            Method::Ftp => !self.ftp.host.is_empty() && !self.ftp.user.is_empty(),
            Method::Sftp => !self.sftp.host.is_empty() && !self.sftp.user.is_empty(),
        };
        let all = [Method::Ftp, Method::Sftp, Method::Google, Method::OneDrive];
        all.into_iter().filter(ready).collect()
    }

    fn can_log_in(&self, method: Method) -> bool {
        oauth::is_available(self, method)
    }

    /// Changes to the next way of synchronizing that is ready, or the previous one, around the
    /// ends. Stays when there is no other. Returns whether it has changed.
    pub fn turn(&mut self, next: bool) -> bool {
        let ready = self.ready();
        let Some(&last) = ready.last() else {
            return false;
        };
        let to = match ready.iter().position(|m| *m == self.method) {
            Some(i) if next => ready[(i + 1) % ready.len()],
            Some(i) => ready[(i + ready.len() - 1) % ready.len()],
            None if next => ready[0],
            None => last,
        };
        let changed = to != self.method;
        self.method = to;
        changed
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ftp_and_sftp() -> Config {
        let mut config = Config::default();
        config.ftp.host = "ftp.example.com".into();
        config.ftp.user = "me".into();
        config.sftp.host = "sftp.example.com".into();
        config.sftp.user = "me".into();
        config
    }

    #[test]
    fn turns_around_the_ready_ones() {
        let mut config = ftp_and_sftp();
        assert!(config.turn(true), "from off to the first");
        assert_eq!(config.method, Method::Ftp);
        assert!(config.turn(true));
        assert_eq!(config.method, Method::Sftp);
        assert!(config.turn(true), "around the end");
        assert_eq!(config.method, Method::Ftp);
        assert!(config.turn(false), "around the start");
        assert_eq!(config.method, Method::Sftp);
    }

    #[test]
    fn skips_what_is_not_ready() {
        let mut config = ftp_and_sftp();
        config.sftp.user.clear();
        // Not logged in, even if the program could log in.
        config.google.folder = "Books".into();
        config.method = Method::Ftp;
        assert!(!config.turn(true), "it stays on the only one");
        assert_eq!(config.method, Method::Ftp);
        config.ftp.host.clear();
        assert!(!config.turn(false), "there is nothing to change to");
        assert_eq!(config.ready(), []);
    }
}
