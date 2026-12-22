use easyhealthrecord::health::{
    Access, Cancel, Database, Date, Entry, Error, Field, Kind, Meal, Moment, Number, Record,
    Records, csv,
    db::{self, Inserted},
    files::{self, NameError},
    number::{self, NumberError},
    stats::{self, Subject},
};
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::TempDir;

const KIND: Kind = Kind::Pressure;

fn number(s: &str) -> Number {
    s.parse().unwrap()
}

/// `time` is `YYYYMMDDhhmm`.
fn entry(time: i64, values: &[&str], comment: &str) -> Entry {
    Entry {
        time: Moment(time * 100),
        values: values.iter().map(|s| number(s)).collect(),
        meal: Meal::Normal,
        comment: comment.into(),
    }
}

/// Enough for the tests of one kind.
fn pressure() -> Entry {
    entry(202603010730, &["120", "80", "65"], "Morning")
}

fn glucose(time: i64, value: &str, meal: Meal) -> Entry {
    Entry {
        meal,
        ..entry(time, &[value], "")
    }
}

fn numbered(first: i64, entries: impl IntoIterator<Item = Entry>) -> Vec<Record> {
    let record = |(i, entry)| Record {
        id: first + i as i64,
        entry,
    };
    entries.into_iter().enumerate().map(record).collect()
}

fn only(list: Vec<Record>) -> Records {
    let mut records = Records::default();
    records[KIND] = list;
    records
}

fn sample() -> Records {
    let mut records = only(numbered(
        100,
        [
            entry(202601150700, &["121", "79", "60"], ""),
            entry(202601152100, &["135", "88", "0"], "After running"),
            entry(202602200715, &["118", "76", "62"], ""),
            entry(202602202359, &["125", "82", "71"], ""),
            pressure(),
        ],
    ));
    records[Kind::Weight] = numbered(
        100,
        [
            entry(
                202601150700,
                &[
                    "70.5", "22.1", "8", "23.4", "84.5", "2.9", "51.2", "55.3", "1580", "38",
                ],
                "Full",
            ),
            entry(
                202602200700,
                &["69.85", "0", "0", "0", "0", "0", "0", "0", "0", "0"],
                "",
            ),
        ],
    );
    records[Kind::Glucose] = numbered(
        100,
        [
            glucose(202601150700, "92", Meal::Before),
            glucose(202601150930, "131", Meal::After),
            glucose(202602201500, "5.6", Meal::Normal),
        ],
    );
    records
}

struct Folder(TempDir);

impl Folder {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn create(&self, name: &str, descript: &str, records: &Records) -> PathBuf {
        let path = self.path(name);
        db::create(&path, descript, records, &go(), |_| {}).unwrap();
        path
    }

    /// Created with plain SQL, like files of the other versions.
    fn sql(&self, name: &str, sql: &str) -> PathBuf {
        let path = self.path(name);
        Connection::open(&path).unwrap().execute_batch(sql).unwrap();
        path
    }

