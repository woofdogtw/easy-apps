//! Grouping by month, the display range, and the calculations of the statistics page.

use super::{Date, Field, Kind, Meal, Moment, Number, Record};
use rust_decimal::{Decimal, RoundingStrategy};
use std::ops::{Range, RangeInclusive};

/// One month of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Month {
    /// `YYYYMM`
    pub year_month: i32,
    /// Position in the list.
    pub range: Range<usize>,
}

/// Groups by month. The list must be sorted by time.
pub fn months(records: &[Record]) -> Vec<Month> {
    let month = |r: &Record| r.entry.time.date().year_month();
    let mut start = 0;
    records
        .chunk_by(|a, b| month(a) == month(b))
        .map(|group| {
            let range = start..start + group.len();
            start = range.end;
            Month {
                year_month: month(&group[0]),
                range,
            }
        })
        .collect()
}

/// The position of the display range in the list, with all of its last day. The list must be sorted
/// by time.
pub fn position(records: &[Record], range: &RangeInclusive<Date>) -> Range<usize> {
    let start = records.partition_point(|r| r.entry.time.date() < *range.start());
    let end = records.partition_point(|r| r.entry.time.date() <= *range.end());
    start..end.max(start)
}

/// What a row of the statistics is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    Field(&'static Field),
    /// Glucose values at different times of the day cannot be compared.
    Meal(Meal),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub subject: Subject,
    /// Everything that has been measured, from old to new. Never empty.
    pub points: Vec<(Moment, Number)>,
    pub min: Number,
    pub latest: Number,
    pub max: Number,
    /// Always two decimals.
    pub average: Number,
}

/// One summary for everything that has been measured. The list must be sorted by time.
pub fn summaries(kind: Kind, records: &[Record]) -> Vec<Summary> {
    let points = |value: &dyn Fn(&Record) -> Option<Number>| -> Vec<_> {
        let point = |r| value(r).filter(|v| !v.is_zero()).map(|v| (r.entry.time, v));
        records.iter().filter_map(point).collect()
    };
    match kind {
        Kind::Glucose => Meal::ALL
            .into_iter()
            .filter_map(|meal| {
                let value = |r: &Record| {
                    let e = &r.entry;
                    e.values.first().copied().filter(|_| e.meal == meal)
                };
                summary(Subject::Meal(meal), points(&value))
            })
            .collect(),
        _ => kind
            .fields()
            .iter()
            .enumerate()
            .filter_map(|(i, field)| {
                let value = |r: &Record| r.entry.values.get(i).copied();
                summary(Subject::Field(field), points(&value))
            })
            .collect(),
    }
}

fn summary(subject: Subject, points: Vec<(Moment, Number)>) -> Option<Summary> {
    let values = || points.iter().map(|(_, v)| *v);
    let average = values().sum::<Number>() / Decimal::from(points.len().max(1));
    let mut average = average.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
    average.rescale(2);
    Some(Summary {
        subject,
        min: values().min()?,
        latest: values().next_back()?,
        max: values().max()?,
        average,
        points,
    })
}

/// The latest value of each field, for comparison when the next one is entered.
pub fn latest(kind: Kind, records: &[Record]) -> Vec<Option<Number>> {
    (0..kind.fields().len())
        .map(|i| {
            let mut values = records.iter().rev().filter_map(|r| r.entry.values.get(i));
            values.find(|v| !v.is_zero()).copied()
        })
        .collect()
}
