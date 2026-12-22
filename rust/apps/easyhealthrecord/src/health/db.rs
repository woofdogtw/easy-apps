//! The SQLite database; see `doc/schema.md` for the format.
//!
//! A `Database` is open only for the duration of one operation. Files are therefore not locked by
//! this program when they are renamed, backed up or replaced by synchronization, and on Linux no
//! other code releases the locks of SQLite by opening and closing the same file.

use super::{
    ByKind, Cancel, Entry, Error, Field, Kind, Meal, Moment, Record, Records, Result, number,
};
use jiff::Timestamp;
use rusqlite::{
    Connection, ErrorCode, OpenFlags, Row, TransactionBehavior, params, params_from_iter,
    types::Value,
};
use std::{
    collections::HashSet,
    path::Path,
    thread,
    time::{Duration, Instant},
};

const NAME: &str = "Easy Health Record";
pub const VERSION: i64 = 2;

/// How long to wait for a file that another program has locked.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
/// Progress is reported and cancellation checked once per this many rows.
const STEP: usize = 1000;

const SCHEMA: &str = "
CREATE TABLE db_info (
    name TEXT NOT NULL,
    version INTEGER NOT NULL,
    descript TEXT,
    last_modify INTEGER NOT NULL);
CREATE TABLE db_body_weight (
    id INTEGER NOT NULL UNIQUE,
    date INTEGER NOT NULL,
    weight REAL NOT NULL,
    fat REAL NOT NULL,
    int_fat REAL NOT NULL,
    bmi REAL NOT NULL,
    wc REAL NOT NULL,
    bone REAL NOT NULL,
    muscle REAL NOT NULL,
    water REAL NOT NULL,
    metabolic INTEGER NOT NULL,
    age INTEGER NOT NULL,
    comment TEXT,
    PRIMARY KEY(id));
CREATE TABLE db_blood_pressure (
    id INTEGER NOT NULL UNIQUE,
    date INTEGER NOT NULL,
    systolic INTEGER NOT NULL,
    diastolic INTEGER NOT NULL,
    pulse INTEGER NOT NULL,
    comment TEXT,
    PRIMARY KEY(id));
CREATE TABLE db_blood_glucose (
    id INTEGER NOT NULL UNIQUE,
    date INTEGER NOT NULL,
    glucose REAL NOT NULL,
    meal INTEGER NOT NULL,
    comment TEXT,
    PRIMARY KEY(id));
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// An older format.
    ReadOnly,
    ReadWrite,
    /// A format newer than this program. All it can do is ask the user to update.
    TooNew,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub version: i64,
    pub descript: String,
    /// Unix time of the last change. Synchronization uses it to tell which side is newer.
    pub last_modify: i64,
}

impl Info {
    pub fn access(&self) -> Access {
        match self.version {
            VERSION => Access::ReadWrite,
            v if v < VERSION => Access::ReadOnly,
            _ => Access::TooNew,
        }
    }
}

/// Reads the basic data of a file. `None` when it is not a database of this program.
pub fn probe(path: &Path) -> Result<Option<Info>> {
    match connect(path).and_then(|conn| read_info(&conn)) {
        Err(Error::Sqlite(e)) if error_code(&e) == Some(ErrorCode::NotADatabase) => Ok(None),
        other => other,
    }
}

/// No `CREATE`: a missing file is an error. Opening for writing does not change the file, but lets
/// SQLite roll back a write that was cut off by a crash. Read-only files fall back to read-only
/// mode.
fn connect(path: &Path) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags)?;
    conn.busy_timeout(BUSY_TIMEOUT)?;
    Ok(conn)
}

fn read_info(conn: &Connection) -> Result<Option<Info>> {
    let row = conn.query_row("SELECT name, version FROM db_info LIMIT 1", [], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
    });
    let version = match row {
        Ok((name, version)) if name == NAME => version,
        Ok(_) | Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(rusqlite::Error::InvalidColumnType(..)) => return Ok(None),
        // The table or column is missing. Other errors, such as locks and I/O, must be reported as
        // they are.
        Err(e) if error_code(&e) == Some(ErrorCode::Unknown) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let rest = conn.query_row(
        "SELECT descript, last_modify FROM db_info LIMIT 1",
        [],
        |r| Ok((text(r, 0)?, r.get(1)?)),
    );
    let (descript, last_modify) = match rest {
        Ok(v) => v,
        // A future version may have changed these columns.
        Err(_) if version > VERSION => Default::default(),
        Err(e) => return Err(e.into()),
    };
    Ok(Some(Info {
        version,
        descript,
        last_modify,
    }))
}

