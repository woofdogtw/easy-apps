//! What synchronization has to know about ledger files.

use super::text;
use crate::{
    ledger::{Access, Cancel, Error, db, files},
    sync::{Format, Stamp},
};
use std::path::Path;

pub const FORMAT: Format = Format {
    version: db::VERSION,
    inspect: |path| inspect(path).map_err(|e| text::error(&e)),
    copy: |from, to| files::copy(from, to, true).map_err(|e| text::error(&e)),
    stamp: |path, time| db::stamp(path, time).map_err(|e| text::error(&e)),
};

fn inspect(path: &Path) -> Result<Option<Stamp>, Error> {
    let Some(info) = db::probe(path)? else {
        return Ok(None);
    };
    let count = match info.access() {
        Access::TooNew => None,
        // Reading everything also proves that the file is not damaged.
        _ => Some(
            db::Database::open(path)?
                .transactions(&Cancel::default(), |_| {})?
                .len() as u64,
        ),
    };
    Ok(Some(Stamp {
        version: info.version,
        last_modify: info.last_modify,
        count,
    }))
}
