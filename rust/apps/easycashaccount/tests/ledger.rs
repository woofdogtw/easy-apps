use easycashaccount::ledger::{
    Access, Cancel, Database, Date, Entry, Error, Kind, Money, Transaction, csv,
    db::{self, Inserted},
    files::{self, NameError},
    money::{self, MoneyError},
    search::{self, Conditions},
    stats::{self, Sums},
};
use rusqlite::{Connection, params};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::TempDir;

fn money(s: &str) -> Money {
    s.parse().unwrap()
}

fn entry(
    date: i32,
    type_name: &str,
    kind: Kind,
    amount: &str,
    descript: &str,
    location: &str,
) -> Entry {
    Entry {
        date: Date(date),
        type_name: type_name.into(),
        kind,
        money: money(amount),
        descript: descript.into(),
        location: location.into(),
    }
}

fn lunch() -> Entry {
    entry(20260301, "Food", Kind::Expense, "120.5", "Lunch", "Taipei")
}

fn sample() -> Vec<Transaction> {
    [
        entry(20260115, "Salary", Kind::Income, "50000", "January", "Bank"),
        entry(20260115, "Food", Kind::Expense, "0.1", "ABC Store", ""),
        entry(20260220, "Food", Kind::Expense, "0.2", "", "abc market"),
        entry(20260220, "Transport", Kind::Expense, "30", "Bus", "Taipei"),
        entry(20260301, "Food", Kind::Budget, "3000", "", ""),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, entry)| Transaction {
        no: 100 + i as i64,
        entry,
    })
    .collect()
}

struct Folder(TempDir);

impl Folder {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn create(&self, name: &str, descript: &str, list: &[Transaction]) -> PathBuf {
        let path = self.path(name);
        db::create(
            &path,
            descript,
            &db::types_in(list),
            list,
            &Cancel::default(),
            |_| {},
        )
        .unwrap();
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

fn load(path: &Path) -> Vec<Transaction> {
    open(path).transactions(&Cancel::default(), |_| {}).unwrap()
}

fn last_modify(path: &Path) -> i64 {
    db::probe(path).unwrap().unwrap().last_modify
}

fn go() -> Cancel {
    Cancel::default()
}

/// The Kotlin version quotes the column names and has an additional index.
const KOTLIN: &str = "
CREATE TABLE db_info ('name' TEXT NOT NULL,'version' INTEGER NOT NULL,
'descript' TEXT,'last_modify' INTEGER NOT NULL);
CREATE UNIQUE INDEX db_info_idx_name ON db_info (name);
CREATE TABLE db_trans_type ('type_name' TEXT NOT NULL UNIQUE);
CREATE TABLE db_transaction ('no' INTEGER NOT NULL UNIQUE,'date' INTEGER NOT NULL,
'type' TEXT NOT NULL, 'in_out' INTEGER NOT NULL,'money' REAL NOT NULL,'descript' TEXT,
'location' TEXT,PRIMARY KEY(no));
INSERT INTO db_info (name, version, last_modify) VALUES ('Easy Cash Account', 2, 5);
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
    assert_eq!(
        open(&path).types().unwrap(),
        ["Salary", "Food", "Transport"]
    );
    assert_eq!(dir.file_names(), ["a.db"]);
}

#[test]
fn an_empty_database_is_never_newer_than_the_remote() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &[]);
    assert_eq!(last_modify(&path), 0);
    open(&path).set_descript("Notes", &go()).unwrap();
    assert!(last_modify(&path) > 1_700_000_000);
}

#[test]
fn create_never_overwrites() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let result = db::create(&path, "", &[], &[], &go(), |_| {});
    assert!(matches!(result, Err(Error::FileExists)));
    assert_eq!(load(&path).len(), 5);
    assert_eq!(dir.file_names(), ["a.db"]);
}

