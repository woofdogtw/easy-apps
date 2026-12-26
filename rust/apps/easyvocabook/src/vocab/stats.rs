//! The statistics of a list of words, see chapter 9 of `doc/easyvocabook/rust-spec.md`.

use super::{Date, Language, Word, list::Class, practice};

/// How many of the weakest words are listed.
const WEAKEST: usize = 10;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Summary {
    pub words: usize,
    pub practiced: usize,
    pub due: usize,
    total: f64,
}

impl Summary {
    fn add(&mut self, word: &Word, today: Date) {
        self.words += 1;
        if let Some(skill) = practice::skill(&word.log) {
            self.practiced += 1;
            self.total += skill;
            let days = practice::next_in(&word.log, today);
            self.due += usize::from(days.is_some_and(|d| d <= 0));
        }
    }

    /// The mean of the words that have been practiced.
    pub fn skill(&self) -> Option<f64> {
        (self.practiced > 0).then_some(self.total / self.practiced as f64)
    }
}

/// All words together, and each class.
pub fn summarize<'a>(
    words: impl IntoIterator<Item = &'a Word>,
    language: Language,
    today: Date,
) -> (Summary, Vec<(Class, Summary)>) {
    let mut all = Summary::default();
    let mut classes: Vec<(Class, Summary)> = Vec::new();
    for word in words {
        all.add(word, today);
        let class = Class::of(word, language);
        match classes.iter_mut().find(|(c, _)| *c == class) {
            Some((_, summary)) => summary.add(word, today),
            None => {
                let mut summary = Summary::default();
                summary.add(word, today);
                classes.push((class, summary));
            }
        }
    }
    classes.sort_by_key(|(c, _)| c.order(language));
    (all, classes)
}

/// Those that are not known yet, the weakest first.
pub fn weakest<'a>(words: impl IntoIterator<Item = &'a Word>) -> Vec<(&'a Word, f64)> {
    let skill = |w: &'a Word| Some((w, practice::skill(&w.log)?));
    let mut words: Vec<_> = words.into_iter().filter_map(skill).collect();
    words.retain(|(_, skill)| skill + 1e-9 < practice::KNOWN);
    words.sort_by(|(a, x), (b, y)| {
        let more = questions(b).cmp(&questions(a));
        x.total_cmp(y).then(more).then(a.id.cmp(&b.id))
    });
    words.truncate(WEAKEST);
    words
}

/// How often the word has been asked.
pub fn questions(word: &Word) -> usize {
    word.log.chunk_by(|a, b| a.time == b.time).count()
}
