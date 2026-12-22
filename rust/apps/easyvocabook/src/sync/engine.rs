//! The steps of a synchronization.

use super::{
    Error, Identity, Merged, Question, Result, Side, Stamp,
    decide::{Action, Synced, decide},
    remote::Remote,
    state::State,
    task::{Answer, Message, Talk, Task},
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

/// How often an upload is tried when the server has not stored it correctly.
const ATTEMPTS: usize = 3;
/// The step that cannot be cancelled must not take forever.
const REPLACE_TIMEOUT: Duration = Duration::from_secs(60);
/// Of the folders for temporary files.
const PREFIX: &str = "sync-";
const LEFTOVER_AGE: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Connect,
    Compare,
    Upload,
    Verify,
    /// Replaces the file on either side. It cannot be cancelled any more.
    Replace,
}

impl Step {
    pub fn percent(self) -> u8 {
        match self {
            Self::Connect => 0,
            Self::Compare => 20,
            Self::Upload => 45,
            Self::Verify => 70,
            Self::Replace => 90,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Same,
    /// There was no remote file before.
    Created,
    /// The remote file had a newer format, and has replaced the local one.
    Replaced,
    Merged {
        /// The words of this side have replaced the others, if they were different.
        words: Option<Side>,
        merged: Merged,
    },
}

pub struct Engine<'a, R> {
    task: &'a Task,
    remote: &'a mut R,
    talk: Talk,
}

/// Where the files of one synchronization are kept until it is done.
struct Files {
    folder: tempfile::TempDir,
    /// The local file when it was copied.
    local: Stamp,
}

impl Files {
    fn local(&self) -> PathBuf {
        self.folder.path().join("local.db")
    }

    fn remote(&self) -> PathBuf {
        self.folder.path().join("remote.db")
    }

    fn merged(&self) -> PathBuf {
        self.folder.path().join("merged.db")
    }
}

impl<'a, R: Remote> Engine<'a, R> {
    pub fn new(task: &'a Task, remote: &'a mut R, talk: Talk) -> Self {
        Self { task, remote, talk }
    }

    pub async fn run(mut self) -> Result<Outcome> {
        self.talk.step(Step::Connect).await;
        self.connect().await?;

        self.talk.step(Step::Compare).await;
        let files = self.copy_local()?;
        let remote = self.download(&files).await?;
        let location = self.task.config.location(&self.task.name);
        let synced = State::load(&self.task.state).synced.get(&location).copied();
        let action = decide(files.local, remote, synced, self.task.format.version);
        match action {
            Action::Nothing => {
                self.remember(files.local.last_modify, files.local.words_modify);
                Ok(Outcome::Same)
            }
            Action::Missing => Err(Error::Missing(self.task.name.clone())),
            Action::OtherLanguage => Err(Error::OtherLanguage),
            Action::Create => {
                self.upload(&files.local()).await?;
                self.remember(files.local.last_modify, files.local.words_modify);
                Ok(Outcome::Created)
            }
            Action::Merge(side) => {
                let remote = remote.ok_or(Error::RemoteInvalid)?;
                self.merge(&files, remote, side, None).await
            }
            Action::Ask(question) => self.ask(&files, question).await,
        }
    }

    async fn ask(&mut self, files: &Files, question: Question) -> Result<Outcome> {
        let answer = self.talk.ask(Message::Ask(question)).await;
        let (remote, side) = match (question, answer) {
            (Question::Conflict { local, remote }, Answer::Yes) => {
                let is_newer = local.words_modify > remote.words_modify;
                (remote, if is_newer { Side::Local } else { Side::Remote })
            }
            (Question::Restored { remote, .. }, Answer::KeepLocal) => (remote, Side::Local),
            (Question::Restored { remote, .. }, Answer::KeepRemote) => (remote, Side::Remote),
            (Question::NewerFormat { remote, .. }, Answer::Yes) => {
                self.replace_local(files, &files.remote(), true).await?;
                self.remember(remote.last_modify, remote.words_modify);
                return Ok(Outcome::Replaced);
            }
            _ => return Err(Error::Stopped(question)),
        };
        // The server may have closed the connection while the user was thinking.
        self.connect().await?;
        self.merge(files, remote, side, Some(question)).await
    }

    /// Takes the words of one side and the answers of both, and gives the result to each side that
    /// does not have it yet.
    async fn merge(
        &mut self,
        files: &Files,
        remote: Stamp,
        side: Side,
        question: Option<Question>,
    ) -> Result<Outcome> {
        // Other devices only compare the times. They would bring back the remote words.
        let renew = matches!(question, Some(Question::Restored { .. })) && side == Side::Local;
        let out = files.merged();
        let merge = self.task.format.merge;
        let merged =
            merge(&files.local(), &files.remote(), &out, side, renew).map_err(Error::Local)?;
        let has_words = |stamp: Option<Stamp>| {
            stamp.is_some_and(|s| s.words_modify == merged.words_modify && s.count.is_some())
        };
        if !has_words(self.inspect(&out)?) {
            return Err(Error::Local("merge".into()));
        }
        let words = (files.local.words_modify != remote.words_modify).then_some(side);
        // Answers only get more, so there is nothing to back up when the words stay.
        if !merged.same_as_remote {
            // Without a question, the remote words are what this side had before.
            if question.is_some() && side == Side::Local {
                self.back_up(&files.remote())?;
            }
            self.upload(&out).await?;
        }
        if merged.same_as_local {
            self.remember(merged.last_modify, merged.words_modify);
        } else {
            let is_losing = words == Some(Side::Remote);
            self.replace_local(files, &out, is_losing).await?;
            self.remember(merged.last_modify, merged.words_modify);
        }
        Ok(Outcome::Merged { words, merged })
    }