    fn file_names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.0.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

fn open(path: &Path) -> Database {
    Database::open(path).unwrap()
}

fn load(path: &Path) -> Records {
    open(path).all(&go(), |_| {}).unwrap()
}

fn last_modify(path: &Path) -> i64 {
    db::probe(path).unwrap().unwrap().last_modify
}

fn go() -> Cancel {
    Cancel::default()
}

/// The tables as the Qt and WinRT versions make them.
const OTHER: &str = "
CREATE TABLE db_info ('name' TEXT NOT NULL,'version' INTEGER NOT NULL,
'descript' TEXT,'last_modify' INTEGER NOT NULL);
CREATE UNIQUE INDEX db_info_idx_name ON db_info (name);
CREATE TABLE db_body_weight ('id' INTEGER NOT NULL UNIQUE,'date' INTEGER NOT NULL,
'weight' REAL NOT NULL,'fat' REAL NOT NULL,'int_fat' REAL NOT NULL,'bmi' REAL NOT NULL,
'wc' REAL NOT NULL,'bone' REAL NOT NULL,'muscle' REAL NOT NULL,'water' REAL NOT NULL,
'metabolic' INTEGER NOT NULL,'age' INTEGER NOT NULL,'comment' TEXT,PRIMARY KEY(id));
CREATE TABLE db_blood_pressure ('id' INTEGER NOT NULL UNIQUE,'date' INTEGER NOT NULL,
'systolic' INTEGER NOT NULL,'diastolic' INTEGER NOT NULL,'pulse' INTEGER NOT NULL,
'comment' TEXT,PRIMARY KEY(id));
CREATE TABLE db_blood_glucose ('id' INTEGER NOT NULL UNIQUE,'date' INTEGER NOT NULL,
'glucose' REAL NOT NULL,'meal' INTEGER NOT NULL,'comment' TEXT,PRIMARY KEY(id));
INSERT INTO db_info (name, version, last_modify) VALUES ('Easy Health Record', 2, 5);
";

// Creating and reading

#[test]
fn creates_and_reads_back() {
    let dir = Folder::new();
    let path = dir.create("a.db", "Home", &sample());
    let info = db::probe(&path).unwrap().unwrap();
    assert_eq!(
        (info.version, &*info.descript, info.access()),
        (2, "Home", Access::ReadWrite)
    );
    assert!(info.last_modify > 1_700_000_000);
    assert_eq!(load(&path), sample());
    assert_eq!(dir.file_names(), ["a.db"]);
}

#[test]
fn an_empty_database_is_never_newer_than_the_remote() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &Records::default());
    assert_eq!(last_modify(&path), 0);
    open(&path).set_descript("Notes", &go()).unwrap();
    assert!(last_modify(&path) > 1_700_000_000);
}

#[test]
fn create_never_overwrites() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let result = db::create(&path, "", &Records::default(), &go(), |_| {});
    assert!(matches!(result, Err(Error::FileExists)));
    assert_eq!(load(&path), sample());
    assert_eq!(dir.file_names(), ["a.db"]);
}

