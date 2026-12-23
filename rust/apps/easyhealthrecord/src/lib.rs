//! Easy Health Record for Windows and Linux. See `doc/easyhealthrecord/rust-spec.md`.

pub mod health;
pub mod settings;
pub mod sync;
pub use easy_sync::store;
pub mod ui;

rust_i18n::i18n!("locales", fallback = "en");
