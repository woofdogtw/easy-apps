//! Texts in the current language.

use crate::{
    sync,
    vocab::{
        Date, Error, Language, Transitivity, VerbGroup, Word,
        files::NameError,
        list::{Band, Class, Group, SortBy},
    },
};
use jiff::{Timestamp, tz::TimeZone};
use rusqlite::ErrorCode;
use rust_i18n::t;

/// The title of a page. It is put into words whenever it is drawn, so it follows the language.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Title {
    /// The page has none of its own.
    #[default]
    None,
    /// The words of the search with this number.
    Found(usize),
    /// The words with this tag.
    Tag(String),
    /// The words that the statistics find the hardest.
    Weakest,
    /// A practice of these words.
    Practice(Box<Title>),
}

impl Title {
    pub fn text(&self) -> String {
        match self {
            Self::None => String::new(),
            Self::Found(number) => t!("title.found", number = number).into_owned(),
            Self::Tag(tag) => t!("title.tag", tag = tag).into_owned(),
            Self::Weakest => t!("stats.weakest").into_owned(),
            Self::Practice(words) => t!("title.practice", title = words.text()).into_owned(),
        }
    }
}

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

pub fn language_name(language: Language) -> String {
    text("language", language.key())
}

/// A part of speech. Empty when it is not known.
pub fn class(language: Language, class: &str) -> String {
    if class.is_empty() {
        return t!("class.none").into_owned();
    }
    match (language, class) {
        // Japanese grammar has another name for it.
        (Language::Japanese, "conjunction") => t!("class.connective").into_owned(),
        _ if language.classes().contains(&class) => text("class", class),
        _ => class.to_owned(),
    }
}

/// The part of speech, or the type of a Japanese verb.
pub fn class_of(word: &Word, language: Language) -> String {
    group(&Group::Class(Class::of(word, language)), language)
}

/// The same for places that have only a little room.
pub fn badge(word: &Word, language: Language) -> String {
    match Class::of(word, language) {
        Class::Verb(t) => text("transitivity_short", t.key()),
        Class::Other(class) if language.classes().contains(&&*class) => {
            text(&format!("short_{}", language.key()), &class)
        }
        Class::Other(class) => class,
    }
}

pub fn transitivity(transitivity: Transitivity) -> String {
    text("transitivity", transitivity.key())
}

pub fn verb_group(group: VerbGroup) -> String {
    text("verb_group", group.key())
}

/// The name of a form. Those that the user has added have their own.
pub fn form(label: &str) -> String {
    match is_form(label) {
        true => text("form", label),
        false => label.to_owned(),
    }
}

fn is_form(label: &str) -> bool {
    forms().any(|f| f == label)
}

fn forms() -> impl Iterator<Item = &'static str> {
    let of = |l: Language| l.classes().iter().flat_map(move |c| l.forms(c));
    Language::ALL.into_iter().flat_map(of).copied()
}

/// The opposite of `form`: what to store for a name that the user has entered.
pub fn form_label(name: &str) -> String {
    let name = name.trim();
    let known = forms().find(|f| text("form", f) == name);
    known.unwrap_or(name).to_owned()
}

/// Any key that is stored in a file, or a name given by the user.
pub fn term(language: Language, key: &str) -> String {
    let type_ = Transitivity::from_key(key).map(transitivity);
    let group = || VerbGroup::from_key(key).map(verb_group);
    let known = type_.or_else(group);
    known.unwrap_or_else(|| match is_form(key) {
        true => form(key),
        false => class(language, key),
    })
}

pub fn sort(by: SortBy) -> String {
    match by {
        SortBy::Word => t!("sort.word"),
        SortBy::Class => t!("sort.class"),
        SortBy::Skill => t!("sort.skill"),
        SortBy::Created => t!("sort.created"),
    }
    .into_owned()
}

/// The header of a part of the list.
pub fn group(group: &Group, language: Language) -> String {
    match group {
        Group::Initial(initial) => initial.map_or("#".into(), String::from),
        Group::Class(Class::Verb(t)) => transitivity(*t),
        Group::Class(Class::Other(c)) => class(language, c),
        Group::Band(band) => match band {
            Band::New => t!("band.new"),
            Band::Weak => t!("band.weak"),
            Band::Known => t!("band.known"),
            Band::Firm => t!("band.firm"),
        }
        .into_owned(),
        Group::Month(year_month) => month(*year_month),
    }
}

/// How well something is known.
pub fn percent(skill: Option<f64>) -> String {
    // Half a percent is rounded up, in spite of the errors of adding fractions.
    skill.map_or("\u{2014}".into(), |s| {
        format!("{}%", (s * 100. + 1e-7).round())
    })
}

/// Several meanings in one line.
pub fn meanings(meanings: &[String]) -> String {
    meanings.join(&t!("book.and"))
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
        Error::Cancelled => t!("error.cancelled"),
        Error::NotFound => t!("error.not_found"),
        Error::OtherLanguage => t!("error.other_language"),
        Error::BadPath => t!("error.bad_path"),
        Error::BadWord(id) => t!("error.bad_word", id = id),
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
        Error::RemoteInvalid => t!("sync_error.remote_invalid"),
        Error::LocalInvalid => t!("sync_error.local_invalid"),
        Error::Incompatible => t!("sync_error.other_language"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_numbers() {
        assert_eq!(
            [7, 120, 1000, 1234567].map(count),
            ["7", "120", "1,000", "1,234,567"]
        );
        assert_eq!(percent(Some(0.645)), "65%");
        assert_eq!(percent(None), "\u{2014}");
    }

    #[test]
    fn names_of_forms_are_stored_as_keys() {
        for form in forms() {
            assert_eq!(form_label(&super::form(form)), form);
        }
        assert_eq!(form_label(" polite "), "polite");
        assert_eq!(super::form("polite"), "polite");
    }

    #[test]
    fn everything_in_a_file_has_a_name() {
        for language in Language::ALL {
            let classes = language.classes().iter();
            let short = |c: &&str| text(&format!("short_{}", language.key()), c);
            for name in classes.flat_map(|c| [class(language, c), short(c)]) {
                assert!(!name.contains('.') || name.ends_with('.'), "{name}");
            }
        }
        for key in ["te_form", "transitive", "ichidan"] {
            assert_ne!(term(Language::Japanese, key), key);
        }
    }
}
