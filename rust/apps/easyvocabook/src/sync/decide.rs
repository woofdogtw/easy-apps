//! What has to be done with both sides. How books are compared is up to `vocab::merge`.

use crate::vocab::merge::{self, Decision, Side, Stamp};
use serde::{Deserialize, Serialize};

/// The times of both sides when they were last the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Synced {
    pub last_modify: i64,
    pub words_modify: i64,
}

/// What only the user can decide. Nothing has been changed when it is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// The words of both sides have changed. The newer ones will replace the others.
    Conflict { local: Stamp, remote: Stamp },
    /// Only the local words have changed, but they are older: probably an old backup was restored.
    /// Or all of them are gone: probably the file was made again.
    Restored { local: Stamp, remote: Stamp },
    /// This program will not be able to open the remote file.
    NewerFormat {
        remote: Stamp,
        /// The local file has changes that the remote one does not have.
        local_changed: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Nothing,
    /// There is nothing to download, and nothing that is worth an upload.
    Missing,
    /// There is no remote file yet.
    Create,
    /// Takes the words of that side, and the answers of both.
    Merge(Side),
    /// Two different books have the same file name.
    OtherLanguage,
    Ask(Question),
}

/// `supported` is the newest version that this program can open.
pub fn decide(
    local: Stamp,
    remote: Option<Stamp>,
    synced: Option<Synced>,
    supported: i64,
) -> Action {
    let Some(remote) = remote else {
        // The user expects to get a file, so the name or the folder is probably wrong. An empty
        // file there would only hide that.
        return if local.is_blank() {
            Action::Missing
        } else {
            Action::Create
        };
    };
    if remote.version > supported {
        let is_known = synced.is_some_and(|s| s.last_modify == local.last_modify);
        return Action::Ask(Question::NewerFormat {
            remote,
            local_changed: !is_known && !local.is_blank(),
        });
    }
    if local.language != remote.language {
        return Action::OtherLanguage;
    }
    match merge::decide(local, remote, synced.map(|s| s.words_modify)) {
        Decision::Nothing => Action::Nothing,
        Decision::Practice => Action::Merge(Side::Local),
        Decision::Words(side) => Action::Merge(side),
        Decision::AskNewer => Action::Ask(Question::Conflict { local, remote }),
        Decision::AskRestored => Action::Ask(Question::Restored { local, remote }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vocab::Language;

    const fn stamp(last_modify: i64) -> Stamp {
        Stamp {
            version: 1,
            language: Language::English,
            last_modify,
            words_modify: last_modify,
            count: Some(1),
        }
    }

    const BLANK: Stamp = Stamp {
        count: Some(0),
        ..stamp(0)
    };

    fn synced(time: i64) -> Option<Synced> {
        Some(Synced {
            last_modify: time,
            words_modify: time,
        })
    }

    #[test]
    fn merges_when_there_is_something_new() {
        assert_eq!(decide(stamp(5), None, None, 1), Action::Create);
        assert_eq!(decide(BLANK, None, synced(5), 1), Action::Missing);
        assert_eq!(decide(stamp(5), Some(stamp(5)), None, 1), Action::Nothing);
        assert_eq!(
            decide(BLANK, Some(stamp(5)), None, 1),
            Action::Merge(Side::Remote)
        );
        let (new, old) = (stamp(7), stamp(5));
        assert_eq!(
            decide(new, Some(old), synced(5), 1),
            Action::Merge(Side::Local)
        );
        assert_eq!(
            decide(old, Some(new), synced(5), 1),
            Action::Merge(Side::Remote)
        );
        // Only practice is new.
        let practiced = Stamp {
            last_modify: 9,
            ..old
        };
        assert_eq!(
            decide(old, Some(practiced), None, 1),
            Action::Merge(Side::Local)
        );
        let conflict = Question::Conflict {
            local: new,
            remote: old,
        };
        assert_eq!(decide(new, Some(old), None, 1), Action::Ask(conflict));
        let restored = Question::Restored {
            local: old,
            remote: new,
        };
        assert_eq!(decide(old, Some(new), synced(7), 1), Action::Ask(restored));
    }

    #[test]
    fn never_mixes_languages() {
        let other = Stamp {
            language: Language::Japanese,
            ..stamp(7)
        };
        for local in [stamp(5), stamp(7), BLANK] {
            assert_eq!(
                decide(local, Some(other), synced(5), 1),
                Action::OtherLanguage
            );
        }
    }

    #[test]
    fn asks_before_taking_a_newer_format() {
        let remote = Stamp {
            version: 2,
            count: None,
            ..stamp(5)
        };
        for (local, synced, local_changed) in [
            (stamp(5), None, true),
            (stamp(5), synced(5), false),
            (stamp(5), synced(4), true),
            (BLANK, None, false),
        ] {
            let question = Question::NewerFormat {
                remote,
                local_changed,
            };
            assert_eq!(
                decide(local, Some(remote), synced, 1),
                Action::Ask(question)
            );
        }
    }
}
