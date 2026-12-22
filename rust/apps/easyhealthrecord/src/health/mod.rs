//! The records: database access, statistics and CSV. It does not depend on any UI crate.
//!
//! Errors are types only; the UI turns them into texts in the current language.

pub mod csv;
pub mod date;
pub mod db;
pub mod files;
pub mod number;
pub mod stats;

use std::{
    ops::{Index, IndexMut},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub use date::{Date, Moment};
pub use db::{Access, Database, Info};
pub use number::Number;

/// Every kind has a table of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Weight,
    Pressure,
    Glucose,
}

/// One value of a record.
#[derive(Debug, PartialEq, Eq)]
pub struct Field {
    /// The column in the database, which is also the key of the texts.
    pub name: &'static str,
    pub required: bool,
    /// Whether the value has no decimals.
    pub integer: bool,
}

const fn field(name: &'static str) -> Field {
    Field {
        name,
        required: false,
        integer: false,
    }
}

const fn integer(name: &'static str) -> Field {
    Field {
        integer: true,
        ..field(name)
    }
}

const fn required(field: Field) -> Field {
    Field {
        required: true,
        ..field
    }
}

static WEIGHT: [Field; 10] = [
    required(field("weight")),
    field("fat"),
    field("int_fat"),
    field("bmi"),
    field("wc"),
    field("bone"),
    field("muscle"),
    field("water"),
    integer("metabolic"),
    integer("age"),
];
static PRESSURE: [Field; 3] = [
    required(integer("systolic")),
    required(integer("diastolic")),
    integer("pulse"),
];
static GLUCOSE: [Field; 1] = [required(field("glucose"))];

impl Kind {
    pub const ALL: [Self; 3] = [Self::Weight, Self::Pressure, Self::Glucose];

    pub fn fields(self) -> &'static [Field] {
        match self {
            Self::Weight => &WEIGHT,
            Self::Pressure => &PRESSURE,
            Self::Glucose => &GLUCOSE,
        }
    }

    /// The key of the texts, and of the names of exported files.
    pub fn name(self) -> &'static str {
        match self {
            Self::Weight => "weight",
            Self::Pressure => "pressure",
            Self::Glucose => "glucose",
        }
    }

    fn table(self) -> &'static str {
        match self {
            Self::Weight => "db_body_weight",
            Self::Pressure => "db_blood_pressure",
            Self::Glucose => "db_blood_glucose",
        }
    }
}

/// When the blood glucose was measured. The values are those of the `meal` column.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Meal {
    #[default]
    Normal = 0,
    Before = 1,
    After = 2,
}

impl Meal {
    pub const ALL: [Self; 3] = [Self::Normal, Self::Before, Self::After];

    fn from_db(n: i64) -> Option<Self> {
        Self::ALL.into_iter().find(|m| *m as i64 == n)
    }
}

/// The content of a record, without its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub time: Moment,
    /// In the order of the fields of the kind; 0 is not measured. They are the stored values, which
    /// may have more decimals than can be entered. When a record is modified without touching a
    /// value, pass it back unchanged.
    pub values: Vec<Number>,
    /// Only for the blood glucose.
    pub meal: Meal,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// Unix time of creation, and the only key within its kind.
    pub id: i64,
    pub entry: Entry,
}

/// One thing for each kind, for example all records of a database.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ByKind<T>(pub [T; 3]);

impl<T> Index<Kind> for ByKind<T> {
    type Output = T;

    fn index(&self, kind: Kind) -> &T {
        &self.0[kind as usize]
    }
}

impl<T> IndexMut<Kind> for ByKind<T> {
    fn index_mut(&mut self, kind: Kind) -> &mut T {
        &mut self.0[kind as usize]
    }
}

pub type Records = ByKind<Vec<Record>>;

impl Records {
    pub fn count(&self) -> usize {
        self.0.iter().map(Vec::len).sum()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sqlite(rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("not an Easy Health Record database")]
    NotOurs,
    #[error("database version {0} is newer than this program")]
    TooNew(i64),
    #[error("the database is read-only")]
    ReadOnly,
    #[error("cancelled")]
    Cancelled,
    #[error("not found")]
    NotFound,
    #[error("record {0} has invalid data")]
    BadRecord(i64),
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
