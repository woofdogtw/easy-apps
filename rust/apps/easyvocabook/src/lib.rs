//! EasyVocaBook for Windows and Linux. See `doc/easyvocabook/rust-spec.md`.

rust_i18n::i18n!("locales", fallback = "en");

pub mod settings;
pub mod sync;
pub use easy_sync::store;
pub mod ui;
pub mod vocab;
