//! The records of a page and how they are arranged into rows. No UI code.

use crate::health::{
    Date, Number, Record, number,
    stats::{self, Month},
};
use std::ops::{Range, RangeInclusive};

#[derive(Debug, Default)]
pub struct Content {
    all: Vec<Record>,
    range: Option<RangeInclusive<Date>>,
    shown: Range<usize>,
    months: Vec<Month>,
    /// The row of the header of each month.
    headers: Vec<usize>,
    /// How many decimals each value is shown with.
    decimals: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row<'a> {
    Month(&'a Month),
    Item(&'a Record),
}

impl Content {
    /// The records must be sorted by time and number.
    pub fn new(all: Vec<Record>) -> Self {
        let mut content = Self {
            all,
            ..Self::default()
        };
        content.arrange();
        content
    }

    fn arrange(&mut self) {
        self.shown = match &self.range {
            Some(range) => stats::position(&self.all, range),
            None => 0..self.all.len(),
        };
        let shown = &self.all[self.shown.clone()];
        let width = shown.iter().map(|r| r.entry.values.len()).max();
        self.decimals = (0..width.unwrap_or_default())
            .map(|i| number::decimals(shown.iter().filter_map(|r| r.entry.values.get(i).copied())))
            .collect();
        self.months = stats::months(shown);
        self.headers = self
            .months
            .iter()
            .enumerate()
            .map(|(i, m)| m.range.start + i)
            .collect();
    }

    /// Everything, regardless of the display range.
    pub fn all(&self) -> &[Record] {
        &self.all
    }

    pub fn shown(&self) -> &[Record] {
        &self.all[self.shown.clone()]
    }

    pub fn months(&self) -> &[Month] {
        &self.months
    }

    /// A value the way its column shows it. What has not been measured is empty.
    pub fn text(&self, field: usize, value: Number) -> String {
        if value.is_zero() {
            return String::new();
        }
        let decimals = self.decimals.get(field).copied().unwrap_or_default();
        number::fixed(value, decimals)
    }

    pub fn range(&self) -> Option<&RangeInclusive<Date>> {
        self.range.as_ref()
    }

    pub fn set_range(&mut self, range: Option<RangeInclusive<Date>>) {
        self.range = range;
        self.arrange();
    }

    pub fn insert(&mut self, r: Record) {
        let key = (r.entry.time, r.id);
        let i = self.all.partition_point(|o| (o.entry.time, o.id) < key);
        self.all.insert(i, r);
        self.arrange();
    }

    pub fn replace(&mut self, r: Record) {
        self.all.retain(|o| o.id != r.id);
        self.insert(r);
    }

    pub fn remove(&mut self, id: i64) {
        self.all.retain(|o| o.id != id);
        self.arrange();
    }

    pub fn row_count(&self) -> usize {
        self.shown.len() + self.months.len()
    }

    pub fn row(&self, row: usize) -> Option<Row<'_>> {
        let month = self.month_of(row);
        if *self.headers.get(month)? == row {
            Some(Row::Month(&self.months[month]))
        } else {
            self.shown().get(row - month - 1).map(Row::Item)
        }
    }

    /// The month that a row belongs to.
    pub fn month_of(&self, row: usize) -> usize {
        self.headers
            .partition_point(|h| *h <= row)
            .saturating_sub(1)
    }

    pub fn row_of_month(&self, month: usize) -> usize {
        self.headers.get(month).copied().unwrap_or_default()
    }

    pub fn row_of(&self, id: i64) -> Option<usize> {
        let i = self.shown().iter().position(|r| r.id == id)?;
        let months = self.months.partition_point(|m| m.range.start <= i);
        Some(i + months)
    }

    pub fn get(&self, id: i64) -> Option<&Record> {
        self.shown().iter().find(|r| r.id == id)
    }

    /// The next record up or down, skipping the headers.
    pub fn neighbor(&self, id: Option<i64>, down: bool) -> Option<i64> {
        let shown = self.shown();
        let current = id.and_then(|id| shown.iter().position(|r| r.id == id));
        let i = match (current, down) {
            (Some(i), true) => (i + 1).min(shown.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
            (None, _) => shown.len().checked_sub(1)?,
        };
        Some(shown[i].id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::{Entry, Meal, Moment};

    fn record(id: i64, date: i32) -> Record {
        Record {
            id,
            entry: Entry {
                time: Moment::new(Date(date), 8, 0),
                values: vec![Number::new(50 + id, 1), Number::ZERO],
                meal: Meal::Normal,
                comment: String::new(),
            },
        }
    }

    /// Headers as negative months, records as their numbers.
    fn rows(content: &Content) -> Vec<i64> {
        (0..content.row_count())
            .map(|i| match content.row(i).unwrap() {
                Row::Month(m) => -i64::from(m.year_month),
                Row::Item(r) => r.id,
            })
            .collect()
    }

    fn sample() -> Content {
        Content::new(vec![
            record(1, 20260105),
            record(2, 20260120),
            record(3, 20260301),
        ])
    }

    #[test]
    fn rows_are_grouped_by_month() {
        let mut content = sample();
        assert_eq!(rows(&content), [-202601, 1, 2, -202603, 3]);
        assert!(content.row(5).is_none());
        assert_eq!(content.row_of(1), Some(1));
        assert_eq!(content.row_of(3), Some(4));
        assert_eq!(content.row_of(9), None);
        assert_eq!(content.row_of_month(1), 3);
        assert_eq!([0, 2, 3, 4].map(|row| content.month_of(row)), [0, 0, 1, 1]);

        content.set_range(Some(Date(20260110)..=Date(20260301)));
        assert_eq!(rows(&content), [-202601, 2, -202603, 3]);
        assert_eq!(content.row_of(3), Some(3));
        assert_eq!(content.all().len(), 3);

        content.set_range(Some(Date(20270101)..=Date(20270101)));
        assert!(rows(&content).is_empty());
        assert!(Content::default().row(0).is_none());
    }

    #[test]
    fn changes_keep_the_order() {
        let mut content = sample();
        content.insert(record(4, 20260105));
        assert_eq!(rows(&content), [-202601, 1, 4, 2, -202603, 3]);
        content.replace(record(1, 20260401));
        assert_eq!(rows(&content), [-202601, 4, 2, -202603, 3, -202604, 1]);
        content.remove(3);
        assert_eq!(rows(&content), [-202601, 4, 2, -202604, 1]);
    }

    #[test]
    fn a_column_has_the_same_number_of_decimals() {
        let content = sample();
        assert_eq!(content.text(0, 5.into()), "5.0");
        assert_eq!(content.text(0, Number::ZERO), "");
        assert_eq!(content.text(1, 5.into()), "5");
    }

    #[test]
    fn moves_the_selection() {
        let content = sample();
        assert_eq!(content.neighbor(None, false), Some(3));
        assert_eq!(content.neighbor(Some(3), true), Some(3));
        assert_eq!(content.neighbor(Some(3), false), Some(2));
        assert_eq!(content.neighbor(Some(1), false), Some(1));
        assert_eq!(Content::default().neighbor(None, true), None);
    }
}
