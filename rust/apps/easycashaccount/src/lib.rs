//! Easy Cash Account for Windows and Linux. See `doc/easycashaccount/rust-spec.md`.

pub mod ledger;
pub mod settings;
pub mod sync;
pub use easy_sync::store;
pub mod ui;

rust_i18n::i18n!("locales", fallback = "en");
