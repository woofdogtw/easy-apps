//! The rules of the practice, see chapter 3 of `doc/easyvocabook/rust-spec.md`.
//!
//! This module can be replaced without changing anything else. It only gets the answers of the
//! past, the words asked in this round and the current day, so every device gets the same result.
//! Nothing of what it computes is stored.

use super::{Answer, Date, Outcome};
use std::collections::HashSet;

/// Each day counts this much of the following one.
const FADE: f64 = 0.85;
/// Lowers the skill as long as there are only a few answers.
const DOUBT: f64 = 0.5;
/// From this skill on, a word counts as known.
pub const KNOWN: f64 = 0.65;
/// With this many weak words, new ones have to wait until everything due has been asked.
const LEARNING: usize = 20;
/// Of weak, known and new words.
const SHARES: [f64; 3] = [5.0, 3.0, 2.0];
/// The days until the next review, by skill.
const GAPS: [(f64, i64); 5] = [(0.90, 45), (0.85, 21), (0.75, 7), (KNOWN, 3), (0.0, 1)];

/// Random numbers from 0 up to, but not including, 1.
pub type Random<'a> = &'a mut dyn FnMut() -> f64;

/// From 0 to 1. `None` without any answer. The answers must be sorted by time.
pub fn skill(log: &[Answer]) -> Option<f64> {
    skill_of(log.iter())
}

fn skill_of<'a>(log: impl DoubleEndedIterator<Item = &'a Answer>) -> Option<f64> {
    let (mut sum, mut weights, mut weight) = (0.0, 0.0, 1.0);
    let mut log = log.rev().peekable();
    log.peek()?;
    // The newest day first: the mean of its questions, each of which is the mean of its items.
    while let Some(day) = log.peek().map(|a| a.time.date()) {
        let (mut score, mut questions) = (0.0, 0.0);
        while let Some(time) = log.peek().map(|a| a.time).filter(|t| t.date() == day) {
            let (mut right, mut items) = (0.0, 0.0);
            while let Some(answer) = log.next_if(|a| a.time == time) {
                right += f64::from(answer.outcome == Outcome::Right);
                items += 1.0;
            }
            score += right / items;
            questions += 1.0;
        }
        sum += weight * score / questions;
        weights += weight;
        weight *= FADE;
    }
    Some(sum / (weights + DOUBT))
}

fn gap(skill: f64) -> i64 {
    // The skill may be a tiny bit too small because of rounding.
    let gap = GAPS.iter().find(|(from, _)| skill + 1e-9 >= *from);
    gap.map_or(1, |(_, days)| *days)
}

/// How many days are left until the next review; 0 or less means today. `None` without any answer.
pub fn next_in(log: &[Answer], today: Date) -> Option<i64> {
    let last = log.last()?.time.date().number();
    Some(last + gap(skill(log)?) - today.number())
}

/// The words asked since the practice was opened, answered or not.
#[derive(Debug, Clone, Default)]
pub struct Round {
    asked: Vec<i64>,
}

