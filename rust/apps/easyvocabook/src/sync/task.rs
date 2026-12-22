//! Runs a synchronization in the background, and talks to the user interface.

use super::{
    Config, Format, Question, Result,
    background::{self, Background},
    engine::{Engine, Outcome, Step},
    gate::Gate,
    remote::{self, Remote as _},
    state::State,
};
use std::{path::PathBuf, sync::Arc};
use tokio::sync::mpsc;

pub struct Task {
    /// The local file. The remote one has the same name.
    pub file: PathBuf,
    pub name: String,
    pub config: Config,
    /// The password, the passphrase of the key file, or the token of a service.
    pub secret: String,
    pub format: Format,
    /// The file with the `State`.
    pub state: PathBuf,
    /// The folder for files that are about to be replaced.
    pub backups: PathBuf,
    /// The folder for temporary files.
    pub temp: PathBuf,
}

#[derive(Debug)]
pub enum Message {
    Step(Step),
    /// The server is not known yet, or has changed. Answer with `Yes` or `No`.
    Trust(super::Identity),
    Ask(Question),
    /// The service has given out a new token, which replaces the `secret` of the task.
    Secret(String),
    Done(Result<Outcome>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    KeepLocal,
    KeepRemote,
    No,
}

/// A running synchronization. Dropping it closes the connections at once.
pub struct Sync {
    gate: Arc<Gate>,
    answers: mpsc::UnboundedSender<Answer>,
    _background: Background,
}

impl Sync {
    /// See `Gate::pause`.
    pub fn pause(&self) -> bool {
        self.gate.pause()
    }

    pub fn resume(&self) {
        self.gate.resume();
    }

    pub fn answer(&self, answer: Answer) {
        let _ = self.answers.send(answer);
    }
}

/// The last message is `Done`, unless it was cancelled.
pub fn start(task: Task) -> (Sync, mpsc::UnboundedReceiver<Message>) {
    let gate = Arc::new(Gate::default());
    let (answers, answered) = mpsc::unbounded_channel();
    let (messages, received) = mpsc::unbounded_channel();
    let talk = Talk {
        gate: gate.clone(),
        messages: messages.clone(),
        answers: answered,
    };
    let background = background::start(
        move || run(task, talk),
        move |result| {
            let _ = messages.send(Message::Done(result));
        },
    );
    let sync = Sync {
        gate,
        answers,
        _background: background,
    };
    (sync, received)
}

async fn run(task: Task, talk: Talk) -> Result<Outcome> {
    let trusted = State::load(&task.state)
        .trusted
        .remove(&task.config.server());
    let messages = talk.messages.clone();
    let renewed = move |token| {
        let _ = messages.send(Message::Secret(token));
    };
    let mut remote = remote::Any::new(&task.config, &task.secret, trusted, renewed)?;
    let result = Engine::new(&task, &mut remote, talk).run().await;
    remote.close().await;
    result
}

/// The other end of `Sync`.
pub struct Talk {
    gate: Arc<Gate>,
    messages: mpsc::UnboundedSender<Message>,
    answers: mpsc::UnboundedReceiver<Answer>,
}

impl Talk {
    pub async fn step(&self, step: Step) {
        if step == Step::Replace {
            self.gate.commit().await;
        } else {
            self.gate.pass().await;
        }
        let _ = self.messages.send(Message::Step(step));
    }

    pub async fn ask(&mut self, question: Message) -> Answer {
        self.gate.pass().await;
        let _ = self.messages.send(question);
        self.answers.recv().await.unwrap_or(Answer::No)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        sync::{Error, Identity, Merged, Side, Stamp, decide::Synced, state::State},
        vocab::Language,
    };
    use std::{collections::BTreeMap, fs, path::Path};
    use tokio::runtime::Builder;

    /// Files that only contain the time of their last change.
    const FORMAT: Format = Format {
        version: 1,
        inspect: |path| {
            let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
            Ok(text.parse().ok().map(|time| Stamp {
                version: 1,
                language: Language::Other,
                last_modify: time,
                words_modify: time,
                count: Some(1),
            }))
        },
        copy: |from, to| fs::copy(from, to).map(|_| ()).map_err(|e| e.to_string()),
        merge: |local, remote, out, words, _| {
            let from = if words == Side::Local { local } else { remote };
            fs::copy(from, out).map_err(|e| e.to_string())?;
            let time = fs::read_to_string(from).unwrap().parse().unwrap();
            Ok(Merged {
                same_as_local: words == Side::Local,
                same_as_remote: words == Side::Remote,
                last_modify: time,
                words_modify: time,
                from_local: 0,
                from_remote: 0,
            })
        },
    };

    #[derive(Default)]
    struct Server {
        files: BTreeMap<String, Vec<u8>>,
        /// How many uploads arrive damaged.
        damage: usize,
        uploads: usize,
        fingerprint: Option<&'static str>,
        trusted: Option<String>,
        /// Written to this local file while the remote one is downloaded.
        interfere: Option<PathBuf>,
    }

