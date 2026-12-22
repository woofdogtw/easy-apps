//! Which side has to be copied to the other.

/// What has to be known about a file to compare it with the one on the other side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub version: i64,
    /// Unix time of the last change.
    pub last_modify: i64,
    /// The number of entries, unless the format is too new to read them.
    pub count: Option<u64>,
}

impl Stamp {
    /// A new file that has never been changed. Nothing is lost when it is replaced.
    fn is_blank(self) -> bool {
        self.last_modify == 0 && self.count == Some(0)
    }
}

/// What only the user can decide. Nothing has been changed when it is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// Both sides have changed. The newer one will replace the other.
    Conflict { local: Stamp, remote: Stamp },
    /// Only the local file has changed, but it is older: probably an old backup was restored. Or
    /// it has lost all entries: probably it was made again.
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
    Upload,
    Download,
    Ask(Question),
}

/// `synced` is the time of the last change when both sides were the same, if that is known.
/// `supported` is the newest version that this program can open.
pub fn decide(local: Stamp, remote: Option<Stamp>, synced: Option<i64>, supported: i64) -> Action {
    let Some(remote) = remote else {
        // The user expects to get a file, so the name or the folder is probably wrong. An empty
        // file there would only hide that.
        return if local.is_blank() {
            Action::Missing
        } else {
            Action::Upload
        };
    };
    if remote.version > supported {
        return Action::Ask(Question::NewerFormat {
            remote,
            local_changed: synced != Some(local.last_modify) && !local.is_blank(),
        });
    }
    if local.last_modify == remote.last_modify {
        return Action::Nothing;
    }
    if local.is_blank() {
        return Action::Download;
    }
    if remote.is_blank() {
        return Action::Upload;
    }
    let is_emptied = local.count == Some(0) && remote.count != Some(0);
    let changed = |stamp: Stamp| synced != Some(stamp.last_modify);
    match (changed(local), changed(remote)) {
        (false, _) => Action::Download,
        (true, false) if local.last_modify > remote.last_modify && !is_emptied => Action::Upload,
        (true, false) => Action::Ask(Question::Restored { local, remote }),
        (true, true) => Action::Ask(Question::Conflict { local, remote }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn stamp(last_modify: i64) -> Stamp {
        Stamp {
            version: 2,
            last_modify,
            count: Some(1),
        }
    }

    fn check(local: i64, remote: Option<i64>, synced: Option<i64>) -> Action {
        decide(stamp(local), remote.map(stamp), synced, 2)
    }

    #[test]
    fn copies_the_side_that_has_changed() {
        assert_eq!(check(5, None, None), Action::Upload);
        assert_eq!(check(5, None, Some(5)), Action::Upload);
        assert_eq!(check(5, Some(5), None), Action::Nothing);
        assert_eq!(check(5, Some(5), Some(3)), Action::Nothing);
        assert_eq!(check(7, Some(5), Some(5)), Action::Upload);
        assert_eq!(check(5, Some(7), Some(5)), Action::Download);
        // Somebody has put an older file on the server.
        assert_eq!(check(5, Some(3), Some(5)), Action::Download);
    }

    #[test]
    fn asks_when_changes_would_be_lost() {
        let conflict = |local, remote| {
            Action::Ask(Question::Conflict {
                local: stamp(local),
                remote: stamp(remote),
            })
        };
        assert_eq!(check(7, Some(6), Some(5)), conflict(7, 6));
        assert_eq!(check(6, Some(7), Some(5)), conflict(6, 7));
        assert_eq!(check(6, Some(7), None), conflict(6, 7));
        assert_eq!(check(0, Some(7), None), conflict(0, 7));
        let restored = Question::Restored {
            local: stamp(3),
            remote: stamp(5),
        };
        assert_eq!(check(3, Some(5), Some(5)), Action::Ask(restored));
    }

    #[test]
    fn asks_before_taking_a_newer_format() {
        for (synced, local_changed) in [(None, true), (Some(5), false), (Some(4), true)] {
            let remote = Stamp {
                version: 3,
                ..stamp(5)
            };
            let question = Question::NewerFormat {
                remote,
                local_changed,
            };
            let action = decide(stamp(5), Some(remote), synced, 2);
            assert_eq!(action, Action::Ask(question));
        }
    }

    #[test]
    fn replaces_blank_files_without_asking() {
        let blank = Stamp {
            count: Some(0),
            ..stamp(0)
        };
        // The times when they were last the same: never, with this remote file, and another one.
        for synced in [None, Some(5), Some(3), Some(0)] {
            assert_eq!(decide(blank, Some(stamp(5)), synced, 2), Action::Download);
            assert_eq!(decide(stamp(5), Some(blank), synced, 2), Action::Upload);
        }
        assert_eq!(decide(blank, Some(blank), None, 2), Action::Nothing);
        for synced in [None, Some(0), Some(5)] {
            assert_eq!(decide(blank, None, synced, 2), Action::Missing);
        }
        // All transactions may have been deleted on purpose, and old files may have no time.
        let emptied = Stamp {
            count: Some(0),
            ..stamp(4)
        };
        for local in [emptied, stamp(0)] {
            assert_eq!(decide(local, None, None, 2), Action::Upload);
            let action = decide(local, Some(stamp(5)), Some(5), 2);
            assert!(matches!(action, Action::Ask(Question::Restored { .. })));
        }
        // Newer than the remote file, but that must not replace everything with nothing.
        let emptied = Stamp {
            count: Some(0),
            ..stamp(9)
        };
        let action = decide(emptied, Some(stamp(5)), Some(5), 2);
        assert!(matches!(action, Action::Ask(Question::Restored { .. })));
        let newer = Stamp {
            version: 3,
            ..stamp(5)
        };
        let question = Question::NewerFormat {
            remote: newer,
            local_changed: false,
        };
        assert_eq!(decide(blank, Some(newer), None, 2), Action::Ask(question));
    }
}
