//! Sums, grouping by month, and the calculations of the statistics pages.

use super::{Date, Kind, Money, Transaction};
use rust_decimal::{Decimal, RoundingStrategy};
use std::{collections::HashMap, ops::Range};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sums {
    pub income: Money,
    pub expense: Money,
    pub budget: Money,
}

impl Sums {
    pub fn of(transactions: &[Transaction]) -> Self {
        let mut sums = Self::default();
        transactions.iter().for_each(|t| sums.add(t));
        sums
    }

    fn add(&mut self, t: &Transaction) {
        match t.entry.kind {
            Kind::Income => self.income += t.entry.money,
            Kind::Expense => self.expense += t.entry.money,
            Kind::Budget => self.budget += t.entry.money,
        }
    }

    pub fn get(&self, kind: Kind) -> Money {
        match kind {
            Kind::Income => self.income,
            Kind::Expense => self.expense,
            Kind::Budget => self.budget,
        }
    }

    /// The grand total, called "remain" on the budget page: income + budget - expense.
    pub fn remain(&self) -> Money {
        self.income + self.budget - self.expense
    }
}

/// One month of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Month {
    /// `YYYYMM`
    pub year_month: i32,
    /// Position in the list.
    pub range: Range<usize>,
    pub sums: Sums,
}

/// Groups by month. The list must be sorted by date.
pub fn months(transactions: &[Transaction]) -> Vec<Month> {
    let mut start = 0;
    transactions
        .chunk_by(|a, b| a.entry.date.year_month() == b.entry.date.year_month())
        .map(|group| {
            let range = start..start + group.len();
            start = range.end;
            Month {
                year_month: group[0].entry.date.year_month(),
                range,
                sums: Sums::of(group),
            }
        })
        .collect()
}

/// Sums per type, in order of appearance.
pub fn by_type(transactions: &[Transaction]) -> Vec<(String, Sums)> {
    let mut index = HashMap::new();
    let mut list: Vec<(String, Sums)> = Vec::new();
    for t in transactions {
        let name = t.entry.type_name.as_str();
        let i = *index.entry(name).or_insert_with(|| {
            list.push((name.into(), Sums::default()));
            list.len() - 1
        });
        list[i].1.add(t);
    }
    list
}

/// Average per day = remain / (end - today + 1), rounded to three decimals. `None` when the end
/// date is before today.
pub fn daily_remain(remain: Money, today: Date, end: Date) -> Option<Money> {
    let days = (end.civil()? - today.civil()?).get_days() + 1;
    (days > 0).then(|| super::money::round(remain / Decimal::from(days)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    pub type_name: String,
    pub money: Money,
    /// Always two decimals; 0 when the total is 0.
    pub percent: Decimal,
}

/// The share of each type in one kind, largest amount first.
pub fn shares(transactions: &[Transaction], kind: Kind) -> Vec<Share> {
    let total = Sums::of(transactions).get(kind);
    let mut list: Vec<Share> = by_type(transactions)
        .into_iter()
        .map(|(type_name, sums)| {
            let money = sums.get(kind);
            let percent = (money * Decimal::ONE_HUNDRED)
                .checked_div(total)
                .unwrap_or_default();
            let mut percent =
                percent.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
            percent.rescale(2);
            Share {
                type_name,
                money,
                percent,
            }
        })
        .collect();
    list.sort_by_key(|s| std::cmp::Reverse(s.money));
    list
}
