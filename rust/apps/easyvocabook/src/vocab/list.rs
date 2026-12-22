//! Sorting, grouping, filtering and searching, see section 7 of `doc/easyvocabook/rust-spec.md`.

use super::{Date, Language, Transitivity, Word, practice};
use std::{cmp::Ordering, collections::HashMap, iter::Peekable, str::Chars};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// From this skill on, a word counts as known very well.
const FIRM: f64 = 0.85;
/// How many tags are suggested.
const SUGGESTIONS: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortBy {
    Word,
    Class,
    Skill,
    Created,
}

/// Verbs with a type are separate classes. They come first.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Class {
    Verb(Transitivity),
    /// A key of `Language::classes`, or empty.
    Other(String),
}

impl Class {
    pub fn of(word: &Word, language: Language) -> Self {
        let class = &word.entry.class;
        let kind = word
            .entry
            .transitivity
            .filter(|_| language.has_verb_types(class));
        kind.map_or_else(|| Self::Other(class.clone()), Self::Verb)
    }

    pub(super) fn order(&self, language: Language) -> usize {
        match self {
            Self::Verb(kind) => *kind as usize,
            Self::Other(class) => {
                let classes = language.classes();
                let position = classes.iter().position(|c| c == class);
                Transitivity::ALL.len() + position.unwrap_or(classes.len())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Band {
    New,
    Weak,
    Known,
    Firm,
}

impl Band {
    fn of(skill: Option<f64>) -> Self {
        match skill {
            None => Self::New,
            Some(s) if s + 1e-9 < practice::KNOWN => Self::Weak,
            Some(s) if s + 1e-9 < FIRM => Self::Known,
            Some(_) => Self::Firm,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Group {
    /// `None` for what is not a letter.
    Initial(Option<char>),
    Class(Class),
    Band(Band),
    /// `YYYYMM`
    Month(i32),
}

struct Key<'a> {
    word: &'a Word,
    group: Group,
    order: (usize, i64, f64),
    sound: (String, String),
}

/// Sorts the words, and puts them into groups that are never empty.
pub fn arrange<'a>(
    words: impl IntoIterator<Item = &'a Word>,
    language: Language,
    by: SortBy,
    descending: bool,
) -> Vec<(Group, Vec<&'a Word>)> {
    let key = |word: &'a Word| {
        let sound = sound(word, language);
        let (group, order) = match by {
            SortBy::Word => {
                let initial = initial(&sound.0, language);
                let order = initial.map_or(usize::MAX, |c| c as usize);
                (Group::Initial(initial), (order, 0, 0.0))
            }
            SortBy::Class => {
                let class = Class::of(word, language);
                let order = class.order(language);
                (Group::Class(class), (order, 0, 0.0))
            }
            SortBy::Skill => {
                let skill = practice::skill(&word.log);
                let band = Band::of(skill);
                (Group::Band(band), (band as usize, 0, skill.unwrap_or(0.0)))
            }
            SortBy::Created => {
                let month = word.created.date().year_month();
                (Group::Month(month), (0, word.created.0, 0.0))
            }
        };
        Key {
            word,
            group,
            order,
            sound,
        }
    };
    let mut keys: Vec<_> = words.into_iter().map(key).collect();
    let turn = |o: Ordering, turned: bool| if turned { o.reverse() } else { o };
    keys.sort_by(|a, b| {
        let order = a.order.partial_cmp(&b.order).unwrap_or(Ordering::Equal);
        let sound = a.sound.cmp(&b.sound);
        // Within the same group, words stay in alphabetic order.
        turn(order, descending)
            .then(turn(sound, descending && by == SortBy::Word))
            .then(a.word.id.cmp(&b.word.id))
    });
    let mut groups: Vec<(Group, Vec<_>)> = Vec::new();
    for key in keys {
        match groups.last_mut() {
            Some((group, words)) if *group == key.group => words.push(key.word),
            _ => groups.push((key.group, vec![key.word])),
        }
    }
    groups
}

/// What decides the order: first without marks, and then with them.
fn sound(word: &Word, language: Language) -> (String, String) {
    let entry = &word.entry;
    if language != Language::Japanese {
        return (plain(&entry.word), entry.word.to_lowercase());
    }
    let text = if entry.reading.is_empty() {
        &entry.word
    } else {
        &entry.reading
    };
    let text = hiragana(&text.to_lowercase());
    // Marks turn "ka" into "ga", and small letters are right before the normal ones.
    let normal = |c| match c {
        '\u{3041}' | '\u{3043}' | '\u{3045}' | '\u{3047}' | '\u{3049}' | '\u{3063}'
        | '\u{3083}' | '\u{3085}' | '\u{3087}' | '\u{308e}' => {
            char::from_u32(c as u32 + 1).unwrap_or(c)
        }
        _ => c,
    };
    let is_mark = |c: &char| matches!(c, '\u{3099}' | '\u{309a}');
    (
        text.nfd().filter(|c| !is_mark(c)).map(normal).collect(),
        text,
    )
}

/// Without accents. Hangul is split into letters, which keeps the order.
fn plain(text: &str) -> String {
    let text = text.nfd().filter(|c| !is_combining_mark(*c));
    text.collect::<String>().to_lowercase()
}

/// The first kana of each row of the table.
const ROWS: [char; 10] = [
    '\u{3042}', '\u{304b}', '\u{3055}', '\u{305f}', '\u{306a}', '\u{306f}', '\u{307e}', '\u{3084}',
    '\u{3089}', '\u{308f}',
];
/// The letters for the first consonants of Hangul syllables, from U+1100 on.
const CONSONANTS: [u8; 19] = [
    0x31, 0x32, 0x34, 0x37, 0x38, 0x39, 0x41, 0x42, 0x43, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x4b,
    0x4c, 0x4d, 0x4e,
];

fn initial(sound: &str, language: Language) -> Option<char> {
    let first = sound.chars().next()?;
    match language {
        Language::Japanese => {
            let is_kana = ('\u{3041}'..='\u{3093}').contains(&first);
            ROWS.into_iter().rfind(|r| is_kana && *r <= first)
        }
        Language::English => Some(first.to_ascii_uppercase()).filter(char::is_ascii_uppercase),
        Language::Other => {
            let consonant = (first as usize).checked_sub(0x1100);
            match consonant.and_then(|i| CONSONANTS.get(i)) {
                Some(low) => char::from_u32(0x3100 + u32::from(*low)),
                None if first.is_alphabetic() => first.to_uppercase().next(),
                None => None,
            }
        }
    }
}

/// Katakana as hiragana.
fn hiragana(text: &str) -> String {
    let convert = |c| match c {
        '\u{30a1}'..='\u{30f6}' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
        _ => c,
    };
    text.chars().map(convert).collect()
}

/// For finding text: neither case nor the kind of kana matters.
fn fold(text: &str) -> String {
    hiragana(&text.trim().to_lowercase())
}

/// A text to look for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Needle(String);

impl Needle {
    pub fn new(text: &str) -> Self {
        Self(fold(text))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn is_in<'a>(&self, texts: impl IntoIterator<Item = &'a String>) -> bool {
        texts.into_iter().any(|t| fold(t).contains(&self.0))
    }

    /// Compares it with the word, its reading and its forms.
    fn is_in_word(&self, word: &Word) -> bool {
        let e = &word.entry;
        self.is_in([&e.word, &e.reading]) || self.is_in(e.forms.iter().map(|f| &f.value)) || {
            self.is_in(e.forms.iter().map(|f| &f.reading))
        }
    }

    fn is_in_content(&self, word: &Word) -> bool {
        let e = &word.entry;
        let sentences = || e.sentences.iter().flat_map(|s| [&s.text, &s.translation]);
        self.is_in(&e.meanings) || self.is_in([&e.note]) || self.is_in(sentences())
    }

    /// The quick filter above the list.
    pub fn matches(&self, word: &Word) -> bool {
        let e = &word.entry;
        self.is_empty() || self.is_in_word(word) || self.is_in(e.meanings.iter().chain(&e.tags))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    New,
    Weak,
    Due,
}

/// Conditions that are `None` are not checked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    /// One condition is enough.
    pub any: bool,
    /// In the word, its reading or its forms.
    pub word: Option<Needle>,
    /// In the meanings, the sentences or the note.
    pub content: Option<Needle>,
    /// One of these.
    pub classes: Option<Vec<String>>,
    /// One of these.
    pub tags: Option<Vec<String>>,
    pub condition: Option<Condition>,
    /// Both days are included.
    pub created: Option<(Date, Date)>,
}

impl Search {
    pub fn matches(&self, word: &Word, today: Date) -> bool {
        let entry = &word.entry;
        let created = word.created.date();
        let condition = |c| match c {
            Condition::New => word.log.is_empty(),
            Condition::Weak => Band::of(practice::skill(&word.log)) == Band::Weak,
            Condition::Due => practice::next_in(&word.log, today).is_some_and(|days| days <= 0),
        };
        let mut results = [
            self.word.as_ref().map(|n| n.is_in_word(word)),
            self.content.as_ref().map(|n| n.is_in_content(word)),
            self.classes.as_ref().map(|c| c.contains(&entry.class)),
            self.tags
                .as_ref()
                .map(|t| entry.tags.iter().any(|tag| t.contains(tag))),
            self.condition.map(condition),
            self.created
                .map(|(from, to)| (from..=to).contains(&created)),
        ]
        .into_iter()
        .flatten();
        if self.any {
            results.any(|r| r)
        } else {
            results.all(|r| r)
        }
    }
}

/// All tags, with 2 before 10.
pub fn tags<'a>(words: impl IntoIterator<Item = &'a Word>) -> Vec<&'a str> {
    let mut tags: Vec<_> = words.into_iter().flat_map(|w| &w.entry.tags).collect();
    tags.sort_by(|a, b| natural(a, b));
    tags.dedup();
    tags.into_iter().map(String::as_str).collect()
}

/// Tags that the user probably wants to add, with the last used ones first.
pub fn suggest_tags<'a>(words: &'a [Word], given: &[String], typed: &str) -> Vec<&'a str> {
    let typed = Needle::new(typed);
    let mut used = HashMap::<&String, _>::new();
    for word in words {
        for tag in &word.entry.tags {
            let last = used.entry(tag).or_insert((word.created, word.id));
            *last = (word.created, word.id).max(*last);
        }
    }
    let mut tags: Vec<_> = used.into_iter().collect();
    tags.retain(|(t, _)| !given.contains(t) && typed.is_in([*t]));
    tags.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| natural(a.0, b.0)));
    tags.into_iter()
        .map(|(t, _)| t.as_str())
        .take(SUGGESTIONS)
        .collect()
}

/// Several tags may be entered at once.
pub fn split_tags(text: &str) -> Vec<String> {
    let parts = text.split([',', '\u{ff0c}', '\u{3001}']).map(str::to_owned);
    super::distinct(&parts.collect::<Vec<_>>())
}

/// Compares numbers by their value.
fn natural(a: &str, b: &str) -> Ordering {
    let number = |chars: &mut Peekable<Chars>| {
        let mut digits = String::new();
        while let Some(c) = chars.next_if(char::is_ascii_digit) {
            digits.push(c);
        }
        digits.trim_start_matches('0').to_owned()
    };
    let (lower_a, lower_b) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (lower_a.chars().peekable(), lower_b.chars().peekable());
    loop {
        let order = match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let (c, d) = (number(&mut x), number(&mut y));
                c.len().cmp(&d.len()).then(c.cmp(&d))
            }
            _ => x.next().cmp(&y.next()),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
}