#[test]
fn cancelled_create_leaves_nothing() {
    let dir = Folder::new();
    let cancel = go();
    let result = db::create(&dir.path("a.db"), "", &sample(), &cancel, |_| {
        cancel.cancel()
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(dir.file_names().is_empty());
}

#[test]
fn reads_files_from_the_other_versions() {
    let dir = Folder::new();
    let path = dir.sql(
        "q.db",
        &format!(
            "{OTHER}
             INSERT INTO db_body_weight VALUES
                 (7, 20240229203015, 70.1, 0, 0, 0, 84, 0, 0, 0, 1580, 0, NULL);
             INSERT INTO db_blood_glucose VALUES (7, 20240229203000, 92, 1, 'x');"
        ),
    );
    assert_eq!(db::probe(&path).unwrap().unwrap().descript, "");
    let records = load(&path);
    let mut weight = entry(
        202402292030,
        &["70.1", "0", "0", "0", "84", "0", "0", "0", "1580", "0"],
        "",
    );
    weight.time.0 += 15;
    assert_eq!(records[Kind::Weight], numbered(7, [weight]));
    let mut expected = glucose(202402292030, "92", Meal::Before);
    expected.comment = "x".into();
    assert_eq!(records[Kind::Glucose], numbered(7, [expected]));
    open(&path).add(KIND, &pressure(), &go()).unwrap();
    assert_eq!(load(&path).count(), 3);
}

#[test]
fn integers_stay_integers() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let conn = Connection::open(&path).unwrap();
    for (sql, expected) in [
        ("SELECT typeof(systolic) FROM db_blood_pressure", "integer"),
        ("SELECT typeof(metabolic) FROM db_body_weight", "integer"),
        ("SELECT typeof(weight) FROM db_body_weight", "real"),
        ("SELECT typeof(glucose) FROM db_blood_glucose", "real"),
    ] {
        let found: String = conn.query_row(sql, [], |r| r.get(0)).unwrap();
        assert_eq!(found, expected, "{sql}");
    }
}

#[test]
fn sorts_by_time_then_number() {
    let dir = Folder::new();
    let mut list = sample()[KIND].clone();
    list[1].entry.time = list[0].entry.time;
    list.reverse();
    list[0].id = 99;
    let path = dir.create("a.db", "", &only(list));
    let order: Vec<_> = load(&path)[KIND].iter().map(|r| r.id).collect();
    assert_eq!(order, [100, 101, 102, 103, 99]);
}

#[test]
fn rejects_other_files() {
    let dir = Folder::new();
    fs::write(
        dir.path("text.db"),
        "hello, this is not a database".repeat(100),
    )
    .unwrap();
    fs::write(dir.path("empty.db"), "").unwrap();
    dir.sql("other.db", "CREATE TABLE t (x)");
    dir.sql(
        "eca.db",
        &OTHER.replace("Easy Health Record", "Easy Cash Account"),
    );
    dir.sql("norow.db", &OTHER.replace("INSERT", "-- "));
    for name in ["text.db", "empty.db", "other.db", "eca.db", "norow.db"] {
        assert!(matches!(db::probe(&dir.path(name)), Ok(None)), "{name}");
        assert!(
            matches!(Database::open(&dir.path(name)), Err(Error::NotOurs)),
            "{name}"
        );
    }
    assert!(db::probe(&dir.path("missing.db")).is_err());
    assert!(!dir.path("missing.db").exists());
}

#[test]
fn newer_versions_are_listed_but_not_opened() {
    let dir = Folder::new();
    let path = dir.sql(
        "new.db",
        "CREATE TABLE db_info (name TEXT, version INTEGER);
         INSERT INTO db_info VALUES ('Easy Health Record', 3);",
    );
    assert_eq!(db::probe(&path).unwrap().unwrap().access(), Access::TooNew);
    assert!(matches!(Database::open(&path), Err(Error::TooNew(3))));
}

#[test]
fn old_versions_are_read_only_and_can_be_saved_as_version_2() {
    let dir = Folder::new();
    let path = dir.sql(
        "old.db",
        &format!(
            "{} INSERT INTO db_body_weight VALUES
                 (7, 20130501221500, 70.5, 20, 0, 0, 0, 0, 0, 0, 0, 'x');
             INSERT INTO db_blood_pressure VALUES (7, 20130501221500, 120, 80, 0, NULL);",
            OTHER
                .replace("', 2, 5)", "', 1, 5)")
                .replace("'wc' REAL NOT NULL,", "")
        ),
    );
    let before = fs::read(&path).unwrap();
    let mut database = open(&path);
    assert_eq!(database.info().access(), Access::ReadOnly);
    assert!(matches!(
        database.add(KIND, &pressure(), &go()),
        Err(Error::ReadOnly)
    ));
    assert!(matches!(
        database.delete(KIND, 7, &go()),
        Err(Error::ReadOnly)
    ));
    assert!(matches!(
        database.set_descript("New", &go()),
        Err(Error::ReadOnly)
    ));
    let records = database.all(&go(), |_| {}).unwrap();
    let values = ["70.5", "20", "0", "0", "0", "0", "0", "0", "0", "0"];
    let expected = entry(201305012215, &values, "x");
    assert_eq!(records[Kind::Weight], numbered(7, [expected]));

    let new = dir.create("new.db", "Future", &records);
    drop(database);
    assert_eq!(load(&new), records);
    assert_eq!(open(&new).info().access(), Access::ReadWrite);
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn reading_does_not_change_the_file() {
    let dir = Folder::new();
    let plain = dir.create("a.db", "", &sample());
    let wal = dir.create("wal.db", "", &sample());
    Connection::open(&wal)
        .unwrap()
        .pragma_update(None, "journal_mode", "wal")
        .unwrap();
    for path in [plain, wal] {
        let before = fs::read(&path).unwrap();
        load(&path);
        db::probe(&path).unwrap();
        assert!(fs::read(&path).unwrap() == before, "{path:?}");
    }
    assert_eq!(dir.file_names(), ["a.db", "wal.db"]);
}

#[test]
fn recovers_after_a_crash_in_the_middle_of_a_write() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let other = Folder::new();
    {
        // Copying the file and its journal during a write is like losing power at that moment.
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch("PRAGMA cache_size = 1; BEGIN; DELETE FROM db_blood_pressure;")
            .unwrap();
        for i in 1000..4000 {
            conn.execute(
                "INSERT INTO db_blood_glucose VALUES (?, 20260101000000, 5, 0, '')",
                [i],
            )
            .unwrap();
        }
        fs::copy(&path, other.path("a.db")).unwrap();
        fs::copy(dir.path("a.db-journal"), other.path("a.db-journal")).unwrap();
        conn.execute_batch("ROLLBACK").unwrap();
    }
    assert!(db::probe(&other.path("a.db")).unwrap().is_some());
    assert_eq!(load(&other.path("a.db")), sample());
    assert_eq!(other.file_names(), ["a.db"]);
}

#[test]
fn reports_damaged_records() {
    for values in [
        "(7, 20240101080000, 5, 9, '')",
        "(7, 20240101080000, 'abc', 1, '')",
        "(7, 20240101080000, 1e300, 1, '')",
        "(7, 'abc', 5, 1, '')",
        "(7, 20240101, 5, 1, '')",
    ] {
        let dir = Folder::new();
        let path = dir.sql(
            "a.db",
            &format!("{OTHER} INSERT INTO db_blood_glucose VALUES {values};"),
        );
        let result = open(&path).all(&go(), |_| {});
        assert!(matches!(result, Err(Error::BadRecord(7))), "{values}");
    }
}

#[test]
fn loading_reports_progress_and_can_be_cancelled() {
    let dir = Folder::new();
    let mut records = only(numbered(0, vec![pressure(); 2500]));
    records[Kind::Weight] = sample()[Kind::Weight].clone();
    let path = dir.create("a.db", "", &records);
    let mut seen = Vec::new();
    open(&path).all(&go(), |n| seen.push(n)).unwrap();
    assert_eq!(seen, [2, 1002, 2002, 2502, 2502]);
    let cancel = go();
    let result = open(&path).all(&cancel, |_| cancel.cancel());
    assert!(matches!(result, Err(Error::Cancelled)));
}

// Changes

#[test]
fn adds_updates_and_deletes() {
    let dir = Folder::new();
    for kind in Kind::ALL {
        let path = dir.create(&format!("{}.db", kind.name()), "", &Records::default());
        let [first, second] = [0, 1].map(|i| sample()[kind][i].entry.clone());
        let id = open(&path).add(kind, &first, &go()).unwrap();
        assert!(id > 1_700_000_000);
        assert_eq!(load(&path)[kind], numbered(id, [first.clone()]));
        assert_eq!(load(&path).count(), 1);

        let changed = Entry {
            comment: "it's \"quoted\"".into(),
            ..second
        };
        open(&path).update(kind, id, &changed, &go()).unwrap();
        assert_eq!(load(&path)[kind], numbered(id, [changed]));

        open(&path).delete(kind, id, &go()).unwrap();
        assert_eq!(load(&path).count(), 0);
        let mut database = open(&path);
        let result = database.delete(kind, id, &go());
        assert!(matches!(result, Err(Error::NotFound)));
        let result = database.update(kind, id, &first, &go());
        assert!(matches!(result, Err(Error::NotFound)));
    }
}

#[test]
fn kinds_have_numbers_of_their_own() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    open(&path).delete(KIND, 100, &go()).unwrap();
    let records = load(&path);
    assert_eq!(records[KIND].len(), 4);
    assert_eq!(records[Kind::Weight], sample()[Kind::Weight]);
    assert_eq!(records[Kind::Glucose], sample()[Kind::Glucose]);
}

