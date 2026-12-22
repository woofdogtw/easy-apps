//! Where passwords and tokens are kept: Windows Credential Manager, the Secret Service of Linux, or
//! if that is missing, a file or only the memory.
//!
//! This uses `keyring-core` directly, because `keyring` looks for the Secret Service only once. So
//! trying again after installing one would not work.

use crate::store;
use keyring_core::{Entry, Error, get_default_store, set_default_store};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::ErrorKind,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    #[default]
    System,
    /// Not encrypted, but only the user can read it.
    File,
    /// Forgotten when the program ends.
    Session,
}

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    /// This computer has no place for passwords.
    #[error("no keyring: {0}")]
    Missing(String),
    /// There is one, but for example the user did not unlock it.
    #[error("{0}")]
    Refused(String),
}

/// The calls may wait for the user to unlock the keyring, so do not use them in the UI thread.
#[derive(Clone)]
pub struct Secrets {
    service: &'static str,
    file: PathBuf,
    session: Arc<Mutex<HashMap<String, String>>>,
    has_system: bool,
}

impl Secrets {
    pub fn new(service: &'static str, file: PathBuf) -> Self {
        Self {
            service,
            file,
            session: Arc::default(),
            has_system: true,
        }
    }

    /// Behaves as if the system had no place for passwords. Tests must not use the real one.
    pub fn without_system(self) -> Self {
        Self {
            has_system: false,
            ..self
        }
    }

    fn session(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn file(&self) -> BTreeMap<String, String> {
        store::read(&self.file)
    }

    /// Keeps a password until the program ends, whatever happens to the other places.
    pub fn remember(&self, name: &str, secret: &str) {
        self.session().insert(name.into(), secret.into());
    }

    pub fn forget(&self, name: &str) {
        self.session().remove(name);
    }

    pub fn save(&self, place: Place, name: &str, secret: &str) -> Result<(), Failure> {
        self.remember(name, secret);
        self.move_to(place)
    }

    /// Keeps all known passwords in this place from now on, and not in the file any more.
    pub fn move_to(&self, place: Place) -> Result<(), Failure> {
        let mut all = self.file();
        all.extend(self.session().clone());
        match place {
            Place::File => return store::write(&self.file, &all).map_err(refused),
            Place::System => {
                if !self.has_system {
                    return Err(Failure::Missing("switched off".into()));
                }
                system::save(self.service, &all)?;
            }
            Place::Session => self.session().extend(all),
        }
        match fs::remove_file(&self.file) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(refused(e)),
            _ => Ok(()),
        }
    }

    /// Nobody will need this password again. It is no problem if that fails.
    pub fn delete(&self, place: Place, name: &str) {
        self.forget(name);
        if place == Place::System && self.has_system {
            let _ = system::delete(self.service, name);
        }
        let mut all = self.file();
        if all.remove(name).is_some() {
            let _ = store::write(&self.file, &all);
        }
    }

    /// `None` when it was never saved, or cannot be read now.
    pub fn load(&self, place: Place, name: &str) -> Option<String> {
        if let Some(secret) = self.session().get(name) {
            return Some(secret.clone());
        }
        let secret = self.stored(place, name)?;
        self.remember(name, &secret);
        Some(secret)
    }

    /// Like `load`, but only what will still be there after the program has ended, unless the user
    /// does not want that.
    pub fn stored(&self, place: Place, name: &str) -> Option<String> {
        match place {
            Place::System if self.has_system => system::load(self.service, name).ok()?,
            Place::System => None,
            Place::File => self.file().remove(name),
            Place::Session => self.session().get(name).cloned(),
        }
    }
}

fn refused(error: impl std::fmt::Display) -> Failure {
    Failure::Refused(error.to_string())
}

mod system {
    use super::{BTreeMap, Entry, Error, Failure, get_default_store, refused, set_default_store};

    /// Windows allows 1280 units of UTF-16 for each entry, and tokens may be longer.
    const PART: usize = 600;

    /// Looks for the store again each time until there is one.
    fn connect() -> Result<(), Failure> {
        if get_default_store().is_some() {
            return Ok(());
        }
        let missing = |e: Error| Failure::Missing(e.to_string());
        #[cfg(target_os = "linux")]
        let store = zbus_secret_service_keyring_store::Store::new().map_err(missing)?;
        #[cfg(windows)]
        let store = windows_native_keyring_store::Store::new().map_err(missing)?;
        set_default_store(store);
        Ok(())
    }

    /// Long secrets have several entries.
    fn entry(service: &str, name: &str, part: usize) -> Result<Entry, Failure> {
        let entry = match part {
            0 => Entry::new(service, name),
            _ => Entry::new(service, &format!("{name} ({})", part + 1)),
        };
        entry.map_err(refused)
    }

