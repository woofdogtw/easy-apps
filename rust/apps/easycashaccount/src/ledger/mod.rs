//! The ledger: database access, search, statistics and CSV. It does not depend on any UI crate.
//!
//! Errors are types only; the UI turns them into texts in the current language.

pub mod csv;
pub mod date;
pub mod db;
pub mod files;
pub mod money;
pub mod search;
pub mod stats;

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub use date::Date;
pub use db::{Access, Database, Info};
pub use money::Money;

/// The values are those of the `in_out` column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Income = 0,
    Expense = 1,
    Budget = 2,
}

impl Kind {
    pub fn from_db(n: i64) -> Option<Self> {
        match n {
            0 => Some(Self::Income),
            1 => Some(Self::Expense),
            2 => Some(Self::Budget),
            _ => None,
        }
    }
}

/// The content of a transaction, without its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub date: Date,
    pub type_name: String,
    pub kind: Kind,
    /// The stored value, which may have more than three decimals. When a transaction is modified
    /// without touching the amount, pass this value back unchanged.
    pub money: Money,
    pub descript: String,
    pub location: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    /// Unix time of creation, and the only key.
    pub no: i64,
    pub entry: Entry,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sqlite(rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("not an Easy Cash Account database")]
    NotLedger,
    #[error("database version {0} is newer than this program")]
    TooNew(i64),
    #[error("the database is read-only")]
    ReadOnly,
    #[error("cancelled")]
    Cancelled,
    #[error("not found")]
    NotFound,
    #[error("the type name is empty")]
    EmptyType,
    #[error("the type already exists")]
    TypeExists,
    #[error("the type is used by {0} transactions")]
    TypeInUse(u64),
    #[error("transaction {0} has invalid data")]
    BadTransaction(i64),
    #[error("the file already exists")]
    FileExists,
    #[error("the source and the destination are the same file")]
    SameFile,
    #[error("invalid file name: {0:?}")]
    FileName(#[from] files::NameError),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        // Only `Cancel` interrupts SQLite.
        match db::error_code(&e) {
            Some(rusqlite::ErrorCode::OperationInterrupted) => Self::Cancelled,
            _ => Self::Sqlite(e),
        }
    }
}

/// Lets the UI thread tell background work to stop.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }
}
