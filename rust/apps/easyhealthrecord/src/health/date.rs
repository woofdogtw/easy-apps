//! Dates and times as stored in the database: `YYYYMMDDhhmmss` as a decimal number.

use jiff::{ZonedDateTime, civil};

const EPOCH: civil::Date = civil::Date::constant(1970, 1, 1);

/// `YYYYMMDD`. Keeps the stored value: dates that do not exist (such as 20230231) can still be read
/// and written back, only not converted.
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

    /// The day of a number of minutes given by `Moment::minutes`.
    pub fn from_minutes(minutes: i64) -> Option<Self> {
        let days = jiff::Span::new().try_days(minutes.div_euclid(1440)).ok()?;
        Some(EPOCH.checked_add(days).ok()?.into())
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
}

impl From<civil::Date> for Date {
    fn from(d: civil::Date) -> Self {
        Self(i32::from(d.year()) * 10000 + i32::from(d.month()) * 100 + i32::from(d.day()))
    }
}

/// `yyyy-MM-dd`
impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02}",
            self.year(),
            self.month(),
            self.day()
        )
    }
}

/// `YYYYMMDDhhmmss` in the time of the place where it was measured. Keeps the stored value too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment(pub i64);

impl Moment {
    /// The program works with minutes; other versions may have stored seconds.
    pub fn new(date: Date, hour: i8, minute: i8) -> Self {
        let time = i64::from(hour) * 10_000 + i64::from(minute) * 100;
        Self(i64::from(date.0) * 1_000_000 + time)
    }

    /// The current minute.
    pub fn now() -> Self {
        let now = ZonedDateTime::now();
        Self::new(now.date().into(), now.hour(), now.minute())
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

    pub fn hour(self) -> i64 {
        self.0 / 10_000 % 100
    }

    pub fn minute(self) -> i64 {
        self.0 / 100 % 100
    }

    /// The time of the day for the field; damaged ones are midnight.
    pub fn time(self) -> civil::Time {
        let part = |n: i64| i8::try_from(n).unwrap_or_default();
        civil::Time::new(part(self.hour()), part(self.minute()), 0, 0).unwrap_or_default()
    }

    /// The minutes since some fixed time, for the place in a chart.
    pub fn minutes(self) -> Option<i64> {
        let days = i64::from((self.date().civil()? - EPOCH).get_days());
        Some(days * 1440 + self.hour() * 60 + self.minute())
    }
}

/// `yyyy-MM-dd hh:mm`
impl std::fmt::Display for Moment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {:02}:{:02}", self.date(), self.hour(), self.minute())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_have_24_hours() {
        let evening = Moment::new(Date(20261220), 20, 5);
        assert_eq!(evening.0, 20_261_220_200_500);
        assert_eq!(evening.to_string(), "2026-12-20 20:05");
        assert_eq!(evening.date(), Date(20261220));
        assert_eq!(evening.time(), civil::time(20, 5, 0, 0));
        assert_eq!(Moment(20_261_220_996_100).time(), civil::Time::midnight());
        let next = Moment::new(Date(20261221), 0, 5);
        assert_eq!(next.minutes().unwrap() - evening.minutes().unwrap(), 240);
        assert_eq!(
            Date::from_minutes(next.minutes().unwrap()),
            Some(Date(20261221))
        );
        assert_eq!(Date::from_minutes(-1), Some(Date(19691231)));
        assert_eq!(Moment::from_db(0), None);
        assert_eq!(Moment::from_db(i64::MAX), None);
    }
}