#[test]
fn cancelled_create_leaves_nothing() {
    let dir = Folder::new();
    let cancel = go();
    let list = sample();
    let result = db::create(&dir.path("a.db"), "", &[], &list, &cancel, |_| {
        cancel.cancel()
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(dir.file_names().is_empty());
}

#[test]
fn reads_files_from_the_kotlin_version() {
    let dir = Folder::new();
    let path = dir.sql(
        "k.db",
        &format!(
            "{KOTLIN} INSERT INTO db_transaction VALUES (7, 20240229, 'Food', 1, 100, NULL, NULL);"
        ),
    );
    assert_eq!(db::probe(&path).unwrap().unwrap().descript, "");
    let expected = entry(20240229, "Food", Kind::Expense, "100", "", "");
    assert_eq!(
        load(&path),
        [Transaction {
            no: 7,
            entry: expected
        }]
    );
    open(&path).add(&lunch(), &go()).unwrap();
    assert_eq!(load(&path).len(), 2);
}

#[test]
fn sorts_by_date_then_number() {
    let dir = Folder::new();
    let mut list = sample();
    list.reverse();
    list[0].no = 999;
    let path = dir.create("a.db", "", &list);
    let order: Vec<_> = load(&path).iter().map(|t| (t.entry.date.0, t.no)).collect();
    assert_eq!(
        order,
        [
            (20260115, 100),
            (20260115, 101),
            (20260220, 102),
            (20260220, 103),
            (20260301, 999)
        ]
    );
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
        "ehr.db",
        &KOTLIN.replace("Easy Cash Account", "Easy Health Record"),
    );
    dir.sql("norow.db", &KOTLIN.replace("INSERT", "-- "));
    for name in ["text.db", "empty.db", "other.db", "ehr.db", "norow.db"] {
        assert!(matches!(db::probe(&dir.path(name)), Ok(None)), "{name}");
        assert!(
            matches!(Database::open(&dir.path(name)), Err(Error::NotLedger)),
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
         INSERT INTO db_info VALUES ('Easy Cash Account', 3);",
    );
    assert_eq!(db::probe(&path).unwrap().unwrap().access(), Access::TooNew);
    assert!(matches!(Database::open(&path), Err(Error::TooNew(3))));
}

#[test]
fn old_versions_are_read_only_and_can_be_saved_as_version_2() {
    let dir = Folder::new();
    let midnight = jiff::civil::date(2013, 5, 1)
        .to_zoned_datetime(jiff::tz::TimeZone::system())
        .unwrap()
        .timestamp()
        .as_second();
    let path = dir.sql(
        "old.db",
        &format!(
            "{} INSERT INTO db_trans_type VALUES ('Food');
             INSERT INTO db_transaction VALUES (7, {midnight}, 'Food', 1, 100, 'x', 'y');",
            KOTLIN.replace("', 2, 5)", "', 1, 5)")
        ),
    );
    let before = fs::read(&path).unwrap();
    let mut database = open(&path);
    assert_eq!(database.info().access(), Access::ReadOnly);
    assert!(matches!(
        database.add(&lunch(), &go()),
        Err(Error::ReadOnly)
    ));
    assert!(matches!(database.delete(7, &go()), Err(Error::ReadOnly)));
    assert!(matches!(
        database.add_type("New", &go()),
        Err(Error::ReadOnly)
    ));
    assert!(matches!(
        database.set_descript("New", &go()),
        Err(Error::ReadOnly)
    ));
    let list = database.transactions(&go(), |_| {}).unwrap();
    assert_eq!(list[0].entry.date, Date(20130501));

    let new = dir.path("new.db");
    db::create(
        &new,
        "Future",
        &database.types().unwrap(),
        &list,
        &go(),
        |_| {},
    )
    .unwrap();
    drop(database);
    assert_eq!(load(&new), list);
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
        conn.execute_batch("PRAGMA cache_size = 1; BEGIN; DELETE FROM db_transaction;")
            .unwrap();
        for i in 0..2000 {
            conn.execute(
                "INSERT INTO db_trans_type VALUES (?)",
                [format!("type {i}")],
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
fn reports_damaged_transactions() {
    for values in [
        "(7, 20240101, 'x', 9, 1, '', '')",
        "(7, 20240101, 'x', 1, 'abc', '', '')",
        "(7, 20240101, 'x', 1, 1e300, '', '')",
        "(7, 'abc', 'x', 1, 1, '', '')",
    ] {
        let dir = Folder::new();
        let path = dir.sql(
            "a.db",
            &format!("{KOTLIN} INSERT INTO db_transaction VALUES {values};"),
        );
        let result = open(&path).transactions(&go(), |_| {});
        assert!(matches!(result, Err(Error::BadTransaction(7))), "{values}");
    }
}

#[test]
fn loading_reports_progress_and_can_be_cancelled() {
    let dir = Folder::new();
    let list: Vec<_> = (0..2500)
        .map(|no| Transaction { no, entry: lunch() })
        .collect();
    let path = dir.create("a.db", "", &list);
    let mut seen = Vec::new();
    open(&path).transactions(&go(), |n| seen.push(n)).unwrap();
    assert_eq!(seen, [1000, 2000, 2500]);
    let cancel = go();
    let result = open(&path).transactions(&cancel, |_| cancel.cancel());
    assert!(matches!(result, Err(Error::Cancelled)));
}

// Changes

#[test]
fn adds_updates_and_deletes() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &[]);
    let no = open(&path).add(&lunch(), &go()).unwrap();
    assert!(no > 1_700_000_000);
    assert_eq!(load(&path), [Transaction { no, entry: lunch() }]);

    let changed = entry(
        20251231,
        "Transport",
        Kind::Budget,
        "-3",
        "it's \"quoted\"",
        "",
    );
    open(&path).update(no, &changed, &go()).unwrap();
    assert_eq!(load(&path), [Transaction { no, entry: changed }]);

    open(&path).delete(no, &go()).unwrap();
    assert!(load(&path).is_empty());
    assert!(matches!(
        open(&path).delete(no, &go()),
        Err(Error::NotFound)
    ));
    assert!(matches!(
        open(&path).update(no, &lunch(), &go()),
        Err(Error::NotFound)
    ));
}

#[test]
fn numbers_never_collide() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &[]);
    let mut database = open(&path);
    let mut numbers: Vec<_> = (0..5)
        .map(|_| database.add(&lunch(), &go()).unwrap())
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
    let mut check = |result: easycashaccount::ledger::Result<()>| {
        result.unwrap();
        expected += 1;
        assert_eq!(last_modify(&path), expected);
    };
    check(database.add(&lunch(), &go()).map(drop));
    check(database.update(100, &lunch(), &go()));
    check(database.delete(100, &go()));
    check(database.add_type("New", &go()));
    check(database.rename_type("New", "Newer", false, &go()).map(drop));
    check(database.delete_type("Newer", &go()));
    check(database.set_descript("Notes", &go()));
}

#[test]
fn failures_and_no_ops_keep_last_modify() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let before = fs::read(&path).unwrap();
    let mut database = open(&path);
    assert!(database.delete(1, &go()).is_err());
    assert!(database.add_type("Food", &go()).is_err());
    assert!(database.delete_type("Food", &go()).is_err());
    assert!(
        database
            .rename_type("Food", "Salary", false, &go())
            .is_err()
    );
    assert_eq!(
        database.rename_type("Food", "Food", false, &go()).unwrap(),
        0
    );
    let again = database
        .import(&["Food".into()], &sample(), &go(), |_| {})
        .unwrap();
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
            "{KOTLIN} INSERT INTO db_transaction \
             VALUES (7, 20240101, 'x', 1, 33.333333333333336, '', '');"
        ),
    );
    let mut t = load(&path).remove(0);
    assert_eq!(money::display(t.entry.money), "33.333");
    t.entry.descript = "changed text".into();
    open(&path).update(7, &t.entry, &go()).unwrap();
    let stored: f64 = Connection::open(&path)
        .unwrap()
        .query_row("SELECT money FROM db_transaction", [], |r| r.get(0))
        .unwrap();
    assert_eq!(stored, 33.333333333333336);
}

