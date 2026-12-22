//! The SQLite database; see `doc/schema.md` for the format.
//!
//! A `Database` is open only for the duration of one operation. Files are therefore not locked by
//! this program when they are renamed, backed up or replaced by synchronization, and on Linux no
//! other code releases the locks of SQLite by opening and closing the same file.

use super::{
    Answer, Cancel, Entry, Error, Form, Language, Moment, Outcome, PAIR, Result, Sentence,
    Transitivity, VerbGroup, Word, quiz,
};
use jiff::Timestamp;
use rusqlite::{Connection, ErrorCode, OpenFlags, Row, TransactionBehavior, params};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    path::Path,
    thread,
    time::{Duration, Instant},
};

const NAME: &str = "Easy Vocabulary Book";
pub const VERSION: i64 = 1;

/// How long to wait for a file that another program has locked.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
/// Progress is reported and cancellation checked once per this many rows.
const STEP: usize = 1000;

const SCHEMA: &str = "
CREATE TABLE db_info (
    name TEXT NOT NULL,
    version INTEGER NOT NULL,
    descript TEXT NOT NULL,
    language TEXT NOT NULL,
    last_modify INTEGER NOT NULL,
    words_modify INTEGER NOT NULL,
    practice_clear INTEGER NOT NULL);
CREATE TABLE words (
    id INTEGER PRIMARY KEY,
    word TEXT NOT NULL,
    reading TEXT NOT NULL,
    pos TEXT NOT NULL,
    meaning TEXT NOT NULL,
    note TEXT NOT NULL,
    transitivity TEXT NOT NULL,
    verb_group TEXT NOT NULL,
    created INTEGER NOT NULL,
    modified INTEGER NOT NULL);