    async fn connect(&mut self) -> Result<()> {
        loop {
            let identity = match self.remote.connect().await {
                Err(Error::Untrusted(identity)) => identity,
                other => return other,
            };
            if self.talk.ask(Message::Trust(identity.clone())).await != Answer::Yes {
                return Err(Error::Untrusted(identity));
            }
            self.trust(identity);
        }
    }

    fn trust(&mut self, identity: Identity) {
        let Identity {
            server,
            fingerprint,
            ..
        } = identity;
        self.remote.trust(&fingerprint);
        // If this fails, the user is asked again next time.
        let _ = State::update(&self.task.state, |state| {
            state.trusted.insert(server, fingerprint);
        });
    }

    /// The copy is what gets compared and uploaded, whatever happens to the file meanwhile.
    fn copy_local(&self) -> Result<Files> {
        fs::create_dir_all(&self.task.temp).map_err(Error::local)?;
        remove_leftovers(&self.task.temp);
        let folder = tempfile::Builder::new()
            .prefix(PREFIX)
            .tempdir_in(&self.task.temp)
            .map_err(Error::local)?;
        let copy = folder.path().join("local.db");
        (self.task.format.copy)(&self.task.file, &copy).map_err(Error::Local)?;
        let local = self.inspect(&copy)?.ok_or(Error::LocalInvalid)?;
        if local.version > self.task.format.version {
            return Err(Error::LocalInvalid);
        }
        Ok(Files { folder, local })
    }

    fn inspect(&self, path: &Path) -> Result<Option<Stamp>> {
        (self.task.format.inspect)(path).map_err(Error::Local)
    }

    async fn download(&mut self, files: &Files) -> Result<Option<Stamp>> {
        let Some(content) = self.remote.download(&self.task.name).await? else {
            return Ok(None);
        };
        fs::write(files.remote(), content).map_err(Error::local)?;
        match (self.task.format.inspect)(&files.remote()) {
            Ok(Some(stamp)) => Ok(Some(stamp)),
            // A damaged file must not be replaced without anybody noticing.
            Ok(None) | Err(_) => Err(Error::RemoteInvalid),
        }
    }

    /// Sends the file under a temporary name, and gives it its real name when it has arrived
    /// undamaged. So there is a complete file on the server at any time.
    async fn upload(&mut self, file: &Path) -> Result<()> {
        let name = &self.task.name;
        let temp = format!(".{name}");
        let content = fs::read(file).map_err(Error::local)?;
        let mut attempts = 0;
        loop {
            self.talk.step(Step::Upload).await;
            self.remote.remove(&temp).await?;
            self.remote.upload(&temp, &content).await?;
            self.talk.step(Step::Verify).await;
            if self.remote.download(&temp).await?.as_ref() == Some(&content) {
                break;
            }
            attempts += 1;
            if attempts == ATTEMPTS {
                let _ = self.remote.remove(&temp).await;
                return Err(Error::Damaged);
            }
        }
        self.talk.step(Step::Replace).await;
        let replaced = self.remote.replace(&temp, name);
        match tokio::time::timeout(REPLACE_TIMEOUT, replaced).await {
            Ok(result) => result,
            Err(_) => Err(Error::Network("timeout".into())),
        }
    }

    async fn replace_local(&mut self, files: &Files, new: &Path, backup: bool) -> Result<()> {
        self.talk.step(Step::Replace).await;
        // After an upload, the next synchronization finds the answers of both sides again.
        if !self.is_unchanged(files) {
            return Err(Error::LocalChanged);
        }
        if backup {
            self.back_up(&files.local())?;
        }
        (self.task.format.copy)(new, &self.task.file).map_err(Error::Local)
    }

    fn is_unchanged(&self, files: &Files) -> bool {
        matches!(self.inspect(&self.task.file), Ok(Some(now)) if now == files.local)
    }

    /// Keeps the last replaced version of each file.
    fn back_up(&self, file: &Path) -> Result<()> {
        let folder = &self.task.backups;
        fs::create_dir_all(folder).map_err(Error::local)?;
        (self.task.format.copy)(file, &folder.join(&self.task.name)).map_err(Error::Local)
    }

    fn remember(&self, last_modify: i64, words_modify: i64) {
        let location = self.task.config.location(&self.task.name);
        // If this fails, the next synchronization asks more than necessary, but loses nothing.
        let _ = State::update(&self.task.state, |state| {
            let synced = Synced {
                last_modify,
                words_modify,
            };
            state.synced.insert(location, synced);
        });
    }
}

/// Removes what is left when the program was killed. Newer files may belong to another window.
fn remove_leftovers(temp: &Path) {
    let is_old = |entry: &fs::DirEntry| {
        let time = entry.metadata().and_then(|m| m.modified());
        time.is_ok_and(|t| t.elapsed().is_ok_and(|age| age > LEFTOVER_AGE))
    };
    for entry in fs::read_dir(temp).into_iter().flatten().flatten() {
        if is_old(&entry) && entry.file_name().to_string_lossy().starts_with(PREFIX) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
