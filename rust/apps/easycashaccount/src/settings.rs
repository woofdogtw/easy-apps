//! Where files are kept, and the settings of the user.
//!
//! This is the only place that decides on paths, see section 2 of
//! `doc/easycashaccount/rust-spec.md`.

use crate::{store, sync::Config};
use serde::{Deserialize, Serialize};
use std::{
    env, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct Paths {
    pub databases: PathBuf,
    /// Files that were replaced by a synchronization.
    pub backups: PathBuf,
    pub sync_state: PathBuf,
    /// Passwords, only if there is no better place for them.
    pub credentials: PathBuf,
    pub temp: PathBuf,
    settings: PathBuf,
}

impl Paths {
    /// The folders of the current user. `None` when the system does not tell where they are.
    pub fn of_user() -> Option<Self> {
        let (data, config) = roots()?;
        Some(Self::new(&data, &config))
    }

    pub fn new(data: &Path, config: &Path) -> Self {
        Self {
            databases: data.join("databases"),
            backups: data.join("backups"),
            sync_state: data.join("sync-state.json"),
            credentials: config.join("credentials.json"),
            // In the same place as the databases, so that nobody else can read the copies.
            temp: data.join("temp"),
            settings: config.join("settings.json"),
        }
    }
}

#[cfg(windows)]
fn roots() -> Option<(PathBuf, PathBuf)> {
    let local = folder("LOCALAPPDATA")?;
    let root = match package_family() {
        Some(family) => local.join("Packages").join(family).join("LocalState"),
        None => local.join("EasyCashAccount"),
    };
    Some((root.clone(), root))
}

/// The identity given by the Microsoft Store package, if the program runs from one.
#[cfg(windows)]
fn package_family() -> Option<String> {
    use windows_sys::Win32::Storage::Packaging::Appx::{
        GetCurrentPackageFamilyName, PACKAGE_FAMILY_NAME_MAX_LENGTH,
    };
    let mut name = [0u16; PACKAGE_FAMILY_NAME_MAX_LENGTH as usize + 1];
    let mut length = name.len() as u32;
    // SAFETY: `length` is the size of the buffer, which outlives the call.
    let error = unsafe { GetCurrentPackageFamilyName(&mut length, name.as_mut_ptr()) };
    if error != 0 {
        return None;
    }
    // The length includes the terminating null.
    let name = name.get(..(length as usize).checked_sub(1)?)?;
    String::from_utf16(name).ok()
}

#[cfg(not(windows))]
fn roots() -> Option<(PathBuf, PathBuf)> {
    let home = folder("HOME");
    let root = |variable, default| {
        folder(variable)
            .or_else(|| Some(home.as_ref()?.join(default)))
            .map(|p| p.join("easycashaccount"))
    };
    Some((
        root("XDG_DATA_HOME", ".local/share")?,
        root("XDG_CONFIG_HOME", ".config")?,
    ))
}

/// Relative paths are ignored, as the XDG specification demands.
fn folder(variable: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// The colors of the program.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// Those of the system, also when they change.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The language of the texts, such as `zh-TW`. Empty for the one of the system.
    pub language: String,
    pub appearance: Appearance,
    /// Whether the dialog stays open for another transaction after saving.
    pub keep_adding: bool,
    /// The same for the dialog that creates transaction types.
    pub keep_adding_types: bool,
    pub sync: Config,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: String::new(),
            appearance: Appearance::System,
            keep_adding: true,
            keep_adding_types: true,
            sync: Config::default(),
        }
    }
}

impl Settings {
    /// Missing or damaged settings are replaced by the defaults.
    pub fn load(paths: &Paths) -> Self {
        store::read(&paths.settings)
    }

    pub fn save(&self, paths: &Paths) -> io::Result<()> {
        store::write(&paths.settings, self)
    }
}
