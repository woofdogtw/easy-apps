//! Questions and their evaluation, see sections 3.2 and 3.3 of `doc/easyvocabook/rust-spec.md`.
//!
//! Which word and which additional item comes next is up to `practice`.

use super::{
    Entry, Language, Outcome, PAIR, Transitivity, Word,
    practice::{self, Random, Reason, Round},
};
use crate::vocab::Date;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// The items that are not forms.
pub const WORD: &str = "word";
pub const MEANING: &str = "meaning";
pub const TYPE: &str = "trans";

/// How many meanings of other words are offered.
const DISTRACTORS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Shows a meaning; the word and one more item are to be written.
    Write,
    /// Shows a word; all its meanings are to be chosen.
    Choose,
    /// Shows a verb; the one with the other transitivity is to be written.
    Pair,
}

impl Kind {
    pub fn of(language: Language) -> &'static [Self] {
        match language {
            Language::Japanese => &[Self::Write, Self::Choose, Self::Pair],
            _ => &[Self::Write, Self::Choose],
        }
    }

    fn fits(self, entry: &Entry) -> bool {
        let opposite = entry.transitivity.and_then(Transitivity::opposite);
        self != Self::Pair || opposite.is_some() && entry.form(PAIR).is_some()
    }
}

/// The kinds of questions that the user wants, in any book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kinds {
    pub write: bool,
    pub choose: bool,
    pub pair: bool,
}

impl Default for Kinds {
    fn default() -> Self {
        Self {
            write: true,
            choose: true,
            pair: true,
        }
    }
}

impl Kinds {
    pub fn has(self, kind: Kind) -> bool {
        match kind {
            Kind::Write => self.write,
            Kind::Choose => self.choose,
            Kind::Pair => self.pair,
        }
    }

