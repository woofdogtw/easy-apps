//! Dates as stored in the database: `YYYY * 10000 + MM * 100 + DD`.

use jiff::{Timestamp, ZonedDateTime, civil, tz::TimeZone};

/// Keeps the stored value. Dates that do not exist (such as 20230231) can still be read and written
/// back, only not converted.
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

    /// Version 1 stores the Unix time of local midnight.
    ///
    /// The WinRT version converts in UTC, which is a day early in Taiwan. This follows `schema.md`
    /// and the Qt version and uses local time.
    pub(super) fn from_v1(seconds: i64, tz: &TimeZone) -> Option<Self> {
        let time = Timestamp::from_second(seconds).ok()?;
        Some(tz.to_datetime(time).date().into())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_1_dates_are_local_midnight() {
        // 2013-05-01 00:00 +08:00 is the previous day in UTC.
        let taipei = TimeZone::get("Asia/Taipei").unwrap();
        assert_eq!(Date::from_v1(1_367_337_600, &taipei), Some(Date(20130501)));
        assert_eq!(Date::from_v1(i64::MAX, &taipei), None);
    }
}
