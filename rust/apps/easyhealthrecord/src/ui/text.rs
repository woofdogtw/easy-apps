//! Texts in the current language.

use crate::{
    health::{Date, Error, Kind, Meal, Moment, files::NameError, number, number::NumberError},
    sync,
};
use jiff::{Timestamp, tz::TimeZone};
use rusqlite::ErrorCode;
use rust_i18n::t;

/// Picks the closest of the languages this program has.
pub fn language(system: Option<&str>) -> &'static str {
    let system = system.unwrap_or_default().replace('_', "-").to_lowercase();
    let mut parts = system.split(['-', '.']);
    if parts.next() != Some("zh") {
        return "en";
    }
    if parts.any(|p| matches!(p, "hant" | "tw" | "hk" | "mo")) {
        "zh-TW"
    } else {
        "zh-CN"
    }
}

/// A text whose key is only known at run time.
pub fn text(group: &str, key: &str) -> String {
    t!(format!("{group}.{key}")).into_owned()
}

pub fn date(date: Date) -> String {
    format!("{}/{}/{}", date.year(), date.month(), date.day())
}

pub fn moment(moment: Moment) -> String {
    let (hour, minute) = (moment.hour(), moment.minute());
    format!("{} {hour:02}:{minute:02}", date(moment.date()))
}

/// A Unix time in the time zone of the user.
pub fn time(seconds: i64) -> String {
    match Timestamp::from_second(seconds) {
        // New databases have not been changed yet.
        Ok(time) if seconds > 0 => {
            let time = time.to_zoned_datetime(TimeZone::system());
            time.strftime("%Y/%-m/%-d %H:%M").to_string()
        }
        _ => "-".into(),
    }
}

pub fn month(year_month: i32) -> String {
    let month = text("month", &format!("m{}", year_month % 100));
    t!("book.month", year = year_month / 100, month = month).into_owned()
}

pub fn kind(kind: Kind) -> String {
    text("kind", kind.name())
}

pub fn meal(meal: Meal) -> String {
    let key = match meal {
        Meal::Normal => "normal",
        Meal::Before => "before",
        Meal::After => "after",
    };
    text("meal", key)
}

/// The main values of a record, for example `120/80`.
pub fn brief(kind: Kind, values: &[crate::health::Number]) -> String {
    let required = kind.fields().iter().zip(values);
    let required = required.filter(|(field, _)| field.required);
    let values: Vec<_> = required.map(|(_, v)| number::plain(*v)).collect();
    values.join("/")
}

/// A number of things, with thousands separators.
pub fn count(count: usize) -> String {
    let digits = count.to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// One line of text for places that cannot show more.
pub fn single_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn descript(descript: &str) -> String {
    if descript.trim().is_empty() {
        t!("app.untitled").into_owned()
    } else {
        single_line(descript)
    }
}

pub fn error(error: &Error) -> String {
    match error {
        Error::Sqlite(e) => match e.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => t!("error.busy"),
            Some(ErrorCode::DiskFull) => t!("error.full"),
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => t!("error.damaged"),
            _ => t!("error.sqlite", error = e),
        },
        Error::Io(e) if is_in_use(e) => t!("error.in_use", error = e),
        Error::Io(e) => t!("error.io", error = e),
        Error::NotOurs => t!("error.not_ours"),
        Error::TooNew(_) => t!("error.too_new"),
        Error::ReadOnly => t!("error.read_only"),
        Error::Cancelled => t!("error.cancelled"),
        Error::NotFound => t!("error.not_found"),
        Error::BadRecord(id) => t!("error.bad_record", id = id),
        Error::FileExists => t!("error.file_exists"),
        Error::SameFile => t!("error.same_file"),
        Error::FileName(e) => return name_error(*e),
    }
    .into_owned()
}

/// Windows does not replace, rename or delete a file that another program has open. Depending on
/// the operation it calls that a missing permission.
fn is_in_use(error: &std::io::Error) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    cfg!(windows)
        && (error.kind() == std::io::ErrorKind::PermissionDenied
            || error.raw_os_error() == Some(SHARING_VIOLATION))
}

pub fn sync_error(error: &sync::Error) -> String {
    use sync::Error;
    match error {
        Error::Connect(e) => t!("sync_error.connect", error = e),
        Error::NoTls(e) => t!("sync_error.no_tls", error = e),
        Error::Login => t!("sync_error.login"),
        Error::LoggedOut => t!("sync_error.logged_out"),
        Error::Denied => t!("sync_error.denied"),
        Error::Full => t!("sync_error.full"),
        Error::Untrusted(_) => t!("sync_error.untrusted"),
        Error::KeyFile(e) => t!("sync_error.key_file", error = e),
        Error::Passphrase => t!("sync_error.passphrase"),
        Error::Folder => t!("sync_error.folder"),
        Error::SeveralFolders(name) => t!("sync_error.several_folders", name = name),
        Error::Missing(name) => t!("sync_error.missing", name = name),
        Error::Network(e) => t!("sync_error.network", error = e),
        Error::Refused(e) => t!("sync_error.refused", error = e),
        Error::Damaged => t!("sync_error.damaged"),
        // Only programs whose files can belong to each other or not find this.
        Error::RemoteInvalid | Error::Incompatible => t!("sync_error.remote_invalid"),
        Error::LocalInvalid => t!("sync_error.local_invalid"),
        Error::LocalChanged => t!("sync_error.local_changed"),
        Error::Local(e) => t!("sync_error.local", error = e),
        Error::Stopped => t!("sync_error.stopped"),
    }
    .into_owned()
}

pub fn name_error(error: NameError) -> String {
    match error {
        NameError::Empty => t!("error.name_empty"),
        NameError::Forbidden => t!("error.name_forbidden"),
        NameError::Reserved => t!("error.name_reserved"),
        NameError::TooLong => t!("error.name_too_long"),
    }
    .into_owned()
}

pub fn number_error(error: NumberError) -> String {
    match error {
        NumberError::Missing => t!("error.number_missing"),
        NumberError::NotNumber => t!("error.number"),
        NumberError::NotInteger => t!("error.number_integer"),
        NumberError::TooManyDecimals => t!("error.number_decimals"),
        NumberError::TooManyDigits => t!("error.number_digits"),
    }
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_counts_and_values() {
        assert_eq!(
            [7, 120, 1000, 1234567].map(count),
            ["7", "120", "1,000", "1,234,567"]
        );
        let values = [120.into(), 80.into(), 65.into()];
        assert_eq!(brief(Kind::Pressure, &values), "120/80");
        assert_eq!(brief(Kind::Weight, &values), "120");
        assert_eq!(moment(Moment(20_260_301_070_500)), "2026/3/1 07:05");
    }
}
