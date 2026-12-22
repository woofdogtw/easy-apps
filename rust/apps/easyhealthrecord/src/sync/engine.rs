//! The steps of a synchronization.

use super::{
    Error, Identity, Question, Result, Stamp,
    decide::{Action, decide},
    remote::Remote,
    state::State,
    task::{Answer, Message, Talk, Task},
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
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
    /// The remote file has been replaced.
    Uploaded,
    /// The old local file has been backed up.
    Downloaded,
}

pub struct Engine<'a, R> {
    task: &'a Task,
    remote: &'a mut R,
    talk: Talk,
}

/// Where the files of one synchronization are kept until it is done.
struct Files {
    folder: tempfile::TempDir,
    /// The time of the last change of the local file when it was copied.
    local: Stamp,
}

impl Files {
    fn local(&self) -> PathBuf {
        self.folder.path().join("local.db")
    }

    fn remote(&self) -> PathBuf {
        self.folder.path().join("remote.db")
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
                self.remember(files.local.last_modify);
                Ok(Outcome::Same)
            }
            Action::Missing => Err(Error::Missing(self.task.name.clone())),
            Action::Upload => self.upload(&files, None, false).await,
            Action::Download => self.replace_local(&files, remote).await,
            Action::Ask(question) => self.ask(&files, remote, question).await,
        }
    }

    async fn ask(
        &mut self,
        files: &Files,
        remote: Option<Stamp>,
        question: Question,
    ) -> Result<Outcome> {
        let answer = self.talk.ask(Message::Ask(question)).await;
        let upload = match (question, answer) {
            (Question::Conflict { local, remote }, Answer::Yes) => {
                local.last_modify > remote.last_modify
            }
            (Question::Restored { .. }, Answer::KeepLocal) => true,
            (Question::Restored { .. }, Answer::KeepRemote) => false,
            (Question::NewerFormat { .. }, Answer::Yes) => false,
            _ => return Err(Error::Stopped(question)),
        };
        if !upload {
            return self.replace_local(files, remote).await;
        }
        // The server may have closed the connection while the user was thinking.
        self.connect().await?;
        let stamp = match question {
            // Older programs only compare the times. They would bring back the remote file.
            Question::Restored { remote, .. } => Some(now().max(remote.last_modify + 1)),
            _ => None,
        };
        self.upload(files, stamp, true).await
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
    async fn upload(&mut self, files: &Files, stamp: Option<i64>, backup: bool) -> Result<Outcome> {
        let last_modify = stamp.unwrap_or(files.local.last_modify);
        if let Some(stamp) = stamp {
            (self.task.format.stamp)(&files.local(), stamp).map_err(Error::Local)?;
        }
        if backup {
            self.back_up(&files.remote())?;
        }
        let outcome = if files.remote().exists() {
            Outcome::Uploaded
        } else {
            Outcome::Created
        };
        let name = &self.task.name;
        let temp = format!(".{name}");
        let content = fs::read(files.local()).map_err(Error::local)?;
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
            Ok(result) => result?,
            Err(_) => return Err(Error::Network("timeout".into())),
        }
        self.remember(last_modify);
        if let Some(stamp) = stamp
            && self.is_unchanged(files)
        {
            // Without this, the next synchronization would only find the remote file changed, and
            // download the same content again.
            (self.task.format.stamp)(&self.task.file, stamp).map_err(Error::Local)?;
        }
        Ok(outcome)
    }

    async fn replace_local(&mut self, files: &Files, remote: Option<Stamp>) -> Result<Outcome> {
        let remote = remote.ok_or(Error::RemoteInvalid)?;
        self.talk.step(Step::Replace).await;
        if !self.is_unchanged(files) {
            return Err(Error::LocalChanged);
        }
        self.back_up(&files.local())?;
        (self.task.format.copy)(&files.remote(), &self.task.file).map_err(Error::Local)?;
        self.remember(remote.last_modify);
        Ok(Outcome::Downloaded)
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

    fn remember(&self, last_modify: i64) {
        let location = self.task.config.location(&self.task.name);
        // If this fails, the next synchronization asks more than necessary, but loses nothing.
        let _ = State::update(&self.task.state, |state| {
            state.synced.insert(location, last_modify);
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

fn now() -> i64 {
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    time.map_or(0, |t| t.as_secs() as i64)
}
