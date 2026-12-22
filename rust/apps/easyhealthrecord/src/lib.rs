//! Easy Health Record for Windows and Linux. See `doc/easyhealthrecord/rust-spec.md`.

pub mod health;
pub mod settings;
pub mod store;
pub mod sync;
pub mod ui;

rust_i18n::i18n!("locales", fallback = "en");