#[test]
fn numbers_never_collide() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &Records::default());
    let mut database = open(&path);
    let mut numbers: Vec<_> = (0..5)
        .map(|_| database.add(KIND, &pressure(), &go()).unwrap())
        .collect();
    numbers.dedup();
    assert_eq!(numbers.len(), 5);
    assert!(numbers.is_sorted());
}

#[test]
fn every_change_moves_last_modify_forward() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    // The clock has been ahead.
    let future = 4_000_000_000_i64;
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE db_info SET last_modify = ?", [future])
        .unwrap();
    let mut database = open(&path);
    let mut expected = future;
    let mut check = |result: easyhealthrecord::health::Result<()>| {
        result.unwrap();
        expected += 1;
        assert_eq!(last_modify(&path), expected);
    };
    check(database.add(KIND, &pressure(), &go()).map(drop));
    check(database.update(KIND, 100, &pressure(), &go()));
    check(database.delete(KIND, 100, &go()));
    check(database.set_descript("Notes", &go()));
}

#[test]
fn failures_and_no_ops_keep_last_modify() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let before = fs::read(&path).unwrap();
    let mut database = open(&path);
    assert!(database.delete(KIND, 1, &go()).is_err());
    let again = database.import(&sample(), &go(), |_| {}).unwrap();
    assert_eq!(again, Inserted::default());
    drop(database);
    assert!(fs::read(&path).unwrap() == before);
}

