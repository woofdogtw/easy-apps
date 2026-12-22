//! The words: database access, practice, conjugation and CSV. It does not depend on any UI crate.
//!
//! Errors are types only; the UI turns them into texts in the current language.

pub mod conjugate;
pub mod csv;
pub mod date;
pub mod db;
pub mod files;
pub mod grammar;
pub mod list;
pub mod merge;
pub mod practice;
pub mod quiz;
pub mod stats;

use std::{
    borrow::Cow,
    collections::HashSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub use date::{Date, Moment};
pub use db::{Access, Database, Info};
pub use grammar::{Language, PAIR, Transitivity, VerbGroup};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Form {
    /// A key of `Language::forms`, or a name given by the user.
    pub label: String,
    pub value: String,
    pub reading: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sentence {
    pub text: String,
    pub translation: String,
}

/// The content of a word, as entered by the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Entry {
    pub word: String,
    pub reading: String,
    /// A key of `Language::classes`, or empty.
    pub class: String,
    /// The first one is the main meaning.
    pub meanings: Vec<String>,
    pub note: String,
    pub transitivity: Option<Transitivity>,
    pub group: Option<VerbGroup>,
    pub forms: Vec<Form>,
    pub sentences: Vec<Sentence>,
    pub tags: Vec<String>,
}

impl Entry {
    /// Removes spaces around the texts, and what is empty or repeated.
    pub fn tidy(mut self) -> Self {
        let trim = |s: &mut String| *s = s.trim().to_owned();
        for text in [&mut self.word, &mut self.reading, &mut self.note] {
            trim(text);
        }
        self.meanings = distinct(&self.meanings);
        self.tags = distinct(&self.tags);
        for form in &mut self.forms {
            trim(&mut form.label);
            trim(&mut form.value);
            trim(&mut form.reading);
        }
        let has_text = |f: &Form| !f.value.is_empty() || !f.reading.is_empty();
        self.forms.retain(has_text);
        for sentence in &mut self.sentences {
            trim(&mut sentence.text);
            trim(&mut sentence.translation);
        }
        self.sentences.retain(|s| !s.text.is_empty());
        self
    }

    /// `None` if it is empty too.
    pub fn form(&self, label: &str) -> Option<&Form> {
        let is_it = |f: &&Form| f.label == label && !(f.value.is_empty() && f.reading.is_empty());
        self.forms.iter().find(is_it)
    }

    /// Whether both are the same word. The same spelling as another part of speech is not.
    pub fn is_same(&self, other: &Self) -> bool {
        self.key() == other.key()
    }

    fn key(&self) -> (String, &str, &str) {
        let word = self.word.trim().to_lowercase();
        (word, self.reading.trim(), &self.class)
    }

    /// Adds what is new in another entry of the same word: tags, meanings and sentences.
    pub fn absorb(&mut self, other: &Self) {
        self.meanings = distinct(self.meanings.iter().chain(&other.meanings));
        self.tags = distinct(self.tags.iter().chain(&other.tags));
        for sentence in &other.sentences {
            if !self.sentences.iter().any(|s| s.text == sentence.text) {
                self.sentences.push(sentence.clone());
            }
        }
    }
}

/// The texts without spaces around them, each one once and in the same order.
fn distinct<'a>(texts: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let texts = texts.into_iter().map(|t| t.trim());
    let texts = texts.filter(|t| !t.is_empty() && seen.insert(*t));
    texts.map(str::to_owned).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Wrong = 0,
    Right = 1,
    /// The user has looked at the answer.
    GaveUp = 2,
}

/// One item of an answered question. The items of one question have the same time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub time: Moment,
    /// `quiz::WORD`, `quiz::MEANING`, `quiz::TYPE` or the key of a form.
    pub item: Cow<'static, str>,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    /// Unix time of creation, and the only key.
    pub id: i64,
    pub entry: Entry,
    pub created: Moment,
    /// Unix time of the last change.
    pub modified: i64,
    /// All answers, sorted by time.
    pub log: Vec<Answer>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sqlite(rusqlite::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("not an Easy Vocabulary Book database")]
    NotOurs,
    #[error("database version {0} is newer than this program")]
    TooNew(i64),
    #[error("the books have different languages")]
    OtherLanguage,
    #[error("cancelled")]
    Cancelled,
    #[error("not found")]
    NotFound,
    #[error("word {0} has invalid data")]
    BadWord(i64),
    #[error("the file already exists")]
    FileExists,
    #[error("the path is not valid Unicode")]
    BadPath,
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
