//! What synchronization has to know about vocabulary books.

use super::text;
use crate::{
    sync::Format,
    vocab::{db, files, merge},
};

pub const FORMAT: Format = Format {
    version: db::VERSION,
    inspect: |path| merge::inspect(path).map_err(|e| text::error(&e)),
    copy: |from, to| files::copy(from, to, true).map_err(|e| text::error(&e)),
    merge: |local, remote, out, words, renew| {
        merge::merge(local, remote, out, words, renew).map_err(|e| text::error(&e))
    },
};