#[test]
fn long_decimals_from_other_versions_survive_an_update() {
    let dir = Folder::new();
    let path = dir.sql(
        "a.db",
        &format!(
            "{OTHER} INSERT INTO db_blood_glucose \
             VALUES (7, 20240101080000, 5.555555555555555, 1, '');"
        ),
    );
    let mut record = load(&path)[Kind::Glucose].remove(0);
    assert_eq!(number::plain(record.entry.values[0]), "5.56");
    record.entry.comment = "changed text".into();
    let mut database = open(&path);
    database
        .update(Kind::Glucose, 7, &record.entry, &go())
        .unwrap();
    let stored: f64 = Connection::open(&path)
        .unwrap()
        .query_row("SELECT glucose FROM db_blood_glucose", [], |r| r.get(0))
        .unwrap();
    assert_eq!(stored, 5.555555555555555);
}

#[test]
fn a_cancelled_write_changes_nothing() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let before = fs::read(&path).unwrap();
    let cancel = go();
    cancel.cancel();
    assert!(matches!(
        open(&path).add(KIND, &pressure(), &cancel),
        Err(Error::Cancelled)
    ));
    let cancel = go();
    let more = only(numbered(1000, vec![pressure(); 3000]));
    let result = open(&path).import(&more, &cancel, |n| {
        if n > 0 {
            cancel.cancel()
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(fs::read(&path).unwrap() == before);
}

#[test]
fn cancels_while_another_program_holds_the_lock() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let other = Connection::open(&path).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let cancel = go();
    let flag = cancel.clone();
    let start = Instant::now();
    let waiting = {
        let path = path.clone();
        std::thread::spawn(move || open(&path).add(KIND, &pressure(), &flag))
    };
    std::thread::sleep(Duration::from_millis(300));
    cancel.cancel();
    assert!(matches!(waiting.join().unwrap(), Err(Error::Cancelled)));
    assert!(start.elapsed() < Duration::from_secs(2));

    // It goes on by itself once the lock is released.
    let waiting = {
        let path = path.clone();
        std::thread::spawn(move || open(&path).add(KIND, &pressure(), &go()))
    };
    std::thread::sleep(Duration::from_millis(300));
    other.execute_batch("ROLLBACK").unwrap();
    waiting.join().unwrap().unwrap();
    assert_eq!(load(&path)[KIND].len(), 6);
}

#[test]
fn import_skips_existing_numbers_without_comparing() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let mut incoming = only(numbered(104, [pressure(), pressure()]));
    incoming[Kind::Weight] = numbered(500, [sample()[Kind::Weight][0].entry.clone()]);
    let preview = || open(&path).preview_import(&incoming, &go()).unwrap();
    let mut expected = Inserted::default();
    expected[KIND] = 1;
    expected[Kind::Weight] = 1;
    assert_eq!(preview(), expected);
    assert_eq!(load(&path), sample(), "the preview changes nothing");
    let result = open(&path).import(&incoming, &go(), |_| {}).unwrap();
    assert_eq!((result, result.total()), (expected, 2));
    assert_eq!(preview(), Inserted::default());
    let records = load(&path);
    assert_eq!(records.count(), sample().count() + 2);
    assert_eq!(records[KIND][0], sample()[KIND][0]);
}

