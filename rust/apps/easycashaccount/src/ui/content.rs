//! The transactions of a page and how they are arranged into rows. No UI code.

use crate::ledger::{
    Date, Transaction,
    search::position,
    stats::{self, Month, Sums},
};
use std::ops::{Range, RangeInclusive};

#[derive(Debug, Default)]
pub struct Content {
    all: Vec<Transaction>,
    range: Option<RangeInclusive<Date>>,
    shown: Range<usize>,
    months: Vec<Month>,
    /// The row of the header of each month.
    headers: Vec<usize>,
    sums: Sums,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row<'a> {
    Month(&'a Month),
    Item(&'a Transaction),
}

impl Content {
    /// The transactions must be sorted by date and number.
    pub fn new(all: Vec<Transaction>) -> Self {
        let mut content = Self {
            all,
            ..Self::default()
        };
        content.arrange();
        content
    }

    fn arrange(&mut self) {
        self.shown = match &self.range {
            Some(range) => position(&self.all, range),
            None => 0..self.all.len(),
        };
        self.months = stats::months(self.shown());
        self.headers = self
            .months
            .iter()
            .enumerate()
            .map(|(i, m)| m.range.start + i)
            .collect();
        self.sums = Sums::of(self.shown());
    }

    /// Everything, regardless of the display range.
    pub fn all(&self) -> &[Transaction] {
        &self.all
    }

    pub fn shown(&self) -> &[Transaction] {
        &self.all[self.shown.clone()]
    }

    pub fn months(&self) -> &[Month] {
        &self.months
    }

    pub fn sums(&self) -> &Sums {
        &self.sums
    }

    pub fn range(&self) -> Option<&RangeInclusive<Date>> {
        self.range.as_ref()
    }

    pub fn set_range(&mut self, range: Option<RangeInclusive<Date>>) {
        self.range = range;
        self.arrange();
    }

    pub fn insert(&mut self, t: Transaction) {
        let key = (t.entry.date, t.no);
        let i = self.all.partition_point(|o| (o.entry.date, o.no) < key);
        self.all.insert(i, t);
        self.arrange();
    }

    pub fn replace(&mut self, t: Transaction) {
        self.all.retain(|o| o.no != t.no);
        self.insert(t);
    }

    pub fn remove(&mut self, no: i64) {
        self.all.retain(|o| o.no != no);
        self.arrange();
    }

    pub fn rename_type(&mut self, from: &str, to: &str) {
        for t in self.all.iter_mut().filter(|t| t.entry.type_name == from) {
            t.entry.type_name = to.into();
        }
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

    pub fn row_of(&self, no: i64) -> Option<usize> {
        let i = self.shown().iter().position(|t| t.no == no)?;
        let months = self.months.partition_point(|m| m.range.start <= i);
        Some(i + months)
    }

    pub fn get(&self, no: i64) -> Option<&Transaction> {
        self.shown().iter().find(|t| t.no == no)
    }

    /// The next transaction up or down, skipping the headers.
    pub fn neighbor(&self, no: Option<i64>, down: bool) -> Option<i64> {
        let shown = self.shown();
        let current = no.and_then(|no| shown.iter().position(|t| t.no == no));
        let i = match (current, down) {
            (Some(i), true) => (i + 1).min(shown.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
            (None, _) => shown.len().checked_sub(1)?,
        };
        Some(shown[i].no)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{Entry, Kind};

    fn transaction(no: i64, date: i32) -> Transaction {
        Transaction {
            no,
            entry: Entry {
                date: Date(date),
                type_name: "Food".into(),
                kind: Kind::Expense,
                money: 1.into(),
                descript: String::new(),
                location: String::new(),
            },
        }
    }

    /// Headers as negative months, transactions as their numbers.
    fn rows(content: &Content) -> Vec<i64> {
        (0..content.row_count())
            .map(|i| match content.row(i).unwrap() {
                Row::Month(m) => -i64::from(m.year_month),
                Row::Item(t) => t.no,
            })
            .collect()
    }

    fn sample() -> Content {
        Content::new(vec![
            transaction(1, 20260105),
            transaction(2, 20260120),
            transaction(3, 20260301),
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

        content.set_range(Some(Date(20260110)..=Date(20260331)));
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
        content.insert(transaction(4, 20260105));
        assert_eq!(rows(&content), [-202601, 1, 4, 2, -202603, 3]);
        content.replace(transaction(1, 20260401));
        assert_eq!(rows(&content), [-202601, 4, 2, -202603, 3, -202604, 1]);
        content.remove(3);
        assert_eq!(rows(&content), [-202601, 4, 2, -202604, 1]);
        assert_eq!(content.sums().expense, 3.into());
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
