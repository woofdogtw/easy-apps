//! Suggests the forms of Japanese words, see section 7.5 of `doc/easyvocabook/rust-spec.md`.
//!
//! The rules are in `data/ja-conjugation.txt`. What is not certain is left out.

use super::{Entry, VerbGroup};

const RULES: &str = include_str!("../../data/ja-conjugation.txt");
const VERB: [&str; 3] = ["masu_form", "te_form", "nai_form"];
const ADJECTIVE: [&str; 3] = ["te_form", "negative", "past"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub label: &'static str,
    pub value: String,
    /// Empty if the word has no reading.
    pub reading: String,
}

/// Empty when the word does not fit its class and group, or when there are no rules for it.
pub fn suggest(entry: &Entry) -> Vec<Suggestion> {
    let (word, reading) = (entry.word.trim(), entry.reading.trim());
    let forms = |text| conjugate(text, word, &entry.class, entry.group);
    let mut readings = forms(reading);
    if !reading.is_empty() && readings.is_empty() {
        // The reading shows what kanji hide, so the group must be wrong.
        return Vec::new();
    }
    let suggestion = |(label, value)| {
        let reading = readings.iter_mut().find(|(l, _)| *l == label);
        Suggestion {
            label,
            value,
            reading: reading.map(|(_, r)| std::mem::take(r)).unwrap_or_default(),
        }
    };
    forms(word).into_iter().map(suggestion).collect()
}

/// The lines of one kind, as fields.
fn rules(kind: &str) -> impl Iterator<Item = Vec<&'static str>> {
    let fields = |line: &'static str| line.split_whitespace().collect::<Vec<_>>();
    let lines = RULES.lines().map(fields);
    lines
        .filter(move |f| f.first() == Some(&kind))
        .map(|f| f[1..].to_vec())
}

fn matches(word: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| match p.split_once(':') {
        Some(("is", text)) => word == text,
        Some(("end", text)) => word.ends_with(text),
        _ => false,
    })
}

/// `text` is the word or its reading. Only the word tells whether it is an exception.
fn conjugate(
    text: &str,
    word: &str,
    class: &str,
    group: Option<VerbGroup>,
) -> Vec<(&'static str, String)> {
    match (class, group) {
        _ if text.is_empty() => Vec::new(),
        ("verb", Some(VerbGroup::Godan)) => godan(text, word),
        ("verb", Some(VerbGroup::Ichidan)) => ichidan(text),
        ("verb", Some(VerbGroup::Irregular)) => irregular(text, word),
        ("i-adj", _) => i_adjective(text, word),
        ("na-adj", _) => rules("na-adj")
            .flat_map(|r| join(ADJECTIVE, text, &r))
            .collect(),
        _ => Vec::new(),
    }
}

fn join(labels: [&'static str; 3], stem: &str, endings: &[&str]) -> Vec<(&'static str, String)> {
    let forms = labels.into_iter().zip(endings);
    forms.map(|(l, e)| (l, format!("{stem}{e}"))).collect()
}

fn godan(text: &str, word: &str) -> Vec<(&'static str, String)> {
    let rule = |r: Vec<&'static str>| Some((text.strip_suffix(r[0])?, r[1..].to_vec()));
    let Some((stem, endings)) = rules("godan").find_map(rule) else {
        return Vec::new();
    };
    let mut forms = join(VERB, stem, &endings);
    for (kind, stem) in [("except", stem), ("whole", "")] {
        for rule in rules(kind).filter(|r| matches(word, &r[2..])) {
            for (label, value) in &mut forms {
                if *label == rule[0] {
                    *value = format!("{stem}{}", rule[1]);
                }
            }
        }
    }
    forms
}

fn ichidan(text: &str) -> Vec<(&'static str, String)> {
    let allowed: String = rules("ichidan-before").flatten().collect();
    let is_hiragana = |c: char| ('\u{3041}'..='\u{3096}').contains(&c);
    let fits = |stem: &&str| {
        let last = stem.chars().last();
        last.is_some_and(|c| !is_hiragana(c) || allowed.contains(c))
    };
    let rule = |r: Vec<&str>| {
        let stem = text.strip_suffix(r[0]).filter(fits)?;
        Some(join(VERB, stem, &r[1..]))
    };
    rules("ichidan").find_map(rule).unwrap_or_default()
}

fn irregular(text: &str, word: &str) -> Vec<(&'static str, String)> {
    let is_kanji = |s: &str| {
        let mut chars = s.chars();
        let first = chars.next();
        first.is_some_and(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)) && chars.next().is_none()
    };
    let is_unsure = rules("unsure").any(|r| word.strip_suffix(r[0]).is_some_and(is_kanji));
    let rule = |r: Vec<&str>| Some(join(VERB, text.strip_suffix(r[0])?, &r[1..]));
    let mut forms = rules("irregular").find_map(rule).unwrap_or_default();
    forms.retain(|(label, _)| !(is_unsure && *label == "nai_form"));
    forms
}

fn i_adjective(text: &str, word: &str) -> Vec<(&'static str, String)> {
    let good = |r: Vec<&str>| {
        let stem = text.strip_suffix(r[0]).filter(|_| matches(word, &r[2..]))?;
        Some(format!("{stem}{}", r[1]))
    };
    let text = rules("good").find_map(good).unwrap_or(text.to_owned());
    let rule = |r: Vec<&str>| Some(join(ADJECTIVE, text.strip_suffix(r[0])?, &r[1..]));
    rules("i-adj").find_map(rule).unwrap_or_default()
}
