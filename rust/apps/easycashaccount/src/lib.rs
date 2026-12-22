//! Easy Cash Account for Windows and Linux. See `doc/easycashaccount/rust-spec.md`.

pub mod ledger;
pub mod settings;
pub mod store;
pub mod sync;
pub mod ui;

rust_i18n::i18n!("locales", fallback = "en");