/// Errors while preparing SQL (such as a missing table) are a separate variant that
/// `sqlite_error_code` does not handle.
pub(super) fn error_code(e: &rusqlite::Error) -> Option<ErrorCode> {
    match e {
        rusqlite::Error::SqlInputError { error, .. } => Some(error.code),
        _ => e.sqlite_error_code(),
    }
}

fn text(row: &Row, index: usize) -> rusqlite::Result<String> {
    let value = row.get_ref(index)?;
    Ok(String::from_utf8_lossy(value.as_bytes_or_null()?.unwrap_or_default()).into_owned())
}

/// Creates a database with all its content at once. The file is removed on failure or cancellation.
///
/// Both "create" and "save as" use this. `progress` gets the number of rows written.
pub fn create(
    path: &Path,
    descript: &str,
    records: &Records,
    cancel: &Cancel,
    progress: impl FnMut(usize),
) -> Result<()> {
    let folder = path.parent().ok_or(Error::NotFound)?;
    let temp = tempfile::Builder::new()
        .prefix(".new-")
        .tempfile_in(folder)?
        .into_temp_path();
    {
        let mut conn = connect(&temp)?;
        let tx = conn.transaction()?;
        tx.execute_batch(SCHEMA)?;
        insert_all(&tx, records, cancel, progress)?;
        // A new database keeps 0, so that synchronization does not take it for newer than the
        // remote one. A description alone is not worth replacing the remote content.
        let last_modify = if records.count() == 0 { 0 } else { now() };
        let descript = Some(descript).filter(|d| !d.is_empty());
        tx.execute(
            "INSERT INTO db_info (name, version, descript, last_modify) VALUES (?, ?, ?, ?)",
            params![NAME, VERSION, descript, last_modify],
        )?;
        cancel.check()?;
        tx.commit()?;
    }
    super::files::persist(temp, path, false)
}

/// Sets the time of the last change, so that this file counts as the newest.
pub fn stamp(path: &Path, last_modify: i64) -> Result<()> {
    connect(path)?.execute("UPDATE db_info SET last_modify = ?", [last_modify])?;
    Ok(())
}

pub struct Database {
    conn: Connection,
    info: Info,
}

/// How much an import has added or would add.
pub type Inserted = ByKind<usize>;

