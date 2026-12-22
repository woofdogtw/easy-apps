//! Merging the two sides of a synchronization, see chapter 10 of `doc/easyvocabook/rust-spec.md`.
//!
//! The words come from one side as a whole. The answers of both sides are kept.

use super::{
    Access, Cancel, Error, Info, Language, Result,
    db::{self, Database},
};
use rusqlite::params;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Local,
    Remote,
}

/// What has to be known about a book to compare it with the one on the other side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub version: i64,
    pub language: Language,
    pub last_modify: i64,
    pub words_modify: i64,
    /// The number of words, unless the format is too new to read them.
    pub count: Option<u64>,
}

impl Stamp {
    /// A new book that has never been changed. Nothing is lost when it is replaced.
    pub fn is_blank(self) -> bool {
        self.last_modify == 0 && self.count == Some(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Both sides are the same.
    Nothing,
    /// Only the answers may be different.
    Practice,
    Words(Side),
    /// The words of both sides have changed. The newer ones will replace the others.
    AskNewer,
    /// Only the local words have changed, but they are older: probably an old backup was restored.
    /// Or all of them are gone: probably the book was made again.
    AskRestored,
}

/// `synced` is `words_modify` when both sides were the same, if that is known.
pub fn decide(local: Stamp, remote: Stamp, synced: Option<i64>) -> Decision {
    if local.last_modify == remote.last_modify {
        return Decision::Nothing;
    }
    if local.words_modify == remote.words_modify {
        return Decision::Practice;
    }
    if local.is_blank() {
        return Decision::Words(Side::Remote);
    }
    if remote.is_blank() {
        return Decision::Words(Side::Local);
    }
    let is_emptied = local.count == Some(0) && remote.count != Some(0);
    let changed = |stamp: Stamp| synced != Some(stamp.words_modify);
    match (changed(local), changed(remote)) {
        (false, _) => Decision::Words(Side::Remote),
        (true, false) if local.words_modify > remote.words_modify && !is_emptied => {
            Decision::Words(Side::Local)
        }
        (true, false) => Decision::AskRestored,
        (true, true) => Decision::AskNewer,
    }
}

/// How the merged book differs from both sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Merged {
    /// Whether that side already has the merged content.
    pub same_as_local: bool,
    pub same_as_remote: bool,
    pub last_modify: i64,
    pub words_modify: i64,
    /// Questions that only the local side had, and so on.
    pub from_local: usize,
    pub from_remote: usize,
}

/// Writes the merged book to `out`, which must not exist. If it is the same as one side, it is a
/// copy of that file, with its times.
///
/// `renew` makes the words count as changed now. That is needed when older words win, or other
/// devices would not notice. No other code may modify the files meanwhile.
pub fn merge(local: &Path, remote: &Path, out: &Path, words: Side, renew: bool) -> Result<Merged> {
    let (local_info, remote_info) = (info(local)?, info(remote)?);
    if local_info.language != remote_info.language {
        return Err(Error::OtherLanguage);
    }
    let (from, from_info) = match words {
        Side::Local => (local, &local_info),
        Side::Remote => (remote, &remote_info),
    };
    super::files::copy(from, out, false)?;
    let clear = local_info.practice_clear.max(remote_info.practice_clear);
    let mut conn = db::connect(out)?;
    for (path, name) in [(local, "local"), (remote, "remote")] {
        let path = path.to_str().ok_or(Error::BadPath)?;
        conn.execute(&format!("ATTACH ? AS {name}"), [path])?;
    }
    let tx = conn.transaction()?;
    for side in ["local", "remote"] {
        let sql = format!(
            "INSERT OR IGNORE INTO main.practice SELECT * FROM {side}.practice
                WHERE time > ? AND word_id IN (SELECT id FROM main.words)"
        );
        tx.execute(&sql, [clear.0])?;
    }
    tx.execute("DELETE FROM main.practice WHERE time <= ?", [clear.0])?;
    let is_same = |side: &str, info: &Info| {
        let sql = format!(
            "SELECT NOT EXISTS(SELECT * FROM main.practice EXCEPT SELECT * FROM {side}.practice)
                AND NOT EXISTS(SELECT * FROM {side}.practice EXCEPT SELECT * FROM main.practice)"
        );
        let has_same_log: bool = tx.query_row(&sql, [], |r| r.get(0))?;
        let has_same_words = !renew && info.words_modify == from_info.words_modify;
        Ok::<_, Error>(has_same_words && has_same_log && info.practice_clear == clear)
    };
    // What one side has got from the other.
    let missing = |side: &str| {
        let sql = format!(
            "SELECT COUNT(*) FROM (SELECT word_id, time FROM main.practice
                EXCEPT SELECT word_id, time FROM {side}.practice)"
        );
        let count = tx.query_row(&sql, [], |r| r.get::<_, i64>(0))?;
        Ok::<_, Error>(usize::try_from(count).unwrap_or_default())
    };
    let mut merged = Merged {
        same_as_local: is_same("local", &local_info)?,
        same_as_remote: is_same("remote", &remote_info)?,
        last_modify: local_info.last_modify.max(remote_info.last_modify) + 1,
        words_modify: from_info.words_modify,
        from_local: missing("remote")?,
        from_remote: missing("local")?,
    };
    let unchanged = match (merged.same_as_remote, merged.same_as_local) {
        (true, _) => Some((remote, &remote_info)),
        (false, true) => Some((local, &local_info)),
        _ => None,
    };
    if let Some((path, info)) = unchanged {
        merged.last_modify = info.last_modify;
        drop(tx);
        drop(conn);
        super::files::copy(path, out, true)?;
        return Ok(merged);
    }
    merged.last_modify = merged.last_modify.max(db::now());
    if renew {
        merged.words_modify = merged.last_modify;
    }
    tx.execute(
        "UPDATE main.db_info SET last_modify = ?, words_modify = ?, practice_clear = ?",
        params![merged.last_modify, merged.words_modify, clear.0],
    )?;
    tx.commit()?;
    Ok(merged)
}