CREATE TABLE word_forms (
    word_id INTEGER NOT NULL REFERENCES words(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    label TEXT NOT NULL,
    value TEXT NOT NULL,
    reading TEXT NOT NULL,
    PRIMARY KEY(word_id, seq));
CREATE TABLE sentences (
    word_id INTEGER NOT NULL REFERENCES words(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    sentence TEXT NOT NULL,
    translation TEXT NOT NULL,
    PRIMARY KEY(word_id, seq));
CREATE TABLE tags (
    word_id INTEGER NOT NULL REFERENCES words(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    PRIMARY KEY(word_id, name));
CREATE TABLE practice (
    word_id INTEGER NOT NULL REFERENCES words(id) ON DELETE CASCADE,
    time INTEGER NOT NULL,
    item TEXT NOT NULL,
    result INTEGER NOT NULL,
    PRIMARY KEY(word_id, time, item)) WITHOUT ROWID;
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    ReadWrite,
    /// A format newer than this program. All it can do is ask the user to update.
    TooNew,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub version: i64,
    pub descript: String,
    pub language: Language,
    /// Unix time of the last change of any kind.
    pub last_modify: i64,
    /// Unix time of the last change that was not practice.
    pub words_modify: i64,
    /// Older answers are not taken from other devices. 0 if the log was never cleared.
    pub practice_clear: Moment,
}

impl Info {
    /// Of a new book.
    pub fn new(language: Language, descript: &str) -> Self {
        Self {
            version: VERSION,
            descript: descript.trim().to_owned(),
            language,
            last_modify: 0,
            words_modify: 0,
            practice_clear: Moment(0),
        }
    }

    pub fn access(&self) -> Access {
        if self.version > VERSION {
            Access::TooNew
        } else {
            Access::ReadWrite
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
pub(super) fn connect(path: &Path) -> Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags)?;
    conn.busy_timeout(BUSY_TIMEOUT)?;
    // Not stored in the file. Without it, deleting a word would leave the rest of it behind.
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(conn)
}

pub(super) fn read_info(conn: &Connection) -> Result<Option<Info>> {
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
    let sql = "SELECT descript, last_modify, words_modify, practice_clear, language FROM db_info";
    let rest = conn.query_row(sql, [], |r| {
        let info = Info {
            version,
            descript: text(r, 0)?,
            language: Language::Other,
            last_modify: r.get(1)?,
            words_modify: r.get(2)?,
            practice_clear: Moment(r.get(3)?),
        };
        Ok((info, Language::from_key(&text(r, 4)?)))
    });
    match rest {
        Ok((info, Some(language))) => Ok(Some(Info { language, ..info })),
        // A future version may have more languages, or other columns.
        Ok((info, None)) if version > VERSION => Ok(Some(info)),
        Err(_) if version > VERSION => Ok(Some(Info {
            version,
            ..Info::new(Language::Other, "")
        })),
        Ok((_, None)) => Ok(None),
        Err(e) => Err(e.into()),
    }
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
/// Both "create" and "save as" use this. The version and the times of `info` are not used.
/// `progress` gets the number of words written.
pub fn create(
    path: &Path,
    info: &Info,
    words: &[Word],
    cancel: &Cancel,
    mut progress: impl FnMut(usize),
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
        for (i, word) in words.iter().enumerate() {
            step(i, cancel, &mut progress)?;
            insert(&tx, word)?;
        }
        progress(words.len());
        // A new database keeps 0, so that synchronization does not take it for newer than the
        // remote one. A description alone is not worth replacing the remote content.
        let modify = if words.is_empty() { 0 } else { now() };
        tx.execute(
            "INSERT INTO db_info VALUES (?, ?, ?, ?, ?, ?, ?)",
            params![
                NAME,
                VERSION,
                info.descript,
                info.language.key(),
                modify,
                modify,
                info.practice_clear.0
            ],
        )?;
        cancel.check()?;
        tx.commit()?;
    }
    super::files::persist(temp, path, false)
}

fn step(done: usize, cancel: &Cancel, progress: &mut impl FnMut(usize)) -> Result<()> {
    if done.is_multiple_of(STEP) {
        cancel.check()?;
        progress(done);
    }
    Ok(())
}

pub struct Database {
    conn: Connection,
    info: Info,
}

/// What an import has done or would do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Imported {
    pub added: usize,
    /// Words that were there already.
    pub skipped: usize,
    /// Those of them that got more tags.
    pub tagged: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Words,
    /// Synchronization always merges it, so it must not look like a change of the words.
    Practice,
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

    /// Reads everything, sorted by number. `progress` gets the number of words read.
    pub fn words(&self, cancel: &Cancel, mut progress: impl FnMut(usize)) -> Result<Vec<Word>> {
        // One transaction, so that all tables are from the same moment.
        let tx = self.conn.unchecked_transaction()?;
        let mut words = Vec::new();
        let mut stmt = tx.prepare(
            "SELECT id, created, modified, word, reading, pos, meaning, note, transitivity,
                verb_group FROM words ORDER BY id",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            words.push(word(row)?);
            step(words.len(), cancel, &mut progress)?;
        }
        progress(words.len());
        let numbers = words.iter().enumerate().map(|(i, w)| (w.id, i));
        let index: HashMap<_, _> = numbers.collect();
        // Rows without a word can only come from other programs.
        let mut rest = |sql: &str, add: &mut dyn FnMut(&mut Word, &Row) -> Result<()>| {
            let mut stmt = tx.prepare(sql)?;
            let mut rows = stmt.query([])?;
            let mut done = 0;
            while let Some(row) = rows.next()? {
                if let Some(i) = index.get(&row.get(0)?) {
                    add(&mut words[*i], row)?;
                }
                done += 1;
                step(done, cancel, &mut |_| ())?;
            }
            Ok::<_, Error>(())
        };
        rest(
            "SELECT word_id, label, value, reading FROM word_forms ORDER BY word_id, seq",
            &mut |word, row| {
                word.entry.forms.push(Form {
                    label: text(row, 1)?,
                    value: text(row, 2)?,
                    reading: text(row, 3)?,
                });
                Ok(())
            },
        )?;
        rest(
            "SELECT word_id, sentence, translation FROM sentences ORDER BY word_id, seq",
            &mut |word, row| {
                word.entry.sentences.push(Sentence {
                    text: text(row, 1)?,
                    translation: text(row, 2)?,
                });
                Ok(())
            },
        )?;
        rest(
            "SELECT word_id, name FROM tags ORDER BY rowid",
            &mut |word, row| {
                word.entry.tags.push(text(row, 1)?);
                Ok(())
            },
        )?;
        rest(
            "SELECT word_id, time, item, result FROM practice ORDER BY word_id, time",
            &mut |word, row| {
                let time = row.get(1).ok().and_then(Moment::from_db);
                let outcome = row.get(3).ok().and_then(outcome);
                word.log.push(Answer {
                    time: time.ok_or(Error::BadWord(word.id))?,
                    item: item(text(row, 2)?),
                    outcome: outcome.ok_or(Error::BadWord(word.id))?,
                });
                Ok(())
            },
        )?;
        cancel.check()?;
        Ok(words)
    }

    pub fn set_descript(&mut self, descript: &str, cancel: &Cancel) -> Result<()> {
        self.write(Change::Words, cancel, |tx| {
            tx.execute("UPDATE db_info SET descript = ?", [descript.trim()])?;
            Ok(())
        })
    }

    /// Returns the new word. Its number is the current Unix time, or the next free one.
    pub fn add(&mut self, entry: Entry, cancel: &Cancel) -> Result<Word> {
        self.write(Change::Words, cancel, |tx| {
            let word = Word {
                id: free_id(tx, now())?,
                entry: entry.tidy(),
                created: Moment::now(),
                modified: now(),
                log: Vec::new(),
            };
            insert(tx, &word)?;
            Ok(word)
        })
    }

    /// Returns the entry as it was stored.
    pub fn update(&mut self, id: i64, entry: Entry, cancel: &Cancel) -> Result<Entry> {
        self.write(Change::Words, cancel, |tx| {
            let entry = entry.tidy();
            let changed = tx.execute(
                "UPDATE words SET word = ?, reading = ?, pos = ?, meaning = ?, note = ?,
                    transitivity = ?, verb_group = ?, modified = MAX(?, modified + 1)
                    WHERE id = ?",
                params![
                    entry.word,
                    entry.reading,
                    entry.class,
                    entry.meanings.join("\n"),
                    entry.note,
                    entry.transitivity.map_or("", Transitivity::key),
                    entry.group.map_or("", VerbGroup::key),
                    now(),
                    id
                ],
            )?;
            if changed == 0 {
                return Err(Error::NotFound);
            }
            for table in ["word_forms", "sentences", "tags"] {
                tx.execute(&format!("DELETE FROM {table} WHERE word_id = ?"), [id])?;
            }
            insert_details(tx, id, &entry)?;
            Ok(entry)
        })
    }

    /// Deletes the word with its answers.
    pub fn delete(&mut self, id: i64, cancel: &Cancel) -> Result<()> {
        self.write(Change::Words, cancel, |tx| {
            match tx.execute("DELETE FROM words WHERE id = ?", [id])? {
                0 => Err(Error::NotFound),
                _ => Ok(()),
            }
        })
    }

    /// Stores the answer to one question, and returns its items for `Word::log`.
    pub fn record(
        &mut self,
        id: i64,
        items: &[(&'static str, Outcome)],
        cancel: &Cancel,
    ) -> Result<Vec<Answer>> {
        self.write(Change::Practice, cancel, |tx| {
            if !tx
                .prepare("SELECT 1 FROM words WHERE id = ?")?
                .exists([id])?
            {
                return Err(Error::NotFound);
            }
            // Every question needs its own time, and must not count as cleared.
            let sql = "SELECT MAX(practice_clear, COALESCE(
                (SELECT MAX(time) FROM practice WHERE word_id = ?), 0)) FROM db_info";
            let last = tx.query_row(sql, [id], |r| r.get(0))?;
            let next = Moment::from_db(last).map(Moment::next_second);
            let time = next.into_iter().fold(Moment::now(), Moment::max);
            let answer = |&(item, outcome): &(&'static str, _)| Answer {
                time,
                item: Cow::Borrowed(item),
                outcome,
            };
            let answers: Vec<_> = items.iter().map(answer).collect();
            insert_log(tx, id, &answers)?;
            Ok(answers)
        })
    }

    /// Deletes all answers, also those that other devices will bring with them.
    pub fn clear_practice(&mut self, cancel: &Cancel) -> Result<()> {
        self.write(Change::Practice, cancel, |tx| {
            tx.execute(
                "UPDATE db_info SET practice_clear = MAX(?, practice_clear,
                    COALESCE((SELECT MAX(time) FROM practice), 0))",
                [Moment::now().0],
            )?;
            tx.execute("DELETE FROM practice", [])?;
            Ok(())
        })
    }

    /// What `import` would do, without changing anything.
    pub fn preview_import(&self, words: &[Word], cancel: &Cancel) -> Result<Imported> {
        let known = self.words(cancel, |_| ())?;
        let known = by_key(&known);
        let mut imported = Imported::default();
        for word in words {
            match known.get(&word.entry.key()) {
                Some(old) => {
                    imported.skipped += 1;
                    imported.tagged += usize::from(!new_tags(old, word).is_empty());
                }
                None => imported.added += 1,
            }
        }
        Ok(imported)
    }

    /// Adds the words of another book under new numbers. Of those that are there already, only the
    /// tags are taken.
    pub fn import(
        &mut self,
        language: Language,
        words: &[Word],
        with_log: bool,
        cancel: &Cancel,
        mut progress: impl FnMut(usize),
    ) -> Result<Imported> {
        if language != self.info.language {
            return Err(Error::OtherLanguage);
        }
        let known = self.words(cancel, |_| ())?;
        let known = by_key(&known);
        self.write(Change::Words, cancel, |tx| {
            let mut imported = Imported::default();
            let mut tagged = HashSet::new();
            let mut id = now();
            for (i, word) in words.iter().enumerate() {
                step(i, cancel, &mut progress)?;
                if let Some(old) = known.get(&word.entry.key()) {
                    imported.skipped += 1;
                    for tag in new_tags(old, word) {
                        let sql = "INSERT OR IGNORE INTO tags VALUES (?, ?)";
                        tx.prepare_cached(sql)?.execute(params![old.id, tag])?;
                        if tagged.insert(old.id) {
                            let sql = "UPDATE words SET modified = MAX(?, modified + 1)
                                WHERE id = ?";
                            tx.prepare_cached(sql)?.execute([now(), old.id])?;
                        }
                    }
                    imported.tagged += usize::from(!new_tags(old, word).is_empty());
                    continue;
                }
                id = free_id(tx, id)?;
                insert(
                    tx,
                    &Word {
                        id,
                        log: if with_log {
                            word.log.clone()
                        } else {
                            Vec::new()
                        },
                        ..word.clone()
                    },
                )?;
                imported.added += 1;
            }
            progress(words.len());
            Ok(imported)
        })
    }

    /// The change and its time share one SQLite transaction; failure or cancellation undoes both.
    fn write<T>(
        &mut self,
        change: Change,
        cancel: &Cancel,
        work: impl FnOnce(&Connection) -> Result<T>,
    ) -> Result<T> {
        // Makes a single long-running SQL statement cancellable too.
        let flag = cancel.clone();
        self.conn
            .progress_handler(10_000, Some(move || flag.is_cancelled()))?;
        let result = self.write_inner(change, cancel, work);
        self.conn.progress_handler(0, None::<fn() -> bool>)?;
        result
    }

    fn write_inner<T>(
        &mut self,
        change: Change,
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
        // They must grow, or synchronization would miss the change: the current time alone is not
        // enough within the same second or after the clock was set back.
        tx.execute(
            "UPDATE db_info SET last_modify = MAX(?1, last_modify + 1),
                words_modify = IIF(?2, MAX(?1, words_modify + 1), words_modify)",
            params![now(), change == Change::Words],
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

/// The first one of several equal words.
fn by_key(words: &[Word]) -> HashMap<(String, &str, &str), &Word> {
    words.iter().rev().map(|w| (w.entry.key(), w)).collect()
}

fn new_tags<'a>(old: &Word, new: &'a Word) -> Vec<&'a String> {
    let tags = new.entry.tags.iter();
    tags.filter(|t| !old.entry.tags.contains(t)).collect()
}

/// Without forms, sentences, tags and answers.
fn word(row: &Row) -> Result<Word> {
    let id = row.get(0)?;
    let created = row.get(1).ok().and_then(Moment::from_db);
    let entry = Entry {
        word: text(row, 3)?,
        reading: text(row, 4)?,
        class: text(row, 5)?,
        meanings: super::distinct(&text(row, 6)?.lines().map(str::to_owned).collect::<Vec<_>>()),
        note: text(row, 7)?,
        transitivity: Transitivity::from_key(&text(row, 8)?),
        group: VerbGroup::from_key(&text(row, 9)?),
        ..Entry::default()
    };
    Ok(Word {
        id,
        entry,
        created: created.ok_or(Error::BadWord(id))?,
        modified: row.get(2).map_err(|_| Error::BadWord(id))?,
        log: Vec::new(),
    })
}

fn outcome(value: i64) -> Option<Outcome> {
    let all = [Outcome::Wrong, Outcome::Right, Outcome::GaveUp];
    all.into_iter().find(|o| *o as i64 == value)
}

/// There may be very many answers, but only a few different items.
fn item(key: String) -> Cow<'static, str> {
    let classes = Language::ALL
        .iter()
        .flat_map(|l| l.classes().iter().map(move |c| (l, *c)));
    let forms = classes.flat_map(|(l, class)| l.forms(class)).copied();
    let mut known = [quiz::WORD, quiz::MEANING, quiz::TYPE, PAIR]
        .into_iter()
        .chain(forms);
    known
        .find(|k| *k == key)
        .map_or(Cow::Owned(key), Cow::Borrowed)
}

fn free_id(conn: &Connection, mut id: i64) -> Result<i64> {
    let mut used = conn.prepare_cached("SELECT 1 FROM words WHERE id = ?")?;
    while used.exists([id])? {
        id += 1;
    }
    Ok(id)
}

fn insert(conn: &Connection, word: &Word) -> Result<()> {
    let e = &word.entry;
    let sql = "INSERT INTO words VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
    conn.prepare_cached(sql)?.execute(params![
        word.id,
        e.word,
        e.reading,
        e.class,
        e.meanings.join("\n"),
        e.note,
        e.transitivity.map_or("", Transitivity::key),
        e.group.map_or("", VerbGroup::key),
        word.created.0,
        word.modified
    ])?;
    insert_details(conn, word.id, e)?;
    insert_log(conn, word.id, &word.log)
}

fn insert_details(conn: &Connection, id: i64, entry: &Entry) -> Result<()> {
    for (i, form) in entry.forms.iter().enumerate() {
        let sql = "INSERT INTO word_forms VALUES (?, ?, ?, ?, ?)";
        let values = params![id, i as i64, form.label, form.value, form.reading];
        conn.prepare_cached(sql)?.execute(values)?;
    }
    for (i, sentence) in entry.sentences.iter().enumerate() {
        let sql = "INSERT INTO sentences VALUES (?, ?, ?, ?)";
        let values = params![id, i as i64, sentence.text, sentence.translation];
        conn.prepare_cached(sql)?.execute(values)?;
    }
    for tag in &entry.tags {
        let sql = "INSERT INTO tags VALUES (?, ?)";
        conn.prepare_cached(sql)?.execute(params![id, tag])?;
    }
    Ok(())
}

fn insert_log(conn: &Connection, id: i64, log: &[Answer]) -> Result<()> {
    for answer in log {
        let sql = "INSERT INTO practice VALUES (?, ?, ?, ?)";
        let values = params![id, answer.time.0, answer.item, answer.outcome as i64];
        conn.prepare_cached(sql)?.execute(values)?;
    }
    Ok(())
}

pub(super) fn now() -> i64 {
    Timestamp::now().as_second()
}