impl Inserted {
    pub fn total(&self) -> usize {
        self.0.iter().sum()
    }
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = connect(path)?;
        let info = match read_info(&conn) {
            Err(Error::Sqlite(e)) if error_code(&e) == Some(ErrorCode::NotADatabase) => None,
            other => other?,
        }
        .ok_or(Error::NotOurs)?;
        if info.access() == Access::TooNew {
            return Err(Error::TooNew(info.version));
        }
        Ok(Self { conn, info })
    }

    /// The content when the file was opened; later changes are not reflected here.
    pub fn info(&self) -> &Info {
        &self.info
    }

    /// Reads all records of a kind, sorted by time and number. `progress` gets the number of rows
    /// read.
    pub fn records(
        &self,
        kind: Kind,
        cancel: &Cancel,
        mut progress: impl FnMut(usize),
    ) -> Result<Vec<Record>> {
        // Version 1 has no waistline.
        let column = |field: &Field| match field.name {
            "wc" if self.info.version < 2 => "0",
            name => name,
        };
        let columns: Vec<_> = kind.fields().iter().map(column).collect();
        let meal = if kind == Kind::Glucose { "meal" } else { "0" };
        let (columns, table) = (columns.join(", "), kind.table());
        let mut stmt = self.conn.prepare(&format!(
            "SELECT id, date, comment, {meal}, {columns} FROM {table} ORDER BY id"
        ))?;
        let mut rows = stmt.query([])?;
        let mut list = Vec::new();
        while let Some(row) = rows.next()? {
            list.push(record(row, kind)?);
            if list.len() % STEP == 0 {
                cancel.check()?;
                progress(list.len());
            }
        }
        cancel.check()?;
        progress(list.len());
        // Rows arrive sorted by number, so the order within a minute is kept.
        list.sort_by_key(|r| r.entry.time);
        Ok(list)
    }

    /// Reads everything. `progress` gets the number of rows read so far.
    pub fn all(&self, cancel: &Cancel, mut progress: impl FnMut(usize)) -> Result<Records> {
        let mut records = Records::default();
        let mut before = 0;
        for kind in Kind::ALL {
            records[kind] = self.records(kind, cancel, |n| progress(before + n))?;
            before += records[kind].len();
        }
        Ok(records)
    }

    pub fn set_descript(&mut self, descript: &str, cancel: &Cancel) -> Result<()> {
        self.write(cancel, |tx| {
            tx.execute("UPDATE db_info SET descript = ?", [descript])?;
            Ok(())
        })
    }

    /// Returns the number of the new record: the current Unix time, or the next free one.
    pub fn add(&mut self, kind: Kind, entry: &Entry, cancel: &Cancel) -> Result<i64> {
        self.write(cancel, |tx| {
            let sql = format!("SELECT 1 FROM {} WHERE id = ?", kind.table());
            let mut used = tx.prepare(&sql)?;
            let mut id = now();
            while used.exists([id])? {
                id += 1;
            }
            insert(tx, kind, id, entry)?;
            Ok(id)
        })
    }

    pub fn update(&mut self, kind: Kind, id: i64, entry: &Entry, cancel: &Cancel) -> Result<()> {
        self.write(cancel, |tx| {
            let columns: Vec<_> = columns(kind).map(|c| format!("{c} = ?")).collect();
            let sql = format!(
                "UPDATE {} SET {} WHERE id = ?",
                kind.table(),
                columns.join(", ")
            );
            let mut values = values(kind, entry);
            values.push(id.into());
            match tx.execute(&sql, params_from_iter(values))? {
                0 => Err(Error::NotFound),
                _ => Ok(()),
            }
        })
    }

    pub fn delete(&mut self, kind: Kind, id: i64, cancel: &Cancel) -> Result<()> {
        self.write(cancel, |tx| {
            let sql = format!("DELETE FROM {} WHERE id = ?", kind.table());
            match tx.execute(&sql, [id])? {
                0 => Err(Error::NotFound),
                _ => Ok(()),
            }
        })
    }

    /// What `import` would add, without changing anything.
    pub fn preview_import(&self, records: &Records, cancel: &Cancel) -> Result<Inserted> {
        let mut inserted = Inserted::default();
        for kind in Kind::ALL {
            let sql = format!("SELECT id FROM {}", kind.table());
            let mut stmt = self.conn.prepare(&sql)?;
            let mut used = stmt
                .query_map([], |r| r.get::<_, i64>(0))?
                .collect::<rusqlite::Result<HashSet<_>>>()?;
            cancel.check()?;
            inserted[kind] = records[kind].iter().filter(|r| used.insert(r.id)).count();
        }
        Ok(inserted)
    }

    /// Adds the content of another database. Existing numbers are skipped without comparing their
    /// content, like the original.
    pub fn import(
        &mut self,
        records: &Records,
        cancel: &Cancel,
        progress: impl FnMut(usize),
    ) -> Result<Inserted> {
        self.write(cancel, |tx| insert_all(tx, records, cancel, progress))
    }

    /// The change and `last_modify` share one SQLite transaction; failure or cancellation undoes
    /// both.
    fn write<T>(
        &mut self,
        cancel: &Cancel,
        work: impl FnOnce(&Connection) -> Result<T>,
    ) -> Result<T> {
        if self.info.access() != Access::ReadWrite {
            return Err(Error::ReadOnly);
        }
        // Makes a single long-running SQL statement cancellable too.
        let flag = cancel.clone();
        self.conn
            .progress_handler(10_000, Some(move || flag.is_cancelled()))?;
        let result = self.write_inner(cancel, work);
        self.conn.progress_handler(0, None::<fn() -> bool>)?;
        result
    }

    fn write_inner<T>(
        &mut self,
        cancel: &Cancel,
        work: impl FnOnce(&Connection) -> Result<T>,
    ) -> Result<T> {
        // Wait for the lock here instead of in SQLite, so that waiting can be cancelled.
        self.conn.busy_timeout(Duration::ZERO)?;
        let before = self.conn.total_changes();
        let tx = retry_busy(cancel, || {
            rusqlite::Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)
        })?;
        let out = work(&tx)?;
        if tx.total_changes() == before {
            return Ok(out);
        }
        // It must grow, or synchronization would miss the change: the current time alone is not
        // enough within the same second or after the clock was set back.
        tx.execute(
            "UPDATE db_info SET last_modify = MAX(?, last_modify + 1)",
            [now()],
        )?;
        retry_busy(cancel, || tx.execute_batch("COMMIT"))?;
        Ok(out)
    }
}