// Files

#[test]
fn checks_file_names() {
    assert_eq!(
        files::file_name(" \u{5bb6}\u{7528} ").unwrap(),
        "\u{5bb6}\u{7528}.db"
    );
    assert_eq!(files::file_name("a.DB").unwrap(), "a.DB");
    assert_eq!(files::file_name("2026.home").unwrap(), "2026.home.db");
    assert_eq!(files::file_name("console").unwrap(), "console.db");
    for (name, error) in [
        ("", NameError::Empty),
        ("  ", NameError::Empty),
        (".db", NameError::Empty),
        ("a/b", NameError::Forbidden),
        ("a\\b", NameError::Forbidden),
        ("a:b", NameError::Forbidden),
        ("a?.db", NameError::Forbidden),
        ("a\nb", NameError::Forbidden),
        (".a", NameError::Forbidden),
        ("con", NameError::Reserved),
        ("COM1.db", NameError::Reserved),
        ("nul.x", NameError::Reserved),
    ] {
        assert_eq!(files::file_name(name), Err(error), "{name:?}");
    }
    assert_eq!(
        files::file_name(&"\u{9577}".repeat(100)),
        Err(NameError::TooLong)
    );
}

#[test]
fn lists_databases() {
    let dir = Folder::new();
    dir.create("b.db", "Two", &Records::default());
    dir.create("A.db", "One", &sample());
    dir.create(".hidden.db", "", &Records::default());
    dir.sql("other.db", "CREATE TABLE t (x)");
    fs::write(dir.path("note.txt"), "").unwrap();
    // A valid header with damaged content.
    let mut broken = fs::read(dir.path("A.db")).unwrap();
    broken[100..].fill(0xff);
    fs::write(dir.path("broken.db"), broken).unwrap();

    let mut seen = Vec::new();
    let listing = files::list(dir.0.path(), |n, total| seen.push((n, total))).unwrap();
    let names: Vec<_> = listing
        .files
        .iter()
        .map(|f| (&*f.name, &*f.info.descript))
        .collect();
    assert_eq!(names, [("A.db", "One"), ("b.db", "Two")]);
    assert_eq!(
        listing.failed.iter().map(|f| &*f.0).collect::<Vec<_>>(),
        ["broken.db"]
    );
    assert_eq!((seen[0], *seen.last().unwrap()), ((0, 4), (4, 4)));
    assert!(
        files::list(&dir.path("missing"), |_, _| {})
            .unwrap()
            .files
            .is_empty()
    );
}

#[test]
fn renames_and_deletes() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    dir.create("b.db", "", &Records::default());
    assert!(matches!(
        files::rename(&path, "B.db"),
        Err(Error::FileExists)
    ));
    let path = files::rename(&path, "A.db").unwrap();
    let path = files::rename(&path, "c.db").unwrap();
    assert_eq!(load(&path), sample());
    assert_eq!(dir.file_names(), ["b.db", "c.db"]);
    fs::write(dir.path("c.db-journal"), "").unwrap();
    files::delete(&path).unwrap();
    assert_eq!(dir.file_names(), ["b.db"]);
    assert!(files::delete(&path).is_err());
}

