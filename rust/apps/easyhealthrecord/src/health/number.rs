//! Measured values. The database stores `REAL`, but averages are calculated in decimal, so that
//! they do not show errors of binary fractions.

use super::Field;
use rust_decimal::{Decimal, RoundingStrategy};

pub type Number = Decimal;

pub const MAX_INTEGER_DIGITS: usize = 6;
pub const MAX_DECIMALS: usize = 2;

/// The largest value accepted from a database. It is far beyond what can be entered: it only
/// rejects damaged data and guarantees that sums cannot overflow.
const LIMIT: f64 = 1e12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberError {
    /// A required value is empty or 0.
    Missing,
    NotNumber,
    NotInteger,
    TooManyDecimals,
    TooManyDigits,
}

/// Checks a value entered by the user. Empty is 0, which means not measured.
pub fn parse(input: &str, field: &Field) -> Result<Number, NumberError> {
    let input = input.trim();
    let (integer, decimals) = match input.split_once('.') {
        Some((i, d)) => (i, Some(d)),
        None => (input, None),
    };
    let is_number = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let value = if input.is_empty() {
        Number::ZERO
    } else if !is_number(integer) || !decimals.is_none_or(is_number) {
        return Err(NumberError::NotNumber);
    } else if field.integer && decimals.is_some() {
        return Err(NumberError::NotInteger);
    } else if decimals.is_some_and(|d| d.len() > MAX_DECIMALS) {
        return Err(NumberError::TooManyDecimals);
    } else if integer.len() > MAX_INTEGER_DIGITS {
        return Err(NumberError::TooManyDigits);
    } else {
        input.parse().map_err(|_| NumberError::NotNumber)?
    };
    if field.required && value.is_zero() {
        return Err(NumberError::Missing);
    }
    Ok(value)
}

/// Goes through the shortest decimal representation, so 0.1 in the database is exactly 0.1.
pub(super) fn from_real(value: f64) -> Option<Number> {
    if !value.is_finite() || value.abs() > LIMIT {
        return None;
    }
    value.to_string().parse().ok()
}

pub(super) fn to_real(value: Number) -> f64 {
    // `Decimal::to_f64` is not guaranteed to give the nearest value. Going through text writes back
    // the same `REAL` that was read.
    value.to_string().parse().unwrap_or_default()
}

/// Rounds half up to two decimals and drops trailing zeros.
pub fn round(value: Number) -> Number {
    value
        .round_dp_with_strategy(MAX_DECIMALS as u32, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
}

/// Text for input fields. What has not been measured is empty.
pub fn plain(value: Number) -> String {
    if value.is_zero() {
        String::new()
    } else {
        round(value).to_string()
    }
}

/// The decimals that are needed to show all of the values.
pub fn decimals(values: impl IntoIterator<Item = Number>) -> u32 {
    let scales = values.into_iter().map(|v| round(v).scale());
    scales.max().unwrap_or_default()
}

/// Text with a fixed number of decimals, so that the points of a column are in one line.
pub fn fixed(value: Number, decimals: u32) -> String {
    let mut value = value.round_dp_with_strategy(decimals, RoundingStrategy::MidpointAwayFromZero);
    value.rescale(decimals);
    value.to_string()
}