fn retry_busy<T>(cancel: &Cancel, mut f: impl FnMut() -> rusqlite::Result<T>) -> Result<T> {
    let start = Instant::now();
    loop {
        cancel.check()?;
        match f() {
            Err(e)
                if error_code(&e) == Some(ErrorCode::DatabaseBusy)
                    && start.elapsed() < BUSY_TIMEOUT =>
            {
                thread::sleep(Duration::from_millis(50));
            }
            other => return Ok(other?),
        }
    }
}

fn record(row: &Row, kind: Kind) -> Result<Record> {
    let id = row.get(0)?;
    let bad = || Error::BadRecord(id);
    let time = row.get(1).ok().and_then(Moment::from_db);
    let meal = row.get(3).ok().and_then(Meal::from_db);
    // Integer columns can be read as `REAL` too.
    let value = |i| row.get(4 + i).ok().and_then(number::from_real);
    let values: Option<_> = (0..kind.fields().len()).map(value).collect();
    Ok(Record {
        id,
        entry: Entry {
            time: time.ok_or_else(bad)?,
            values: values.ok_or_else(bad)?,
            meal: meal.ok_or_else(bad)?,
            comment: text(row, 2)?,
        },
    })
}

/// Everything except for the number, in the order of `values`.
fn columns(kind: Kind) -> impl Iterator<Item = &'static str> {
    let meal = (kind == Kind::Glucose).then_some("meal");
    let fields = kind.fields().iter().map(|f| f.name);
    ["date", "comment"].into_iter().chain(meal).chain(fields)
}

fn values(kind: Kind, e: &Entry) -> Vec<Value> {
    let mut values = vec![e.time.0.into(), e.comment.clone().into()];
    if kind == Kind::Glucose {
        values.push((e.meal as i64).into());
    }
    // SQLite turns whole numbers into integers where the column wants them.
    values.extend(e.values.iter().map(|v| Value::Real(number::to_real(*v))));
    values
}

fn insert(conn: &Connection, kind: Kind, id: i64, e: &Entry) -> Result<usize> {
    let names: Vec<_> = columns(kind).collect();
    let mut stmt = conn.prepare_cached(&format!(
        "INSERT OR IGNORE INTO {} ({}, id) VALUES ({}?)",
        kind.table(),
        names.join(", "),
        "?, ".repeat(names.len())
    ))?;
    let mut values = values(kind, e);
    values.push(id.into());
    Ok(stmt.execute(params_from_iter(values))?)
}

fn insert_all(
    conn: &Connection,
    records: &Records,
    cancel: &Cancel,
    mut progress: impl FnMut(usize),
) -> Result<Inserted> {
    let mut inserted = Inserted::default();
    let mut done = 0;
    for kind in Kind::ALL {
        for r in &records[kind] {
            if done % STEP == 0 {
                cancel.check()?;
                progress(done);
            }
            inserted[kind] += insert(conn, kind, r.id, &r.entry)?;
            done += 1;
        }
    }
    progress(done);
    Ok(inserted)
}

fn now() -> i64 {
    Timestamp::now().as_second()
}
