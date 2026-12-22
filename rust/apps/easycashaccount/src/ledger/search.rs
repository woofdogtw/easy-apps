//! Search. All transactions are in memory, so it compares the list directly; results can be
//! searched again.

use super::{Date, Kind, Money, Transaction};
use std::ops::{Range, RangeInclusive};

/// Conditions that are not set are `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Conditions {
    /// One matching condition is enough; otherwise all must match.
    pub any: bool,
    pub date: Option<RangeInclusive<Date>>,
    pub type_name: Option<String>,
    pub kind: Option<Kind>,
    pub money: Option<RangeInclusive<Money>>,
    pub descript: Option<String>,
    pub location: Option<String>,
}

/// Texts match partially and ignore case. Without any condition the result is empty, like the
/// original.
pub fn search(transactions: &[Transaction], conditions: &Conditions) -> Vec<Transaction> {
    let lower = |s: &Option<String>| s.as_ref().map(|s| s.to_lowercase());
    let type_name = lower(&conditions.type_name);
    let descript = lower(&conditions.descript);
    let location = lower(&conditions.location);
    let contains = |text: &str, part: &Option<String>| {
        part.as_ref()
            .map(|part| text.to_lowercase().contains(part.as_str()))
    };
    let matches = |t: &&Transaction| {
        let e = &t.entry;
        let mut checks = [
            conditions.date.as_ref().map(|r| r.contains(&e.date)),
            conditions.kind.map(|k| k == e.kind),
            conditions.money.as_ref().map(|r| r.contains(&e.money)),
            contains(&e.type_name, &type_name),
            contains(&e.descript, &descript),
            contains(&e.location, &location),
        ]
        .into_iter()
        .flatten()
        .peekable();
        checks.peek().is_some()
            && if conditions.any {
                checks.any(|ok| ok)
            } else {
                checks.all(|ok| ok)
            }
    };
    transactions.iter().filter(matches).cloned().collect()
}

/// The position of the display range in the list. The list must be sorted by date.
pub fn position(transactions: &[Transaction], range: &RangeInclusive<Date>) -> Range<usize> {
    let start = transactions.partition_point(|t| t.entry.date < *range.start());
    let end = transactions.partition_point(|t| t.entry.date <= *range.end());
    start..end.max(start)
}