    /// The wanted kinds that the language has. All of them if there would be none.
    fn of(self, language: Language) -> Vec<Kind> {
        let all = Kind::of(language);
        let wanted: Vec<_> = all.iter().copied().filter(|k| self.has(*k)).collect();
        if wanted.is_empty() {
            all.to_vec()
        } else {
            wanted
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Task {
    Write {
        meaning: String,
        /// Shown when verbs of another type have the same meaning.
        hint: Option<Transitivity>,
        /// The key of a form, or `TYPE`.
        extra: Option<&'static str>,
    },
    Choose {
        options: Vec<String>,
    },
    Pair,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// The number of the word.
    pub id: i64,
    pub reason: Reason,
    pub task: Task,
}

/// What the user has entered. Only what the question asks for is used.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    pub word: String,
    /// The additional form, or the other verb.
    pub form: String,
    pub transitivity: Option<Transitivity>,
    /// Which options are chosen.
    pub chosen: HashSet<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// Every item of the question.
    pub items: Vec<(&'static str, Outcome)>,
    /// The word whose forms were expected: that of the question, or one with the same meaning that
    /// was written instead.
    pub answer: i64,
    /// The verb that was written, but has another type than wanted.
    pub other: Option<i64>,
    /// More words with the same meaning.
    pub synonyms: Vec<i64>,
}

impl Verdict {
    pub fn is_right(&self) -> bool {
        self.items.iter().all(|(_, o)| *o == Outcome::Right)
    }

    pub fn is_partly_right(&self) -> bool {
        !self.is_right() && self.items.iter().any(|(_, o)| *o == Outcome::Right)
    }

    pub fn has_given_up(&self) -> bool {
        self.items.iter().any(|(_, o)| *o == Outcome::GaveUp)
    }

    /// `None` if it was not asked.
    pub fn outcome(&self, item: &str) -> Option<Outcome> {
        self.items.iter().find(|(i, _)| *i == item).map(|i| i.1)
    }
}

/// Words that can be asked in one of the wanted ways.
pub fn askable(entry: &Entry, language: Language, kinds: Kinds) -> bool {
    kinds.of(language).iter().any(|k| k.fits(entry))
}

/// Selects a word of the scope and what to ask about it. The other words of the book are needed for
/// the hint and the wrong options.
pub fn next<'a>(
    book: &[Word],
    scope: impl IntoIterator<Item = &'a Word>,
    language: Language,
    kinds: Kinds,
    round: &Round,
    today: Date,
    random: Random,
) -> Option<Question> {
    let scope = scope
        .into_iter()
        .filter(|w| askable(&w.entry, language, kinds));
    let scope: Vec<_> = scope.collect();
    let logs: Vec<_> = scope.iter().map(|w| (w.id, &w.log[..])).collect();
    let pick = practice::pick_word(&logs, round, today, random)?;
    let word = scope.into_iter().find(|w| w.id == pick.id)?;
    let mut kinds = kinds.of(language);
    kinds.retain(|k| k.fits(&word.entry));
    let kind = kinds[index(kinds.len(), random)];
    Some(Question {
        id: word.id,
        reason: pick.reason,
        task: ask(book, word, language, kind, random),
    })
}

fn index(len: usize, random: Random) -> usize {
    ((random() * len as f64) as usize).min(len.saturating_sub(1))
}

fn ask(book: &[Word], word: &Word, language: Language, kind: Kind, random: Random) -> Task {
    match kind {
        Kind::Pair => Task::Pair,
        Kind::Choose => Task::Choose {
            options: options(book, &word.entry, random),
        },
        Kind::Write => {
            let meanings = &word.entry.meanings;
            let meaning = meanings.get(index(meanings.len(), random));
            let meaning = meaning.cloned().unwrap_or_default();
            write(book, word, language, meaning, random)
        }
    }
}

fn write(book: &[Word], word: &Word, language: Language, meaning: String, random: Random) -> Task {
    let entry = &word.entry;
    let is_ambiguous = related(book, &meaning)
        .any(|w| w.entry.transitivity.is_some() && w.entry.transitivity != entry.transitivity);
    let hint = entry.transitivity.filter(|_| is_ambiguous);
    let forms = language.forms(&entry.class).iter().copied();
    let mut items: Vec<_> = forms
        .filter(|f| *f == PAIR || entry.form(f).is_some())
        .collect();
    if entry.transitivity.is_some() && hint.is_none() {
        items.push(TYPE);
    }
    Task::Write {
        extra: practice::pick_item(&items, &word.log, random),
        meaning,
        hint,
    }
}

/// The meanings of the word mixed with some of words that have nothing in common with it.
fn options(book: &[Word], entry: &Entry, random: Random) -> Vec<String> {
    let is_unrelated = |other: &&Word| {
        normal(&other.entry.word) != normal(&entry.word)
            && !other
                .entry
                .meanings
                .iter()
                .any(|m| entry.meanings.contains(m))
    };
    let mut seen = HashSet::new();
    let others = book.iter().filter(is_unrelated);
    let others = others.flat_map(|w| &w.entry.meanings);
    let mut others: Vec<_> = others.filter(|m| seen.insert(*m)).collect();
    let mut options = entry.meanings.clone();
    for _ in 0..DISTRACTORS.min(others.len()) {
        options.push(others.swap_remove(index(others.len(), random)).clone());
    }
    for i in (1..options.len()).rev() {
        options.swap(i, index(i + 1, random));
    }
    options
}

fn related<'a>(book: &'a [Word], meaning: &'a str) -> impl Iterator<Item = &'a Word> {
    book.iter()
        .filter(move |w| w.entry.meanings.iter().any(|m| m == meaning))
}

/// Evaluates a reply, or `None` if the user gave up.
pub fn grade(book: &[Word], word: &Word, task: &Task, reply: Option<&Reply>) -> Verdict {
    let empty = Reply::default();
    let input = reply.unwrap_or(&empty);
    let mut verdict = Verdict {
        items: Vec::new(),
        answer: word.id,
        other: None,
        synonyms: Vec::new(),
    };
    let mut note = |item, is_right| {
        let outcome = match (reply, is_right) {
            (None, _) => Outcome::GaveUp,
            (_, true) => Outcome::Right,
            (_, false) => Outcome::Wrong,
        };
        verdict.items.push((item, outcome));
    };
    match task {
        Task::Pair => {
            let pair = word.entry.form(PAIR);
            let is_right = pair.is_some_and(|f| is_it(&input.form, &f.value, &f.reading));
            note(PAIR, is_right);
        }
        Task::Choose { options } => {
            let mut options = options.iter().enumerate();
            let meanings = &word.entry.meanings;
            let fits = |(i, o)| input.chosen.contains(&i) == meanings.contains(o);
            note(MEANING, options.all(fits));
        }
        Task::Write {
            meaning,
            hint,
            extra,
        } => {
            let is_typed = |w: &&Word| is_it(&input.word, &w.entry.word, &w.entry.reading);
            let fits = |w: &&Word| hint.is_none() || w.entry.transitivity == *hint;
            let synonym = || related(book, meaning).filter(fits).find(is_typed);
            let typed = Some(word).filter(is_typed).or_else(synonym);
            let answer = typed.unwrap_or(word);
            note(WORD, typed.is_some());
            if let Some(extra) = *extra {
                // Nobody knows the right answer if a synonym lacks it.
                let is_unknown = answer.id != word.id;
                note(
                    extra,
                    match (extra, answer.entry.form(extra)) {
                        (TYPE, _) => match answer.entry.transitivity {
                            Some(t) => input.transitivity == Some(t),
                            None => is_unknown,
                        },
                        (_, Some(form)) => is_it(&input.form, &form.value, &form.reading),
                        (_, None) => is_unknown || normal(&input.form).is_empty(),
                    },
                );
            }
            if typed.is_none() {
                let other = related(book, meaning).filter(|w| !fits(w)).find(is_typed);
                verdict.other = other.map(|w| w.id);
            }
            verdict.answer = answer.id;
            let synonyms = related(book, meaning).map(|w| w.id);
            verdict.synonyms = synonyms.filter(|id| *id != answer.id).collect();
        }
    }
    verdict
}

/// Both the writing and the reading are right.
fn is_it(input: &str, value: &str, reading: &str) -> bool {
    let input = normal(input);
    !input.is_empty() && (input == normal(value) || input == normal(reading))
}

/// `trim` removes ideographic spaces too.
fn normal(text: &str) -> String {
    text.trim().to_lowercase()
}