impl Round {
    pub fn note(&mut self, id: i64) {
        self.asked.push(id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reason {
    /// Due, but not known well.
    Weak,
    /// Due and known.
    Review,
    New,
    /// Nothing is due, and there are no new words.
    Ahead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pick {
    pub id: i64,
    pub reason: Reason,
}

struct Candidate {
    id: i64,
    /// `None` if it is new.
    skill: Option<f64>,
    /// The part of the gap that has passed. It is due from 1 on.
    due: f64,
}

/// Selects the next word out of the numbers and answers of the words in question.
pub fn pick_word(
    scope: &[(i64, &[Answer])],
    round: &Round,
    today: Date,
    random: Random,
) -> Option<Pick> {
    let asked: HashSet<_> = round.asked.iter().copied().collect();
    let mut skip = asked;
    if scope.iter().all(|(id, _)| skip.contains(id)) {
        // Start again, but not with those that have just been asked.
        let recent = round.asked.iter().rev().take(scope.len() / 2);
        skip = recent.copied().collect();
    }
    let mut weak = 0;
    let mut groups: [Vec<Candidate>; 3] = Default::default();
    let mut ahead = Vec::new();
    for &(id, log) in scope {
        let skill = skill(log);
        let is_known = skill.is_some_and(|s| s + 1e-9 >= KNOWN);
        weak += usize::from(skill.is_some() && !is_known);
        if skip.contains(&id) {
            continue;
        }
        let due = match (skill, log.last()) {
            (Some(skill), Some(last)) => {
                let days = today.number() - last.time.date().number();
                days as f64 / gap(skill) as f64
            }
            _ => 0.0,
        };
        let candidate = Candidate { id, skill, due };
        match skill {
            None => groups[2].push(candidate),
            Some(_) if due < 1.0 => ahead.push(candidate),
            Some(_) => groups[usize::from(is_known)].push(candidate),
        }
    }
    if weak >= LEARNING && !(groups[0].is_empty() && groups[1].is_empty()) {
        groups[2].clear();
    }
    let share = |i: &usize| {
        if groups[*i].is_empty() {
            0.0
        } else {
            SHARES[*i]
        }
    };
    let missing = |c: &Candidate| 1.0 - c.skill.unwrap_or(0.0);
    let (word, reason) = if groups.iter().all(Vec::is_empty) {
        // The closest to its review. If all have been asked today, the weakest.
        let weight = |c: &Candidate| c.due.max(0.0).powi(4) + 1e-3 * (0.05 + missing(c));
        (draw(&ahead, weight, random)?, Reason::Ahead)
    } else {
        let i = *draw(&[0, 1, 2], share, random)?;
        let weight = |c: &Candidate| match c.skill {
            Some(_) => missing(c) + c.due.min(3.0),
            None => 1.0,
        };
        let reason = [Reason::Weak, Reason::Review, Reason::New][i];
        (draw(&groups[i], weight, random)?, reason)
    };
    Some(Pick {
        id: word.id,
        reason,
    })
}

/// Selects what to ask in addition to the word. The less an item is known, the more likely it is.
pub fn pick_item<'a>(items: &[&'a str], log: &[Answer], random: Random) -> Option<&'a str> {
    let weight = |item: &&str| {
        let skill = skill_of(log.iter().filter(|a| a.item == *item));
        1.0 + 2.0 * (1.0 - skill.unwrap_or(0.0))
    };
    draw(items, weight, random).copied()
}

/// Selects one by chance, in proportion to the weights.
fn draw<'a, T>(list: &'a [T], weight: impl Fn(&T) -> f64, random: Random) -> Option<&'a T> {
    let mut rest = random() * list.iter().map(&weight).sum::<f64>();
    for item in list {
        rest -= weight(item);
        if rest < 0.0 {
            return Some(item);
        }
    }
    // Only because of rounding.
    list.iter().rev().find(|i| weight(i) > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vocab::Moment;

    fn random(mut seed: u64) -> impl FnMut() -> f64 {
        move || {
            seed = seed * 16807 % 2_147_483_647;
            seed as f64 / 2_147_483_647.0
        }
    }

    fn answer(time: i64, item: &'static str, right: bool) -> Answer {
        let outcome = if right {
            Outcome::Right
        } else {
            Outcome::Wrong
        };
        Answer {
            time: Moment(time),
            item: item.into(),
            outcome,
        }
    }

    /// One answer a day from 2027-01-01 on; `1` is right.
    fn days(results: &str) -> Vec<Answer> {
        let answers = results.chars().enumerate();
        let answers =
            answers.map(|(i, c)| answer((20_270_101 + i as i64) * 1_000_000, "word", c == '1'));
        answers.collect()
    }

    #[test]
    fn examples_of_the_specification() {
        for (results, percent, days_left) in [
            ("1", 67, 3),
            ("11", 79, 7),
            ("1111", 86, 21),
            ("1111111", 90, 45),
            ("0", 0, 1),
            ("011", 60, 1),
            ("0111", 70, 3),
            ("1110", 59, 1),
        ] {
            let log = days(results);
            let skill = skill(&log).unwrap();
            assert_eq!((skill * 100.0).round() as i32, percent, "{results}");
            let last = log.last().unwrap().time.date();
            assert_eq!(next_in(&log, last), Some(days_left), "{results}");
            assert_eq!(next_in(&log, Date(last.0 + 2)), Some(days_left - 2));
        }
        assert_eq!(skill(&[]), None);
        assert_eq!(next_in(&[], Date(20270101)), None);
    }

    #[test]
    fn a_day_counts_once_and_a_question_by_its_items() {
        let day = 20_270_101_000_000;
        let half = [answer(day, "word", true), answer(day, "te_form", false)];
        assert!((skill(&half).unwrap() - 0.5 / 1.5).abs() < 1e-9);
        // The second question is right, so the day is 0.75.
        let mut two = half.to_vec();
        two.push(answer(day + 1, "word", true));
        assert!((skill(&two).unwrap() - 0.75 / 1.5).abs() < 1e-9);
        let many: Vec<_> = (0..50).map(|i| answer(day + i, "word", true)).collect();
        assert_eq!(skill(&many), skill(&many[..1]));
        let mut gave_up = many[..1].to_vec();
        gave_up[0].outcome = Outcome::GaveUp;
        assert_eq!(skill(&gave_up), Some(0.0));
    }

    fn pick(words: &[(i64, Vec<Answer>)], round: &Round, today: i32, seed: u64) -> Pick {
        let scope: Vec<_> = words.iter().map(|(id, log)| (*id, &log[..])).collect();
        pick_word(&scope, round, Date(today), &mut random(seed)).unwrap()
    }

    #[test]
    fn asks_every_word_once_before_starting_again() {
        let words: Vec<_> = (0..9)
            .map(|i| (i, days(["", "0", "11"][i as usize % 3])))
            .collect();
        let mut round = Round::default();
        let mut ids = Vec::new();
        for i in 0..18 {
            let id = pick(&words, &round, 20270104, i + 7).id;
            round.note(id);
            ids.push(id);
        }
        let first: HashSet<_> = ids[..9].iter().collect();
        assert_eq!(first.len(), 9);
        // Not one of the 4 asked last.
        for i in 9..18 {
            assert!(!ids[i - 4..i].contains(&ids[i]), "{ids:?}");
        }
        assert!(pick_word(&[], &round, Date(20270104), &mut random(1)).is_none());
        let one = [(5, days("1"))];
        round.note(5);
        assert_eq!(pick(&one, &round, 20270101, 1).id, 5);
    }

    #[test]
    fn due_words_come_first_when_many_are_weak() {
        let reasons = |weak: i64, today: i32| {
            let mut words: Vec<_> = (0..weak).map(|i| (i, days("0"))).collect();
            words.extend((100..150).map(|i| (i, days("1"))));
            words.extend((200..250).map(|i| (i, Vec::new())));
            let mut counts = [0; 4];
            for seed in 1..=1000 {
                let pick = pick(&words, &Round::default(), today, seed * 7919);
                counts[pick.reason as usize] += 1;
            }
            counts
        };
        // Everything is due: 5 to 3 to 2.
        let [weak, review, new, ahead] = reasons(19, 20270110);
        assert!(
            (440..560).contains(&weak) && (250..350).contains(&review),
            "{weak} {review}"
        );
        assert!((150..250).contains(&new) && ahead == 0, "{new} {ahead}");
        let [_, _, new, ahead] = reasons(20, 20270110);
        assert_eq!((new, ahead), (0, 0));
        // Nothing is due on the same day, so there is time for new words.
        assert_eq!(reasons(30, 20270101), [0, 0, 1000, 0]);
    }

    #[test]
    fn reviews_ahead_what_is_closest() {
        // Due after 3 days and after 7 days; 2 days have passed.
        let words = [(1, days("1")), (2, days("11"))];
        let ones = (1..=300).filter(|s| {
            let pick = pick(&words, &Round::default(), 20270103, s * 7919);
            assert_eq!(pick.reason, Reason::Ahead);
            pick.id == 1
        });
        assert!(ones.count() > 270);
    }

    #[test]
    fn prefers_items_that_are_not_known() {
        let day = 20_270_101_000_000;
        let log = [
            answer(day, "masu_form", true),
            answer(day + 1, "te_form", false),
        ];
        let mut counts = [0; 3];
        let items = ["masu_form", "te_form", "nai_form"];
        let mut random = random(99);
        for _ in 0..3000 {
            let item = pick_item(&items, &log, &mut random).unwrap();
            counts[items.iter().position(|i| *i == item).unwrap()] += 1;
        }
        // The weights are 5/3, 3 and 3.
        assert!((560..740).contains(&counts[0]), "{counts:?}");
        assert_eq!(pick_item(&[], &log, &mut random), None);
    }
}
