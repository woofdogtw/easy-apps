//! EasyVocaBook for Windows and Linux. See `doc/easyvocabook/rust-spec.md`.

rust_i18n::i18n!("locales", fallback = "en");

pub mod settings;
pub mod store;
pub mod sync;
pub mod ui;
pub mod vocab;