    impl remote::Remote for Server {
        async fn connect(&mut self) -> Result<()> {
            match self.fingerprint {
                Some(fingerprint) if self.trusted.as_deref() != Some(fingerprint) => {
                    Err(Error::Untrusted(Identity {
                        server: "server".into(),
                        fingerprint: fingerprint.into(),
                        previous: self.trusted.clone(),
                    }))
                }
                _ => Ok(()),
            }
        }

        fn trust(&mut self, fingerprint: &str) {
            self.trusted = Some(fingerprint.into());
        }

        async fn download(&mut self, name: &str) -> Result<Option<Vec<u8>>> {
            if let Some(path) = &self.interfere {
                fs::write(path, "6").unwrap();
            }
            Ok(self.files.get(name).cloned())
        }

        async fn upload(&mut self, name: &str, content: &[u8]) -> Result<()> {
            self.uploads += 1;
            let damaged = self.uploads <= self.damage;
            let content = if damaged { &content[1..] } else { content };
            self.files.insert(name.into(), content.into());
            Ok(())
        }

        async fn remove(&mut self, name: &str) -> Result<()> {
            self.files.remove(name);
            Ok(())
        }

        async fn replace(&mut self, from: &str, to: &str) -> Result<()> {
            let content = self.files.remove(from).unwrap();
            self.files.insert(to.into(), content);
            Ok(())
        }

        async fn close(&mut self) {}
    }

    fn synced(time: i64) -> Synced {
        Synced {
            last_modify: time,
            words_modify: time,
        }
    }

    fn task(folder: &Path) -> Task {
        let file = folder.join("a.db");
        fs::write(&file, "5").unwrap();
        Task {
            file,
            name: "a.db".into(),
            config: Config::default(),
            secret: String::new(),
            format: FORMAT,
            state: folder.join("state.json"),
            backups: folder.join("backups"),
            temp: folder.join("temp"),
        }
    }

    /// Gives the same answer to each question.
    fn synchronize(task: &Task, server: &mut Server, answer: Answer) -> Result<Outcome> {
        let (messages, _received) = mpsc::unbounded_channel();
        let (answers, answered) = mpsc::unbounded_channel();
        answers.send(answer).unwrap();
        let talk = Talk {
            gate: Arc::default(),
            messages,
            answers: answered,
        };
        let runtime = Builder::new_current_thread().enable_all().build().unwrap();
        let result = runtime.block_on(Engine::new(task, server, talk).run());
        assert_eq!(fs::read_dir(&task.temp).map_or(0, |d| d.count()), 0);
        result
    }

    #[test]
    fn tries_again_when_an_upload_is_damaged() {
        let folder = tempfile::tempdir().unwrap();
        let task = task(folder.path());
        let mut server = Server {
            damage: 2,
            ..Default::default()
        };
        let result = synchronize(&task, &mut server, Answer::No);
        assert_eq!(result.unwrap(), Outcome::Created);
        assert_eq!(server.uploads, 3);
        assert_eq!(server.files.len(), 1);
        assert_eq!(server.files["a.db"], b"5");
    }

    #[test]
    fn keeps_the_remote_file_when_all_uploads_are_damaged() {
        let folder = tempfile::tempdir().unwrap();
        let task = task(folder.path());
        State::update(&task.state, |s| {
            s.synced.insert(task.config.location("a.db"), synced(4));
        })
        .unwrap();
        let mut server = Server {
            damage: usize::MAX,
            files: [("a.db".into(), b"4".to_vec())].into(),
            ..Default::default()
        };
        let result = synchronize(&task, &mut server, Answer::No);
        assert!(matches!(result, Err(Error::Damaged)));
        assert_eq!(server.uploads, 3);
        assert_eq!(server.files.len(), 1);
        assert_eq!(server.files["a.db"], b"4");
    }

    #[test]
    fn asks_before_trusting_a_server() {
        let folder = tempfile::tempdir().unwrap();
        let task = task(folder.path());
        let mut server = Server {
            fingerprint: Some("new"),
            trusted: Some("old".into()),
            ..Default::default()
        };
        let result = synchronize(&task, &mut server, Answer::No);
        let Err(Error::Untrusted(identity)) = result else {
            panic!("{result:?}");
        };
        assert_eq!(identity.previous.as_deref(), Some("old"));
        assert!(server.files.is_empty());
        assert!(State::load(&task.state).trusted.is_empty());

        let result = synchronize(&task, &mut server, Answer::Yes);
        assert_eq!(result.unwrap(), Outcome::Created);
        assert_eq!(State::load(&task.state).trusted["server"], "new");
    }

    #[test]
    fn never_overwrites_a_file_that_changed_meanwhile() {
        let folder = tempfile::tempdir().unwrap();
        let task = task(folder.path());
        State::update(&task.state, |s| {
            s.synced.insert(task.config.location("a.db"), synced(5));
        })
        .unwrap();
        let mut server = Server {
            files: [("a.db".into(), b"9".to_vec())].into(),
            interfere: Some(task.file.clone()),
            ..Default::default()
        };
        let result = synchronize(&task, &mut server, Answer::No);
        assert!(matches!(result, Err(Error::LocalChanged)));
        assert_eq!(fs::read(&task.file).unwrap(), b"6");
    }
}