#[test]
fn a_cancelled_write_changes_nothing() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let before = fs::read(&path).unwrap();
    let cancel = go();
    cancel.cancel();
    assert!(matches!(
        open(&path).add(&lunch(), &cancel),
        Err(Error::Cancelled)
    ));
    let cancel = go();
    let more: Vec<_> = (1000..4000)
        .map(|no| Transaction { no, entry: lunch() })
        .collect();
    let result = open(&path).import(&["New".into()], &more, &cancel, |n| {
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
        std::thread::spawn(move || open(&path).add(&lunch(), &flag))
    };
    std::thread::sleep(Duration::from_millis(300));
    cancel.cancel();
    assert!(matches!(waiting.join().unwrap(), Err(Error::Cancelled)));
    assert!(start.elapsed() < Duration::from_secs(2));

    // It goes on by itself once the lock is released.
    let waiting = {
        let path = path.clone();
        std::thread::spawn(move || open(&path).add(&lunch(), &go()))
    };
    std::thread::sleep(Duration::from_millis(300));
    other.execute_batch("ROLLBACK").unwrap();
    waiting.join().unwrap().unwrap();
    assert_eq!(load(&path).len(), 6);
}

// Types

#[test]
fn manages_types() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let mut database = open(&path);
    assert!(matches!(
        database.add_type("Food", &go()),
        Err(Error::TypeExists)
    ));
    assert!(matches!(
        database.add_type("", &go()),
        Err(Error::EmptyType)
    ));
    assert!(matches!(
        database.delete_type("Food", &go()),
        Err(Error::TypeInUse(3))
    ));
    assert_eq!(database.type_usage("Food").unwrap(), 3);
    assert!(matches!(
        database.rename_type("Food", "", false, &go()),
        Err(Error::EmptyType)
    ));
    assert!(matches!(
        database.rename_type("Missing", "x", false, &go()),
        Err(Error::NotFound)
    ));

    assert_eq!(
        database.rename_type("Food", "Meals", false, &go()).unwrap(),
        3
    );
    assert_eq!(database.types().unwrap(), ["Salary", "Meals", "Transport"]);

    assert!(matches!(
        database.rename_type("Meals", "Transport", false, &go()),
        Err(Error::TypeExists)
    ));
    assert_eq!(
        database
            .rename_type("Meals", "Transport", true, &go())
            .unwrap(),
        3
    );
    assert_eq!(database.types().unwrap(), ["Salary", "Transport"]);
    assert_eq!(database.type_usage("Transport").unwrap(), 4);

    database.add_type("New", &go()).unwrap();
    database.delete_type("New", &go()).unwrap();
    assert_eq!(database.types().unwrap(), ["Salary", "Transport"]);
}

