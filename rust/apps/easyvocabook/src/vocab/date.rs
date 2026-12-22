//! Dates and times as stored in the database: `YYYYMMDDhhmmss` as a decimal number, in the time of
//! the place where the user was.

use jiff::{ZonedDateTime, civil};

const EPOCH: civil::Date = civil::Date::constant(1970, 1, 1);

/// `YYYYMMDD`. Keeps the stored value, even if there is no such date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date(pub i32);

impl Date {
    pub fn new(year: i32, month: i32, day: i32) -> Option<Self> {
        let date = Self(year * 10000 + month * 100 + day);
        date.civil().map(|_| date)
    }

    pub fn today() -> Self {
        ZonedDateTime::now().date().into()
    }

    pub fn year(self) -> i32 {
        self.0 / 10000
    }

    pub fn month(self) -> i32 {
        self.0 / 100 % 100
    }

    pub fn day(self) -> i32 {
        self.0 % 100
    }

    /// `YYYYMM`, for grouping by month.
    pub fn year_month(self) -> i32 {
        self.0 / 100
    }

    pub fn civil(self) -> Option<civil::Date> {
        if self.0 <= 0 {
            return None;
        }
        civil::Date::new(
            self.year().try_into().ok()?,
            self.month().try_into().ok()?,
            self.day().try_into().ok()?,
        )
        .ok()
    }

    /// Counts days, to tell how far two dates are apart. Dates that do not exist count from the
    /// start of their month.
    pub fn number(self) -> i64 {
        let first = Self(self.year() * 10000 + self.month().clamp(1, 12) * 100 + 1);
        let first = first.civil().unwrap_or(EPOCH);
        i64::from((first - EPOCH).get_days()) + i64::from(self.day()) - 1
    }
}

impl From<civil::Date> for Date {
    fn from(d: civil::Date) -> Self {
        Self(i32::from(d.year()) * 10000 + i32::from(d.month()) * 100 + i32::from(d.day()))
    }
}

/// `yyyy-MM-dd`
impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (year, month, day) = (self.year(), self.month(), self.day());
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

/// `YYYYMMDDhhmmss`. Keeps the stored value too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment(pub i64);

impl Moment {
    pub fn new(date: Date, hour: i64, minute: i64, second: i64) -> Self {
        let time = hour * 10_000 + minute * 100 + second;
        Self(i64::from(date.0) * 1_000_000 + time)
    }

    pub fn now() -> Self {
        let now = ZonedDateTime::now();
        let (hour, minute, second) = (now.hour(), now.minute(), now.second());
        Self::new(now.date().into(), hour.into(), minute.into(), second.into())
    }

    /// `None` when it cannot be a date and time at all.
    pub(super) fn from_db(value: i64) -> Option<Self> {
        let date = i32::try_from(value / 1_000_000).ok()?;
        // From the year 1 on. Less digits are not a date and time.
        (date >= 10101).then_some(Self(value))
    }

    pub fn date(self) -> Date {
        // Values from the database have been checked, and the others come from a date.
        Date(i32::try_from(self.0 / 1_000_000).unwrap_or_default())
    }

    pub fn next_second(self) -> Self {
        let time = self.0 % 1_000_000;
        let seconds = time / 10_000 * 3600 + time / 100 % 100 * 60 + time % 100 + 1;
        if seconds >= 24 * 3600 {
            let tomorrow = self.date().civil().and_then(|d| d.tomorrow().ok());
            return Self::new(tomorrow.map_or(self.date(), Into::into), 0, 0, 0);
        }
        Self::new(self.date(), seconds / 3600, seconds / 60 % 60, seconds % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_days() {
        let days = |a: i32, b: i32| Date(b).number() - Date(a).number();
        assert_eq!(days(20261221, 20261221), 0);
        assert_eq!(days(20261231, 20270101), 1);
        assert_eq!(days(20280228, 20280301), 2);
        assert_eq!(days(20270228, 20270301), 1);
        assert_eq!(days(20270228, 20270231), 3);
    }

    #[test]
    fn seconds_carry_over() {
        let next = |n| Moment(n).next_second().0;
        assert_eq!(next(20_261_221_080_058), 20_261_221_080_059);
        assert_eq!(next(20_261_221_085_959), 20_261_221_090_000);
        assert_eq!(next(20_261_231_235_959), 20_270_101_000_000);
        assert_eq!(Moment::from_db(0), None);
        assert_eq!(Moment::from_db(i64::MAX), None);
    }
}