    /// Deletes this part and the ones after it.
    fn delete_from(service: &str, name: &str, first: usize) -> Result<(), Failure> {
        for part in first.. {
            match entry(service, name, part)?.delete_credential() {
                Ok(()) => {}
                Err(Error::NoEntry) => break,
                Err(e) => return Err(refused(e)),
            }
        }
        Ok(())
    }

    pub fn save(service: &str, secrets: &BTreeMap<String, String>) -> Result<(), Failure> {
        connect()?;
        default_keyring(true)?;
        for (name, secret) in secrets {
            let secret: Vec<_> = secret.chars().collect();
            let mut parts = 0;
            for part in secret.chunks(PART) {
                let text: String = part.iter().collect();
                let saved = entry(service, name, parts)?.set_password(&text);
                saved.map_err(refused)?;
                parts += 1;
            }
            delete_from(service, name, parts)?;
        }
        Ok(())
    }

    pub fn delete(service: &str, name: &str) -> Result<(), Failure> {
        connect()?;
        delete_from(service, name, 0)
    }

    pub fn load(service: &str, name: &str) -> Result<Option<String>, Failure> {
        connect()?;
        if !default_keyring(false)? {
            return Ok(None);
        }
        let mut secret = String::new();
        for part in 0.. {
            match entry(service, name, part)?.get_password() {
                Ok(text) => {
                    secret.push_str(&text);
                    if text.chars().count() < PART {
                        break;
                    }
                }
                Err(Error::NoEntry) if part == 0 => return Ok(None),
                Err(Error::NoEntry) => break,
                Err(e) => return Err(refused(e)),
            }
        }
        Ok(Some(secret))
    }

    /// A keyring that was just installed has no default collection, and the store does not make
    /// one. With `create` the system makes it and asks the user for a password.
    /// Returns whether there is one now.
    #[cfg(target_os = "linux")]
    fn default_keyring(create: bool) -> Result<bool, Failure> {
        use secret_service::{EncryptionType, Error, blocking::SecretService};
        let service = SecretService::connect(EncryptionType::Dh).map_err(refused)?;
        match service.get_default_collection() {
            Ok(_) => Ok(true),
            Err(Error::NoResult) if create => {
                let created = service.create_collection("Default", "default");
                created.map(|_| true).map_err(refused)
            }
            Err(Error::NoResult) => Ok(false),
            Err(e) => Err(refused(e)),
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn default_keyring(_: bool) -> Result<bool, Failure> {
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_passwords_where_the_user_wants() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("credentials.json");
        let new = || Secrets::new("test", file.clone()).without_system();
        let secrets = new();
        let missing = secrets.save(Place::System, "a", "1");
        assert!(matches!(missing, Err(Failure::Missing(_))));
        assert!(!file.exists());
        // The user has entered it, so it works until the program ends.
        assert_eq!(secrets.load(Place::System, "a").as_deref(), Some("1"));
        assert_eq!(new().load(Place::System, "a"), None);

        secrets.move_to(Place::File).unwrap();
        secrets.save(Place::File, "b", "2").unwrap();
        assert_eq!(new().load(Place::File, "a").as_deref(), Some("1"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        secrets.delete(Place::File, "a");
        assert_eq!(secrets.load(Place::File, "a"), None);

        let secrets = new();
        secrets.move_to(Place::Session).unwrap();
        assert!(!file.exists());
        assert_eq!(secrets.load(Place::Session, "b").as_deref(), Some("2"));
    }

    /// Writes to the real keyring, so it has to be asked for. It may open a window to unlock it.
    #[test]
    #[ignore = "uses the keyring of the user"]
    fn uses_the_keyring_of_the_system() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("credentials.json");
        let new = || Secrets::new("EasyHealthRecord test", file.clone());
        new().save(Place::File, "a", "1").unwrap();
        new().save(Place::System, "b", "2").unwrap();
        assert!(!file.exists(), "the keyring is a better place");
        // Tokens are long. A shorter one must not keep the end of the one before.
        for length in [3000, 1200, 700] {
            let token = "x".repeat(length);
            new().save(Place::System, "c", &token).unwrap();
            assert_eq!(new().load(Place::System, "c"), Some(token));
        }
        for (name, secret) in [("a", "1"), ("b", "2"), ("c", &*"x".repeat(700))] {
            assert_eq!(new().load(Place::System, name).as_deref(), Some(secret));
            new().delete(Place::System, name);
            assert_eq!(new().load(Place::System, name), None);
        }
    }
}