#[test]
fn import_skips_existing_numbers_without_comparing() {
    let dir = Folder::new();
    let path = dir.create("a.db", "", &sample());
    let incoming = [
        Transaction {
            no: 100,
            entry: lunch(),
        },
        Transaction {
            no: 500,
            entry: lunch(),
        },
    ];
    let types = ["Food".into(), "New".into()];
    let preview = |types, list| open(&path).preview_import(types, list, &go()).unwrap();
    let expected = Inserted {
        types: 1,
        transactions: 1,
    };
    assert_eq!(preview(&types, &incoming), expected);
    assert_eq!(load(&path), sample(), "the preview changes nothing");
    let result = open(&path)
        .import(&types, &incoming, &go(), |_| {})
        .unwrap();
    assert_eq!(result, expected);
    assert_eq!(preview(&types, &incoming), Inserted::default());
    let list = load(&path);
    assert_eq!(list.len(), 6);
    assert_eq!(list[0], sample()[0]);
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
    dir.create("b.db", "Two", &[]);
    dir.create("A.db", "One", &sample());
    dir.create(".hidden.db", "", &[]);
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
    dir.create("b.db", "", &[]);
    assert!(matches!(
        files::rename(&path, "B.db"),
        Err(Error::FileExists)
    ));
    let path = files::rename(&path, "A.db").unwrap();
    let path = files::rename(&path, "c.db").unwrap();
    assert_eq!(load(&path).len(), 5);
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

    open(&path).delete(100, &go()).unwrap();
    assert!(matches!(
        files::copy(&path, &to, false),
        Err(Error::FileExists)
    ));
    assert_eq!(load(&to).len(), 5);
    files::copy(&path, &to, true).unwrap();
    assert_eq!(load(&to).len(), 4);

    assert!(matches!(
        files::copy(&path, &path, true),
        Err(Error::SameFile)
    ));
    let other = dir.sql("other.db", "CREATE TABLE t (x)");
    assert!(matches!(
        files::copy(&other, &to, true),
        Err(Error::NotLedger)
    ));
    assert_eq!(load(&to).len(), 4);
    assert_eq!(backup.file_names(), ["a.db"]);
}

// Amounts

#[test]
fn parses_money() {
    for (input, expected) in [
        ("120", "120"),
        (" -0.125 ", "-0.125"),
        ("999999999999.999", "999999999999.999"),
    ] {
        assert_eq!(money::parse(input), Ok(money(expected)));
    }
    for (input, error) in [
        (" ", MoneyError::Empty),
        ("abc", MoneyError::NotNumber),
        ("1+2", MoneyError::NotNumber),
        ("1,000", MoneyError::NotNumber),
        ("-", MoneyError::NotNumber),
        (".5", MoneyError::NotNumber),
        ("5.", MoneyError::NotNumber),
        ("--5", MoneyError::NotNumber),
        ("1e3", MoneyError::NotNumber),
        ("\u{ff11}\u{ff12}", MoneyError::NotNumber),
        ("0.1234", MoneyError::TooManyDecimals),
        ("1234567890123", MoneyError::TooManyDigits),
    ] {
        assert_eq!(money::parse(input), Err(error), "{input:?}");
    }
}