#[test]
fn copies_without_changing_a_byte() {
    let dir = Folder::new();
    let backup = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let to = backup.path("a.db");
    files::copy(&path, &to, false).unwrap();
    assert!(fs::read(&path).unwrap() == fs::read(&to).unwrap());

    open(&path).delete(KIND, 100, &go()).unwrap();
    assert!(matches!(
        files::copy(&path, &to, false),
        Err(Error::FileExists)
    ));
    assert_eq!(load(&to)[KIND].len(), 5);
    files::copy(&path, &to, true).unwrap();
    assert_eq!(load(&to)[KIND].len(), 4);

    assert!(matches!(
        files::copy(&path, &path, true),
        Err(Error::SameFile)
    ));
    let other = dir.sql("other.db", "CREATE TABLE t (x)");
    assert!(matches!(
        files::copy(&other, &to, true),
        Err(Error::NotOurs)
    ));
    assert_eq!(load(&to)[KIND].len(), 4);
    assert_eq!(backup.file_names(), ["a.db"]);
}

// Values

fn field(kind: Kind, name: &str) -> &'static Field {
    kind.fields().iter().find(|f| f.name == name).unwrap()
}

#[test]
fn parses_numbers() {
    let (weight, fat) = (field(Kind::Weight, "weight"), field(Kind::Weight, "fat"));
    let (age, pulse) = (field(Kind::Weight, "age"), field(KIND, "pulse"));
    for (input, field, expected) in [
        ("70", weight, "70"),
        (" 70.25 ", weight, "70.25"),
        ("999999.99", weight, "999999.99"),
        ("", fat, "0"),
        ("0", fat, "0"),
        ("", pulse, "0"),
        ("38", age, "38"),
    ] {
        assert_eq!(number::parse(input, field), Ok(number(expected)));
    }
    for (input, field, error) in [
        (" ", weight, NumberError::Missing),
        ("0.00", weight, NumberError::Missing),
        ("", field(KIND, "diastolic"), NumberError::Missing),
        ("abc", weight, NumberError::NotNumber),
        ("-5", weight, NumberError::NotNumber),
        ("1,000", weight, NumberError::NotNumber),
        (".5", weight, NumberError::NotNumber),
        ("5.", weight, NumberError::NotNumber),
        ("1e3", weight, NumberError::NotNumber),
        ("\u{ff11}\u{ff12}", weight, NumberError::NotNumber),
        ("70.255", weight, NumberError::TooManyDecimals),
        ("1234567", weight, NumberError::TooManyDigits),
        ("38.5", age, NumberError::NotInteger),
    ] {
        assert_eq!(number::parse(input, field), Err(error), "{input:?}");
    }
}

#[test]
fn shows_numbers() {
    for (value, plain) in [
        ("0", ""),
        ("70.50", "70.5"),
        ("5.555", "5.56"),
        ("120", "120"),
    ] {
        assert_eq!(number::plain(number(value)), plain);
    }
    let decimals = |list: &[&str]| number::decimals(list.iter().map(|s| number(s)));
    assert_eq!(decimals(&[]), 0);
    assert_eq!(decimals(&["70", "70.50"]), 1);
    assert_eq!(decimals(&["70", "70.123", "1"]), 2);
    assert_eq!(number::fixed(number("70"), 1), "70.0");
    assert_eq!(number::fixed(number("70.255"), 2), "70.26");
}

// Statistics and export

#[test]
fn the_range_includes_all_of_its_last_day() {
    let list = &sample()[KIND];
    let count = |from, to| stats::position(list, &(Date(from)..=Date(to))).len();
    assert_eq!(count(20260115, 20260220), 4);
    assert_eq!(count(20260115, 20260115), 2);
    assert_eq!(count(20260116, 20260219), 0);
    assert_eq!(count(20250101, 20271231), 5);
    assert_eq!(count(20260301, 20260101), 0);
}

#[test]
fn groups_by_month() {
    let months = stats::months(&sample()[KIND]);
    let view: Vec<_> = months
        .iter()
        .map(|m| (m.year_month, m.range.clone()))
        .collect();
    assert_eq!(view, [(202601, 0..2), (202602, 2..4), (202603, 4..5)]);
    assert!(stats::months(&[]).is_empty());
}

