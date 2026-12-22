//! Books to try things with. Not every test uses all of it.

#![allow(dead_code)]

pub mod cloud;

use easyvocabook::{
    settings::Paths,
    vocab::{
        Answer, Cancel, Date, Entry, Form, Info, Language, Moment, Outcome, Sentence, Transitivity,
        VerbGroup, Word, db, quiz::WORD,
    },
};
use serde::Deserialize;
use std::path::PathBuf;

pub struct Fixture {
    folder: tempfile::TempDir,
    pub paths: Paths,
}

impl Fixture {
    pub fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let paths = Paths::new(folder.path(), folder.path());
        std::fs::create_dir_all(&paths.databases).unwrap();
        Self { folder, paths }
    }

    /// The books of the prototype, one without words, and one of a later version.
    pub fn sample() -> Self {
        let fixture = Self::new();
        for book in samples() {
            let language = Language::from_key(&book.language).unwrap();
            let words = book.words.iter().enumerate();
            let words: Vec<_> = words.map(|(i, w)| w.word(i)).collect();
            fixture.create(&book.file, &book.descript, language, &words);
        }
        fixture.create("empty.db", "", Language::English, &[]);
        fixture.create("future.db", "Later", Language::English, &words(1));
        fixture.sql("future.db", "UPDATE db_info SET version = 99");
        fixture
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join("databases").join(name)
    }

    pub fn create(&self, name: &str, descript: &str, language: Language, words: &[Word]) {
        create(&self.path(name), descript, language, words);
    }

    pub fn sql(&self, name: &str, sql: &str) {
        run_sql(&self.path(name), sql);
    }
}

pub fn create(path: &std::path::Path, descript: &str, language: Language, words: &[Word]) {
    let info = Info::new(language, descript);
    db::create(path, &info, words, &Cancel::default(), |_| {}).unwrap();
}

pub fn run_sql(path: &std::path::Path, sql: &str) {
    let database = rusqlite::Connection::open(path).unwrap();
    database.execute_batch(sql).unwrap();
}

#[derive(Deserialize)]
struct SampleBook {
    file: String,
    descript: String,
    language: String,
    words: Vec<SampleWord>,
}

#[derive(Deserialize)]
struct SampleWord {
    word: String,
    reading: String,
    class: String,
    meanings: Vec<String>,
    note: String,
    transitivity: String,
    group: String,
    /// Label, value and reading.
    forms: Vec<[String; 3]>,
    sentences: Vec<[String; 2]>,
    tags: Vec<String>,
    /// How many days ago it was added.
    days: i64,
    /// Days ago, the second, what was asked, and whether the answer was right.
    log: Vec<(i64, i64, String, bool)>,
}

fn samples() -> Vec<SampleBook> {
    serde_json::from_str(include_str!("../data/samples.json")).unwrap()
}

fn days_ago(days: i64) -> Date {
    let today = Date::today().civil().unwrap();
    today
        .checked_sub(jiff::Span::new().days(days))
        .unwrap()
        .into()
}

/// The number of a word in the books.
pub fn id(place: usize) -> i64 {
    1_767_225_600 + place as i64
}

impl SampleWord {
    fn word(&self, place: usize) -> Word {
        let form = |[label, value, reading]: &[String; 3]| Form {
            label: label.clone(),
            value: value.clone(),
            reading: reading.clone(),
        };
        let sentence = |[text, translation]: &[String; 2]| Sentence {
            text: text.clone(),
            translation: translation.clone(),
        };
        let answer = |(days, second, item, is_right): &(i64, i64, String, bool)| Answer {
            time: Moment::new(days_ago(*days), 9, 0, *second),
            item: item.clone().into(),
            outcome: match is_right {
                true => Outcome::Right,
                false => Outcome::Wrong,
            },
        };
        Word {
            id: id(place),
            entry: Entry {
                word: self.word.clone(),
                reading: self.reading.clone(),
                class: self.class.clone(),
                meanings: self.meanings.clone(),
                note: self.note.clone(),
                transitivity: Transitivity::from_key(&self.transitivity),
                group: VerbGroup::from_key(&self.group),
                forms: self.forms.iter().map(form).collect(),
                sentences: self.sentences.iter().map(sentence).collect(),
                tags: self.tags.clone(),
            },
            created: Moment::new(days_ago(self.days), 8, 0, 0),
            modified: id(place),
            log: self.log.iter().map(answer).collect(),
        }
    }
}

/// Simple words, every second one of them practiced once.
pub fn words(count: usize) -> Vec<Word> {
    let word = |i: usize| Word {
        id: id(i),
        entry: Entry {
            word: format!("word {i}"),
            class: "noun".into(),
            meanings: vec![format!("meaning {i}")],
            ..Entry::default()
        },
        created: Moment::new(Date(20_260_101), 8, 0, 0),
        modified: 1_767_225_600,
        log: match i % 2 {
            0 => vec![Answer {
                time: Moment::new(Date(20_260_102), 8, 0, i as i64 % 60),
                item: WORD.into(),
                outcome: Outcome::Right,
            }],
            _ => Vec::new(),
        },
    };
    (0..count).map(word).collect()
}