#[test]
fn shows_money() {
    for (value, display, plain) in [
        ("0", "0", "0"),
        ("120.500", "120.5", "120.5"),
        ("-1234567.8", "-1,234,567.8", "-1234567.8"),
        ("999.9995", "1,000", "1000"),
        ("-0.0001", "0", "0"),
        ("100", "100", "100"),
        ("123456", "123,456", "123456"),
    ] {
        assert_eq!(
            (&*money::display(money(value)), &*money::plain(money(value))),
            (display, plain)
        );
    }
}

#[test]
fn every_allowed_amount_survives_the_database() {
    let dir = Folder::new();
    let amounts = [
        "0.1",
        "0.001",
        "999999999999.999",
        "-999999999999.999",
        "123456789012.345",
        "0",
    ];
    let list: Vec<_> = amounts
        .iter()
        .enumerate()
        .map(|(i, a)| Transaction {
            no: i as i64,
            entry: entry(20260101, "x", Kind::Income, a, "", ""),
        })
        .collect();
    let path = dir.create("a.db", "", &list);
    assert_eq!(load(&path), list);
}

// Search and statistics

fn found(conditions: Conditions) -> Vec<i64> {
    search::search(&sample(), &conditions)
        .iter()
        .map(|t| t.no)
        .collect()
}

#[test]
fn searches() {
    let text = |s: &str| Some(s.to_string());
    let food = Conditions {
        type_name: text("OO"),
        ..Default::default()
    };
    assert_eq!(found(food.clone()), [101, 102, 104]);
    assert_eq!(
        found(Conditions {
            kind: Some(Kind::Expense),
            ..food.clone()
        }),
        [101, 102]
    );
    assert_eq!(
        found(Conditions {
            kind: Some(Kind::Income),
            any: true,
            ..food
        }),
        [100, 101, 102, 104]
    );
    assert_eq!(
        found(Conditions {
            descript: text("abc"),
            ..Default::default()
        }),
        [101]
    );
    assert_eq!(
        found(Conditions {
            location: text("ABC"),
            ..Default::default()
        }),
        [102]
    );
    // `%` and `_` are not wildcards.
    assert!(
        found(Conditions {
            descript: text("%"),
            ..Default::default()
        })
        .is_empty()
    );
    let range = Some(Date(20260115)..=Date(20260220));
    assert_eq!(
        found(Conditions {
            date: range,
            ..Default::default()
        }),
        [100, 101, 102, 103]
    );
    let range = Some(money("0.1")..=money("30"));
    assert_eq!(
        found(Conditions {
            money: range,
            ..Default::default()
        }),
        [101, 102, 103]
    );
    assert!(found(Conditions::default()).is_empty());
    assert!(
        found(Conditions {
            any: true,
            ..Default::default()
        })
        .is_empty()
    );
}

#[test]
fn limits_the_display_range() {
    let list = sample();
    let count = |from, to| search::position(&list, &(Date(from)..=Date(to))).len();
    assert_eq!(count(20260115, 20260220), 4);
    assert_eq!(count(20260116, 20260219), 0);
    assert_eq!(count(20250101, 20271231), 5);
    assert_eq!(count(20260301, 20260101), 0);
}

#[test]
fn sums_are_exact() {
    let list = sample();
    let sums = Sums::of(&list);
    assert_eq!(sums.expense, money("30.3"));
    assert_eq!(sums.remain(), money("52969.7"));
    let months = stats::months(&list);
    let view: Vec<_> = months
        .iter()
        .map(|m| (m.year_month, m.range.clone(), m.sums.expense))
        .collect();
    assert_eq!(
        view,
        [
            (202601, 0..2, money("0.1")),
            (202602, 2..4, money("30.2")),
            (202603, 4..5, money("0"))
        ]
    );
    let types = stats::by_type(&list);
    assert_eq!(
        types.iter().map(|t| &*t.0).collect::<Vec<_>>(),
        ["Salary", "Food", "Transport"]
    );
    assert_eq!(types[1].1.remain(), money("2999.7"));
}

