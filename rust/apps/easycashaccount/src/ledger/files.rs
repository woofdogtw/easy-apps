//! Database files: listing, name checks, rename, delete, backup and restore.

use super::{Error, Info, Result, db};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tempfile::TempPath;

const EXTENSION: &str = ".db";
/// File systems allow 255 bytes; some are kept for the prefix of temporary files.
const MAX_NAME_BYTES: usize = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    #[error("empty")]
    Empty,
    /// Contains `\ / : * ? " < > |` or a control character, or starts with `.`.
    #[error("forbidden character")]
    Forbidden,
    /// A device name reserved by Windows, such as `CON`.
    #[error("reserved name")]
    Reserved,
    #[error("too long")]
    TooLong,
}

/// Checks a file name entered by the user and adds `.db` when it is missing.
///
/// The rules are the same on every platform, so that files can be synchronized between them.
pub fn file_name(input: &str) -> std::result::Result<String, NameError> {
    let input = input.trim();
    let stem = match input
        .len()
        .checked_sub(EXTENSION.len())
        .and_then(|i| input.split_at_checked(i))
    {
        Some((stem, ext)) if ext.eq_ignore_ascii_case(EXTENSION) => stem,
        _ => input,
    };
    if stem.is_empty() {
        return Err(NameError::Empty);
    }
    let forbidden = |c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c);
    if stem.starts_with('.') || stem.contains(forbidden) {
        return Err(NameError::Forbidden);
    }
    // Windows rejects `CON.db` and `con.backup.db` too.
    let device = stem
        .split('.')
        .next()
        .unwrap_or(stem)
        .trim_end()
        .to_ascii_uppercase();
    let numbered = |s: &str| {
        matches!(
            s.as_bytes(),
            [b'C', b'O', b'M', b'1'..=b'9'] | [b'L', b'P', b'T', b'1'..=b'9']
        )
    };
    if matches!(&*device, "CON" | "PRN" | "AUX" | "NUL") || numbered(&device) {
        return Err(NameError::Reserved);
    }
    let name = if stem.len() == input.len() {
        format!("{input}{EXTENSION}")
    } else {
        input.into()
    };
    if name.len() > MAX_NAME_BYTES {
        Err(NameError::TooLong)
    } else {
        Ok(name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbFile {
    pub path: PathBuf,
    pub name: String,
    pub info: Info,
}

#[derive(Debug, Default)]
pub struct Listing {
    /// Sorted by file name.
    pub files: Vec<DbFile>,
    /// Files that could not be read, for example damaged or locked ones. Databases of other
    /// programs are skipped silently.
    pub failed: Vec<(String, Error)>,
}

/// Reads all databases of a folder. `progress` gets the number of files read and the total.
pub fn list(folder: &Path, mut progress: impl FnMut(usize, usize)) -> Result<Listing> {
    let names = names(folder)?;
    let mut listing = Listing::default();
    for (i, name) in names.iter().enumerate() {
        progress(i, names.len());
        let path = folder.join(name);
        match db::probe(&path) {
            Ok(Some(info)) => listing.files.push(DbFile {
                path,
                name: name.clone(),
                info,
            }),
            Ok(None) => {}
            Err(e) => listing.failed.push((name.clone(), e)),
        }
    }
    progress(names.len(), names.len());
    Ok(listing)
}

/// The `.db` files of a folder, without temporary files (leading `.`). A missing folder is empty.
fn names(folder: &Path) -> Result<Vec<String>> {
    let entries = match fs::read_dir(folder) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let is_db = name.to_ascii_lowercase().ends_with(EXTENSION) && !name.starts_with('.');
        if is_db && entry.path().is_file() {
            names.push(name);
        }
    }
    names.sort_by_cached_key(|n| (n.to_lowercase(), n.clone()));
    Ok(names)
}

/// Whether the folder has this file name. Case-insensitive, because Windows is and the file may be
/// synchronized to it.
pub fn exists(folder: &Path, name: &str) -> Result<bool> {
    let name = name.to_lowercase();
    Ok(names(folder)?.iter().any(|n| n.to_lowercase() == name))
}

/// Renames and returns the new path. `name` must come from `file_name`.
pub fn rename(path: &Path, name: &str) -> Result<PathBuf> {
    let folder = path.parent().ok_or(Error::NotFound)?;
    let old = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let only_case = old.to_lowercase() == name.to_lowercase();
    if !only_case && exists(folder, name)? {
        return Err(Error::FileExists);
    }
    // Let SQLite handle a journal left by a crash first: it is matched by file name.
    db::probe(path)?;
    let to = folder.join(name);
    fs::rename(path, &to)?;
    Ok(to)
}

pub fn delete(path: &Path) -> Result<()> {
    fs::remove_file(path)?;
    // A journal left behind would be applied to a later file of the same name.
    for suffix in ["-journal", "-wal", "-shm"] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        let _ = fs::remove_file(name);
    }
    Ok(())
}

/// Copies a database unchanged, for both backup and restore.
///
/// It writes a temporary file in the target folder and renames it, so a failure neither leaves an
/// incomplete file nor damages the existing one.
/// No other code may modify the source while it is being copied.
pub fn copy(from: &Path, to: &Path, overwrite: bool) -> Result<()> {
    if let (Ok(a), Ok(b)) = (from.canonicalize(), to.canonicalize())
        && a == b
    {
        return Err(Error::SameFile);
    }
    db::probe(from)?.ok_or(Error::NotLedger)?;
    let folder = to.parent().ok_or(Error::NotFound)?;
    let mut temp = tempfile::Builder::new()
        .prefix(".copy-")
        .tempfile_in(folder)?;
    io::copy(&mut fs::File::open(from)?, &mut temp)?;
    temp.as_file().sync_all()?;
    persist(temp.into_temp_path(), to, overwrite)
}

/// Gives a temporary file its final name.
pub(super) fn persist(temp: TempPath, to: &Path, overwrite: bool) -> Result<()> {
    let result = if overwrite {
        temp.persist(to)
    } else {
        temp.persist_noclobber(to)
    };
    result.map_err(|e| match e.error.kind() {
        io::ErrorKind::AlreadyExists => Error::FileExists,
        _ => e.error.into(),
    })
}