#[test]
fn summarizes_what_was_measured() {
    let view = |kind| -> Vec<(Subject, [String; 4], usize)> {
        stats::summaries(kind, &sample()[kind])
            .into_iter()
            .map(|s| {
                let numbers = [s.min, s.latest, s.max, s.average].map(|n| n.to_string());
                (s.subject, numbers, s.points.len())
            })
            .collect()
    };
    let row = |subject, numbers: [&str; 4], count| (subject, numbers.map(String::from), count);
    let pulse = Subject::Field(field(KIND, "pulse"));
    assert_eq!(view(KIND)[2], row(pulse, ["60", "65", "71", "64.50"], 4));
    // The second weight has nothing else.
    let weight = view(Kind::Weight);
    assert_eq!(weight.len(), 10);
    let subject = Subject::Field(field(Kind::Weight, "weight"));
    let expected = ["69.85", "69.85", "70.5", "70.18"];
    assert_eq!(weight[0], row(subject, expected, 2));
    assert_eq!(weight[1].2, 1);
    let meals: Vec<_> = view(Kind::Glucose).into_iter().map(|s| s.0).collect();
    assert_eq!(meals, Meal::ALL.map(Subject::Meal));
    assert!(stats::summaries(KIND, &[]).is_empty());
}

#[test]
fn the_latest_values_skip_what_was_not_measured() {
    let latest = |kind| stats::latest(kind, &sample()[kind]);
    let weight = latest(Kind::Weight);
    assert_eq!(weight[0], Some(number("69.85")));
    assert_eq!(weight[1], Some(number("22.1")));
    assert_eq!(stats::latest(KIND, &[]), [None; 3]);
}

#[test]
fn exports_csv() {
    let labels = |fields: &[&str]| csv::Labels {
        id: "ID".into(),
        time: "Date".into(),
        fields: fields.iter().map(|s| s.to_string()).collect(),
        meal: "Meal".into(),
        meals: ["Normal", "Before", "After"].map(String::from),
        comment: "Comment".into(),
    };
    let export = |kind, entry, labels| {
        let mut out = Vec::new();
        csv::write(&mut out, kind, &numbered(7, [entry]), &labels).unwrap();
        String::from_utf8(out).unwrap()
    };
    assert_eq!(
        export(
            KIND,
            entry(202603012030, &["120", "80", "0"], "say \"\u{597d}\",\nnext"),
            labels(&["Systolic", "Diastolic", "Pulse"]),
        ),
        "\u{feff}ID,Date,Systolic,Diastolic,Pulse,Comment\r\n\
         7,2026-03-01 20:30,120,80,,\"say \"\"\u{597d}\"\",\nnext\"\r\n"
    );
    assert_eq!(
        export(
            Kind::Glucose,
            glucose(202603010005, "5.60", Meal::After),
            labels(&["Glucose"]),
        ),
        "\u{feff}ID,Date,Glucose,Meal,Comment\r\n7,2026-03-01 00:05,5.6,After,\"\"\r\n"
    );
}

/// Run by hand: `cargo test --release -- --ignored --nocapture`
#[test]
#[ignore]
fn handles_a_hundred_thousand() {
    let dir = Folder::new();
    let records = only(numbered(0, vec![pressure(); 100_000]));
    let time = |name: &str, f: &mut dyn FnMut()| {
        let start = Instant::now();
        f();
        println!("{name}: {:?}", start.elapsed());
    };
    let mut path = PathBuf::new();
    time("create", &mut || path = dir.create("a.db", "", &records));
    let mut loaded = Records::default();
    time("load", &mut || loaded = load(&path));
    assert_eq!(loaded, records);
    time("statistics", &mut || {
        drop(stats::summaries(KIND, &loaded[KIND]))
    });
    time("import again", &mut || {
        open(&path).import(&records, &go(), |_| {}).unwrap();
    });
}
