//! Databases to try things with. Not every test uses all of it.

#![allow(dead_code)]

pub mod cloud;

use easycashaccount::{
    ledger::{Cancel, Date, Entry, Kind, Money, Transaction, db},
    settings::Paths,
};
use std::path::PathBuf;

pub struct Fixture {
    folder: tempfile::TempDir,
    pub paths: Paths,
}

const TYPES: [&str; 6] = ["Food", "Transport", "Salary", "House", "Books", "Trips"];
const NOTES: [&str; 5] = [
    "Lunch",
    "",
    "Weekly shopping at the market with fruit, vegetables, bread and a few things for the kitchen",
    "Ticket",
    "Second\nline",
];
const PLACES: [&str; 4] = [
    "Taipei",
    "",
    "Main station, west exit, second floor",
    "Market",
];

impl Fixture {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let paths = Paths::new(folder.path(), folder.path());
        std::fs::create_dir_all(&paths.databases).unwrap();
        Self { folder, paths }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join("databases").join(name)
    }

    pub fn create(&self, name: &str, descript: &str, types: &[&str], items: &[Transaction]) {
        let types: Vec<_> = types.iter().map(|t| t.to_string()).collect();
        let cancel = Cancel::default();
        db::create(&self.path(name), descript, &types, items, &cancel, |_| {}).unwrap();
    }

    /// A folder with one file of each kind.
    pub fn sample() -> Self {
        let fixture = Self::new();
        fixture.create("home.db", "Household", &TYPES, &transactions(120));
        fixture.create("empty.db", "", &[], &[]);
        fixture.create("trip.db", "Trip to Tainan", &TYPES, &transactions(5));
        fixture.create("old.db", "Before 2013", &TYPES, &transactions(5));
        fixture.create("future.db", "From the future", &TYPES, &[]);
        // Version 1 stores the Unix time of local midnight.
        fixture.sql(
            "old.db",
            "UPDATE db_info SET version = 1;
             UPDATE db_transaction SET date = CAST(strftime('%s', printf('%04d-%02d-%02d',
                 date / 10000, date / 100 % 100, date % 100), 'utc') AS INTEGER);",
        );
        fixture.sql("future.db", "UPDATE db_info SET version = 3;");
        fixture
    }

    fn sql(&self, name: &str, sql: &str) {
        let database = rusqlite::Connection::open(self.path(name)).unwrap();
        database.execute_batch(sql).unwrap();
    }
}

/// Transactions from January 2026 on, three days apart.
pub fn transactions(count: usize) -> Vec<Transaction> {
    (0..count)
        .map(|i| {
            let (month, day) = (i / 9, i % 9 * 3 + 1);
            let salary = i % 9 == 4;
            Transaction {
                no: 1_767_225_600 + i as i64,
                entry: Entry {
                    date: Date::new(2026 + month as i32 / 12, month as i32 % 12 + 1, day as i32)
                        .unwrap(),
                    type_name: if salary { "Salary" } else { TYPES[i % 6] }.into(),
                    kind: match i % 9 {
                        4 => Kind::Income,
                        7 => Kind::Budget,
                        _ => Kind::Expense,
                    },
                    money: if salary {
                        Money::from(52_000)
                    } else {
                        Money::new(i as i64 * 1_375 + 450, 1)
                    },
                    descript: NOTES[i % 5].into(),
                    location: PLACES[i % 4].into(),
                },
            }
        })
        .collect()
}
