//! The SQLite database; see `doc/schema.md` for the format.
//!
//! A `Database` is open only for the duration of one operation. Files are therefore not locked by
//! this program when they are renamed, backed up or replaced by synchronization, and on Linux no
//! other code releases the locks of SQLite by opening and closing the same file.

use super::{Cancel, Date, Entry, Error, Kind, Result, Transaction, money};
use jiff::{Timestamp, tz::TimeZone};
use rusqlite::{Connection, ErrorCode, OpenFlags, Row, TransactionBehavior, params};
use std::{
    collections::HashSet,
    path::Path,
    thread,
    time::{Duration, Instant},
};

const NAME: &str = "Easy Cash Account";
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
CREATE TABLE db_trans_type (type_name TEXT NOT NULL UNIQUE);
CREATE TABLE db_transaction (
    no INTEGER NOT NULL UNIQUE,
    date INTEGER NOT NULL,
    type TEXT NOT NULL,
    in_out INTEGER NOT NULL,
    money REAL NOT NULL,
    descript TEXT,
    location TEXT,
    PRIMARY KEY(no));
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
    types: &[String],
    transactions: &[Transaction],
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
        insert_all(&tx, types, transactions, cancel, progress)?;
        // A new database keeps 0, so that synchronization does not take it for newer than the
        // remote one. A description alone is not worth replacing the remote content.
        let empty = types.is_empty() && transactions.is_empty();
        let last_modify = if empty { 0 } else { now() };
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
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Inserted {
    pub types: usize,
    pub transactions: usize,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = connect(path)?;
        let info = match read_info(&conn) {
            Err(Error::Sqlite(e)) if error_code(&e) == Some(ErrorCode::NotADatabase) => None,
            other => other?,
        }
        .ok_or(Error::NotLedger)?;
        if info.access() == Access::TooNew {
            return Err(Error::TooNew(info.version));
        }
        Ok(Self { conn, info })
    }

    /// The content when the file was opened; later changes are not reflected here.
    pub fn info(&self) -> &Info {
        &self.info
    }

    /// In order of creation. The UI sorts them by language.
    pub fn types(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT type_name FROM db_trans_type ORDER BY rowid")?;
        let types = stmt
            .query_map([], |r| text(r, 0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(types)
    }

    /// Reads all transactions, sorted by date and number. `progress` gets the number of rows read.
    pub fn transactions(
        &self,
        cancel: &Cancel,
        mut progress: impl FnMut(usize),
    ) -> Result<Vec<Transaction>> {
        let tz = TimeZone::system();
        let mut stmt = self.conn.prepare(
            "SELECT no, date, type, in_out, money, descript, location \
             FROM db_transaction ORDER BY no",
        )?;
        let mut rows = stmt.query([])?;
        let mut list = Vec::new();
        while let Some(row) = rows.next()? {
            list.push(self.transaction(row, &tz)?);
            if list.len() % STEP == 0 {
                cancel.check()?;
                progress(list.len());
            }
        }
        cancel.check()?;
        progress(list.len());
        // Rows arrive sorted by number, so the order within a day is kept.
        list.sort_by_key(|t| t.entry.date);
        Ok(list)
    }

    fn transaction(&self, row: &Row, tz: &TimeZone) -> Result<Transaction> {
        let no = row.get(0)?;
        let bad = || Error::BadTransaction(no);
        let date = row.get::<_, i64>(1).map_err(|_| bad())?;
        let date = if self.info.version < VERSION {
            Date::from_v1(date, tz)
        } else {
            i32::try_from(date).ok().map(Date)
        };
        Ok(Transaction {
            no,
            entry: Entry {
                date: date.ok_or_else(bad)?,
                type_name: text(row, 2)?,
                kind: row.get(3).ok().and_then(Kind::from_db).ok_or_else(bad)?,
                money: row.get(4).ok().and_then(money::from_real).ok_or_else(bad)?,
                descript: text(row, 5)?,
                location: text(row, 6)?,
            },
        })
    }

    pub fn set_descript(&mut self, descript: &str, cancel: &Cancel) -> Result<()> {
        self.write(cancel, |tx| {
            tx.execute("UPDATE db_info SET descript = ?", [descript])?;
            Ok(())
        })
    }

    /// Returns the number of the new transaction: the current Unix time, or the next free one.
    pub fn add(&mut self, entry: &Entry, cancel: &Cancel) -> Result<i64> {
        self.write(cancel, |tx| {
            let mut used = tx.prepare("SELECT 1 FROM db_transaction WHERE no = ?")?;
            let mut no = now();
            while used.exists([no])? {
                no += 1;
            }
            insert(tx, no, entry)?;
            Ok(no)
        })
    }

    pub fn update(&mut self, no: i64, entry: &Entry, cancel: &Cancel) -> Result<()> {
        self.write(cancel, |tx| {
            let changed = tx.execute(
                "UPDATE db_transaction SET date = ?, type = ?, in_out = ?, money = ?, \
                 descript = ?, location = ? WHERE no = ?",
                params![
                    entry.date.0,
                    entry.type_name,
                    entry.kind as i64,
                    money::to_real(entry.money),
                    entry.descript,
                    entry.location,
                    no
                ],
            )?;
            if changed == 0 {
                Err(Error::NotFound)
            } else {
                Ok(())
            }
        })
    }

    pub fn delete(&mut self, no: i64, cancel: &Cancel) -> Result<()> {
        self.write(cancel, |tx| {
            match tx.execute("DELETE FROM db_transaction WHERE no = ?", [no])? {
                0 => Err(Error::NotFound),
                _ => Ok(()),
            }
        })
    }

    pub fn add_type(&mut self, name: &str, cancel: &Cancel) -> Result<()> {
        if name.is_empty() {
            return Err(Error::EmptyType);
        }
        self.write(cancel, |tx| {
            match tx.execute(
                "INSERT OR IGNORE INTO db_trans_type (type_name) VALUES (?)",
                [name],
            )? {
                0 => Err(Error::TypeExists),
                _ => Ok(()),
            }
        })
    }

    /// How many transactions use this type.
    pub fn type_usage(&self, name: &str) -> Result<u64> {
        type_usage(&self.conn, name)
    }

    pub fn delete_type(&mut self, name: &str, cancel: &Cancel) -> Result<()> {
        self.write(cancel, |tx| {
            match type_usage(tx, name)? {
                0 => {}
                used => return Err(Error::TypeInUse(used)),
            }
            match tx.execute("DELETE FROM db_trans_type WHERE type_name = ?", [name])? {
                0 => Err(Error::NotFound),
                _ => Ok(()),
            }
        })
    }

    /// Renames a type together with its transactions and returns how many were updated.
    ///
    /// When the new name exists, the types are merged if `merge` is set; otherwise it is
    /// `TypeExists`.
    pub fn rename_type(
        &mut self,
        from: &str,
        to: &str,
        merge: bool,
        cancel: &Cancel,
    ) -> Result<usize> {
        if to.is_empty() {
            return Err(Error::EmptyType);
        }
        if from == to {
            return Ok(0);
        }
        self.write(cancel, |tx| {
            let exists = tx
                .prepare("SELECT 1 FROM db_trans_type WHERE type_name = ?")?
                .exists([to])?;
            let changed = match (exists, merge) {
                (true, false) => return Err(Error::TypeExists),
                (true, true) => {
                    tx.execute("DELETE FROM db_trans_type WHERE type_name = ?", [from])?
                }
                (false, _) => tx.execute(
                    "UPDATE db_trans_type SET type_name = ? WHERE type_name = ?",
                    [to, from],
                )?,
            };
            if changed == 0 {
                return Err(Error::NotFound);
            }
            Ok(tx.execute(
                "UPDATE db_transaction SET type = ? WHERE type = ?",
                [to, from],
            )?)
        })
    }

    /// What `import` would add, without changing anything.
    pub fn preview_import(
        &self,
        types: &[String],
        transactions: &[Transaction],
        cancel: &Cancel,
    ) -> Result<Inserted> {
        let mut names: HashSet<_> = self.types()?.into_iter().collect();
        let mut stmt = self.conn.prepare("SELECT no FROM db_transaction")?;
        let mut numbers = stmt
            .query_map([], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<HashSet<_>>>()?;
        cancel.check()?;
        Ok(Inserted {
            types: types.iter().filter(|t| names.insert((*t).clone())).count(),
            transactions: transactions.iter().filter(|t| numbers.insert(t.no)).count(),
        })
    }

    /// Adds the content of another database. Existing types and numbers are skipped without
    /// comparing their content, like the original.
    pub fn import(
        &mut self,
        types: &[String],
        transactions: &[Transaction],
        cancel: &Cancel,
        progress: impl FnMut(usize),
    ) -> Result<Inserted> {
        self.write(cancel, |tx| {
            insert_all(tx, types, transactions, cancel, progress)
        })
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

fn type_usage(conn: &Connection, name: &str) -> Result<u64> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM db_transaction WHERE type = ?",
        [name],
        |r| r.get(0),
    )?;
    Ok(count.unsigned_abs())
}

fn insert(conn: &Connection, no: i64, e: &Entry) -> Result<usize> {
    let mut stmt = conn.prepare_cached(
        "INSERT OR IGNORE INTO db_transaction (no, date, type, in_out, money, descript, location) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )?;
    Ok(stmt.execute(params![
        no,
        e.date.0,
        e.type_name,
        e.kind as i64,
        money::to_real(e.money),
        e.descript,
        e.location
    ])?)
}

fn insert_all(
    conn: &Connection,
    types: &[String],
    transactions: &[Transaction],
    cancel: &Cancel,
    mut progress: impl FnMut(usize),
) -> Result<Inserted> {
    let mut inserted = Inserted::default();
    for name in types {
        inserted.types += conn.execute(
            "INSERT OR IGNORE INTO db_trans_type (type_name) VALUES (?)",
            [name],
        )?;
    }
    for (i, t) in transactions.iter().enumerate() {
        if i % STEP == 0 {
            cancel.check()?;
            progress(i);
        }
        inserted.transactions += insert(conn, t.no, &t.entry)?;
    }
    progress(transactions.len());
    Ok(inserted)
}

/// The types used by the transactions, in order of appearance. Used to save search results as a
/// file.
pub fn types_in(transactions: &[Transaction]) -> Vec<String> {
    let mut seen = HashSet::new();
    transactions
        .iter()
        .map(|t| &t.entry.type_name)
        .filter(|name| seen.insert(*name))
        .cloned()
        .collect()
}

fn now() -> i64 {
    Timestamp::now().as_second()
}