fn info(path: &Path) -> Result<Info> {
    Ok(Database::open(path)?.info().clone())
}

/// `None` when the file is not a book. Reading everything also proves that it is not damaged.
pub fn inspect(path: &Path) -> Result<Option<Stamp>> {
    let Some(info) = db::probe(path)? else {
        return Ok(None);
    };
    let count = match info.access() {
        Access::TooNew => None,
        Access::ReadWrite => {
            let words = Database::open(path)?.words(&Cancel::default(), |_| ())?;
            Some(words.len() as u64)
        }
    };
    Ok(Some(Stamp {
        version: info.version,
        language: info.language,
        last_modify: info.last_modify,
        words_modify: info.words_modify,
        count,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::*;

    const fn stamp(last_modify: i64, words_modify: i64) -> Stamp {
        Stamp {
            version: 1,
            language: Language::Japanese,
            last_modify,
            words_modify,
            count: Some(1),
        }
    }

    const EMPTY: Stamp = Stamp {
        count: Some(0),
        ..stamp(0, 0)
    };

    /// The rows of the table in section 10.1.
    #[test]
    fn decides_which_words_to_keep() {
        for synced in [None, Some(5), Some(9)] {
            assert_eq!(decide(stamp(9, 5), stamp(9, 5), synced), Nothing);
            assert_eq!(decide(stamp(8, 5), stamp(9, 5), synced), Practice);
            assert_eq!(decide(EMPTY, stamp(9, 5), synced), Words(Side::Remote));
            assert_eq!(decide(stamp(9, 5), EMPTY, synced), Words(Side::Local));
        }
        // Practice on the other side does not matter.
        assert_eq!(
            decide(stamp(7, 7), stamp(9, 5), Some(5)),
            Words(Side::Local)
        );
        assert_eq!(
            decide(stamp(9, 5), stamp(7, 7), Some(5)),
            Words(Side::Remote)
        );
        // Somebody has put an older file on the server.
        assert_eq!(
            decide(stamp(5, 5), stamp(3, 3), Some(5)),
            Words(Side::Remote)
        );
        assert_eq!(decide(stamp(3, 3), stamp(5, 5), Some(5)), AskRestored);
        let emptied = Stamp {
            count: Some(0),
            ..stamp(9, 9)
        };
        assert_eq!(decide(emptied, stamp(5, 5), Some(5)), AskRestored);
        assert_eq!(decide(stamp(7, 7), stamp(6, 6), Some(5)), AskNewer);
        assert_eq!(decide(stamp(6, 6), stamp(7, 7), None), AskNewer);
        // Not blank: the words have been deleted.
        assert_eq!(decide(emptied, stamp(7, 7), None), AskNewer);
    }
}
