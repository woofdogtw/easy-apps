//! Databases to try things with. Not every test uses all of it.

#![allow(dead_code)]

pub mod cloud;

use easyhealthrecord::{
    health::{Cancel, Date, Entry, Kind, Meal, Moment, Number, Record, Records, db},
    settings::Paths,
};
use std::path::PathBuf;

pub struct Fixture {
    folder: tempfile::TempDir,
    pub paths: Paths,
}

const COMMENTS: [&str; 5] = [
    "After breakfast",
    "",
    "Measured at the clinic with another device, after a long walk and half an hour of rest there",
    "",
    "Second\nline",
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

    pub fn create(&self, name: &str, descript: &str, records: &Records) {
        db::create(
            &self.path(name),
            descript,
            records,
            &Cancel::default(),
            |_| {},
        )
        .unwrap();
    }

    /// A folder with one file of each kind.
    pub fn sample() -> Self {
        let fixture = Self::new();
        fixture.create("home.db", "My health", &records(120));
        fixture.create("empty.db", "", &Records::default());
        fixture.create("dad.db", "Dad", &records(5));
        fixture.create("old.db", "Before 2015", &records(5));
        fixture.create("future.db", "From the future", &Records::default());
        // Version 1 has no waistline.
        fixture.sql(
            "old.db",
            "UPDATE db_info SET version = 1; ALTER TABLE db_body_weight DROP COLUMN wc;",
        );
        fixture.sql("future.db", "UPDATE db_info SET version = 3;");
        fixture
    }

    fn sql(&self, name: &str, sql: &str) {
        let database = rusqlite::Connection::open(self.path(name)).unwrap();
        database.execute_batch(sql).unwrap();
    }
}

/// Records of every kind from January 2026 on, three days apart. Those of different kinds have the
/// same numbers.
pub fn records(count: usize) -> Records {
    let mut records = Records::default();
    for kind in Kind::ALL {
        records[kind] = (0..count).map(|i| record(kind, i)).collect();
    }
    records
}

pub fn record(kind: Kind, i: usize) -> Record {
    let (month, day) = (i as i32 / 9, i as i32 % 9 * 3 + 1);
    let date = Date::new(2026 + month / 12, month % 12 + 1, day).unwrap();
    let wave = (i * 7 % 11) as i64;
    let one = |n: i64| Number::new(n, 1);
    let values = match kind {
        // Only every third time with everything.
        Kind::Weight if i.is_multiple_of(3) => vec![
            one(684 + wave),
            one(221 + wave),
            one(80 + wave),
            one(234),
            one(845 - wave),
            one(29),
            one(512),
            one(553),
            (1580 + wave).into(),
            38.into(),
        ],
        Kind::Weight => {
            let mut values = vec![Number::ZERO; 10];
            values[0] = one(684 + wave);
            values
        }
        Kind::Pressure => vec![
            (112 + wave * 2).into(),
            (72 + wave).into(),
            if i % 4 == 1 { 0 } else { 60 + wave }.into(),
        ],
        Kind::Glucose => vec![(88 + wave * 4).into()],
    };
    Record {
        id: 1_767_225_600 + i as i64,
        entry: Entry {
            time: Moment::new(date, 7 + (i % 3 * 6) as i8, 30),
            values,
            meal: match kind {
                Kind::Glucose => Meal::ALL[i % 3],
                _ => Meal::Normal,
            },
            comment: COMMENTS[i % 5].into(),
        },
    }
}
