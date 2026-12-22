//! Amounts. The database stores `REAL`, but all arithmetic is decimal, so that 0.1 + 0.2 is not
//! 0.30000000000000004.

use rust_decimal::{Decimal, RoundingStrategy};

pub type Money = Decimal;

pub const MAX_INTEGER_DIGITS: usize = 12;
pub const MAX_DECIMALS: usize = 3;

/// The largest value accepted from a database. It is far beyond what can be entered: it only
/// rejects damaged data and guarantees that sums cannot overflow.
const LIMIT: f64 = 1e18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoneyError {
    Empty,
    NotNumber,
    TooManyDecimals,
    TooManyDigits,
}

/// Checks an amount entered by the user.
pub fn parse(input: &str) -> Result<Money, MoneyError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(MoneyError::Empty);
    }
    let digits = input.strip_prefix('-').unwrap_or(input);
    let (integer, decimals) = match digits.split_once('.') {
        Some((i, d)) => (i, Some(d)),
        None => (digits, None),
    };
    let is_number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !is_number(integer) || !decimals.is_none_or(is_number) {
        return Err(MoneyError::NotNumber);
    }
    if decimals.is_some_and(|d| d.len() > MAX_DECIMALS) {
        return Err(MoneyError::TooManyDecimals);
    }
    if integer.len() > MAX_INTEGER_DIGITS {
        return Err(MoneyError::TooManyDigits);
    }
    input.parse().map_err(|_| MoneyError::NotNumber)
}

/// Goes through the shortest decimal representation, so 0.1 in the database is exactly 0.1.
pub(super) fn from_real(value: f64) -> Option<Money> {
    if !value.is_finite() || value.abs() > LIMIT {
        return None;
    }
    value.to_string().parse().ok()
}

pub(super) fn to_real(value: Money) -> f64 {
    // `Decimal::to_f64` is not guaranteed to give the nearest value. Going through text writes back
    // the same `REAL` that was read.
    value.to_string().parse().unwrap_or_default()
}

/// Rounds half away from zero to three decimals and drops trailing zeros.
pub fn round(value: Money) -> Money {
    value
        .round_dp_with_strategy(MAX_DECIMALS as u32, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
}

/// Text for input fields, such as `-1234.5`.
pub fn plain(value: Money) -> String {
    round(value).to_string()
}

/// Text for lists and statistics, with thousands separators, such as `-1,234.5`.
pub fn display(value: Money) -> String {
    let text = plain(value);
    let (sign, text) = match text.strip_prefix('-') {
        Some(t) => ("-", t),
        None => ("", &*text),
    };
    let (integer, decimals) = match text.find('.') {
        Some(i) => text.split_at(i),
        None => (text, ""),
    };
    let mut out = String::from(sign);
    for (i, c) in integer.chars().enumerate() {
        if i > 0 && (integer.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out + decimals
}
