//! Texts in the current language.

use crate::{
    ledger::{Date, Error, Kind, Money, files::NameError, money, money::MoneyError},
    sync,
};
use icu_collator::{CollatorBorrowed, CollatorPreferences, options::CollatorOptions};
use icu_locale_core::Locale;
use jiff::{Timestamp, tz::TimeZone};
use rusqlite::ErrorCode;
use rust_i18n::t;
use std::cmp::Ordering;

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
    let key = match kind {
        Kind::Income => "income",
        Kind::Expense => "expense",
        Kind::Budget => "budget",
    };
    text("kind", key)
}

pub fn amount(value: Money) -> String {
    money::display(value)
}

/// A number of things, with thousands separators.
pub fn count(count: usize) -> String {
    amount(count.into())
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

/// Sorts names the way the current language does, for example by strokes in Traditional Chinese,
/// but with Chinese characters after everything else.
pub fn sort(names: &mut [String]) {
    sort_in(&rust_i18n::locale(), names);
}

fn sort_in(language: &str, names: &mut [String]) {
    let collator = language.parse::<Locale>().ok().and_then(|locale| {
        let preferences = CollatorPreferences::from(&locale);
        CollatorBorrowed::try_new(preferences, CollatorOptions::default()).ok()
    });
    match collator {
        Some(collator) => names.sort_by(|a, b| compare(&collator, a, b)),
        None => names.sort(),
    }
}

/// The rules for Chinese put Chinese characters before Latin letters, unlike Windows. So the parts
/// in Chinese and in other scripts are compared one by one.
fn compare(collator: &CollatorBorrowed, a: &str, b: &str) -> Ordering {
    let (mut left, mut right) = (parts(a), parts(b));
    loop {
        let order = match (left.next(), right.next()) {
            (Some((a_chinese, a)), Some((b_chinese, b))) => a_chinese
                .cmp(&b_chinese)
                .then_with(|| collator.compare(a, b)),
            (None, None) => return a.cmp(b),
            (a, b) => return a.is_some().cmp(&b.is_some()),
        };
        if order.is_ne() {
            return order;
        }
    }
}

/// Splits where Chinese characters start or end, and tells which parts are Chinese.
fn parts(text: &str) -> impl Iterator<Item = (bool, &str)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let chinese = is_chinese(rest.chars().next()?);
        let end = rest.find(|c| is_chinese(c) != chinese);
        let (part, next) = rest.split_at(end.unwrap_or(rest.len()));
        rest = next;
        Some((chinese, part))
    })
}

fn is_chinese(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3ffff}')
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
        Error::NotLedger => t!("error.not_ledger"),
        Error::TooNew(_) => t!("error.too_new"),
        Error::ReadOnly => t!("error.read_only"),
        Error::Cancelled => t!("error.cancelled"),
        Error::NotFound => t!("error.not_found"),
        Error::EmptyType => t!("error.empty_type"),
        Error::TypeExists => t!("error.type_exists"),
        Error::TypeInUse(count) => t!("type.in_use", count = count),
        Error::BadTransaction(no) => t!("error.bad_transaction", no = no),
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

pub fn money_error(error: MoneyError) -> String {
    match error {
        MoneyError::Empty => t!("error.money_empty"),
        MoneyError::NotNumber => t!("error.money_number"),
        MoneyError::TooManyDecimals => t!("error.money_decimals"),
        MoneyError::TooManyDigits => t!("error.money_digits"),
    }
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_chinese_by_strokes_after_other_names() {
        // Characters with 1, 2 and 19 strokes.
        let (one, two, many) = ("\u{4e00}", "\u{4e8c}", "\u{985e}");
        let sorted = [
            "1".to_owned(),
            "a".to_owned(),
            format!("a{one}"),
            "B".to_owned(),
            one.to_owned(),
            two.to_owned(),
            many.to_owned(),
            format!("{many}1"),
            format!("{many}2"),
            format!("{many}{one}"),
        ];
        for language in ["zh-TW", "en"] {
            let mut names = sorted.clone();
            names.reverse();
            sort_in(language, &mut names);
            if language == "zh-TW" {
                assert_eq!(names, sorted);
            } else {
                assert_eq!(names[..4], sorted[..4]);
            }
        }
    }
}