#[test]
fn splits_the_remainder_over_the_days_left() {
    let daily = |remain, today, end| stats::daily_remain(money(remain), Date(today), Date(end));
    assert_eq!(daily("100", 20260228, 20260302), Some(money("33.333")));
    assert_eq!(daily("-200", 20260228, 20260302), Some(money("-66.667")));
    assert_eq!(daily("100", 20260301, 20260301), Some(money("100")));
    assert_eq!(daily("100", 20260302, 20260301), None);
    assert_eq!(daily("400", 20240101, 20251231), Some(money("0.547")));
}

#[test]
fn shares_are_sorted_by_value() {
    let view = |kind| -> Vec<(String, String)> {
        stats::shares(&sample(), kind)
            .into_iter()
            .map(|s| (s.type_name, s.percent.to_string()))
            .collect()
    };
    let row = |name: &str, percent: &str| (name.to_string(), percent.to_string());
    assert_eq!(
        view(Kind::Expense),
        [
            row("Transport", "99.01"),
            row("Food", "0.99"),
            row("Salary", "0.00")
        ]
    );
    assert_eq!(view(Kind::Income)[0], row("Salary", "100.00"));
    assert!(stats::shares(&[], Kind::Income).is_empty());
    let only_income = &sample()[..1];
    assert_eq!(
        stats::shares(only_income, Kind::Budget)[0]
            .percent
            .to_string(),
        "0.00"
    );
}

#[test]
fn exports_csv() {
    let labels = csv::Labels {
        columns: [
            "No.",
            "Date",
            "Type",
            "In/Exp",
            "Money",
            "Description",
            "Location",
        ],
        kinds: ["Income", "Expense", "Budget"],
    };
    let list = [Transaction {
        no: 7,
        entry: entry(
            20260301,
            "Food",
            Kind::Expense,
            "1234.50",
            "say \"\u{597d}\",\nnext",
            "",
        ),
    }];
    let mut out = Vec::new();
    csv::write(&mut out, &list, &labels).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "\u{feff}No.,Date,Type,In/Exp,Money,Description,Location\r\n\
         7,2026-03-01,\"Food\",Expense,1234.5,\"say \"\"\u{597d}\"\",\nnext\",\"\"\r\n"
    );
}

/// The specification asks for hundreds of thousands of rows. Run by hand:
/// `cargo test --release -- --ignored --nocapture`
#[test]
#[ignore]
fn handles_hundreds_of_thousands() {
    let dir = Folder::new();
    let list: Vec<_> = (0..500_000)
        .map(|i| Transaction {
            no: i,
            entry: entry(
                20000101 + (i as i32 % 25) * 10000,
                "Food",
                Kind::Expense,
                "12.34",
                "some text",
                "Taipei",
            ),
        })
        .collect();
    let time = |name: &str, f: &mut dyn FnMut()| {
        let start = Instant::now();
        f();
        println!("{name}: {:?}", start.elapsed());
    };
    let mut path = PathBuf::new();
    time("create", &mut || path = dir.create("a.db", "", &list));
    time("probe", &mut || drop(db::probe(&path)));
    let mut loaded = Vec::new();
    time("load", &mut || loaded = load(&path));
    assert_eq!(loaded.len(), list.len());
    time("sums", &mut || drop(stats::months(&loaded)));
    let conditions = Conditions {
        descript: Some("text".into()),
        ..Default::default()
    };
    time("search", &mut || {
        assert_eq!(search::search(&loaded, &conditions).len(), list.len())
    });
    time("add", &mut || {
        open(&path).add(&lunch(), &go()).unwrap();
    });
    time("rename", &mut || {
        open(&path)
            .rename_type("Food", "Meals", false, &go())
            .unwrap();
    });
    time("preview import", &mut || {
        let preview = open(&path).preview_import(&[], &list, &go()).unwrap();
        assert_eq!(preview, Inserted::default());
    });
    time("import again", &mut || {
        open(&path).import(&[], &list, &go(), |_| {}).unwrap();
    });
    let size: i64 = Connection::open(&path)
        .unwrap()
        .query_row(
            "SELECT COUNT(*) FROM db_transaction WHERE no >= ?",
            params![0],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(size, 500_001);
}
