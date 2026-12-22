//! Synchronizes real databases with a folder that stands in for a server.

mod common;

use common::{Fixture, transactions};
use easycashaccount::{
    ledger::{Cancel, Database, db},
    sync::{
        self, Answer, Config, Error, Message, Method, Outcome, Question, Step, Task,
        config::{Ftp, Sftp, Tls},
    },
    ui::format::FORMAT,
};
use std::{fs, path::PathBuf};

struct Setup {
    fixture: Fixture,
    remote: tempfile::TempDir,
}

const NAME: &str = "home.db";

impl Setup {
    /// Two transactions, last changed at 1000.
    fn new() -> Self {
        let setup = Self {
            fixture: Fixture::new(),
            remote: tempfile::tempdir().unwrap(),
        };
        setup.write(setup.local(), 2, 1000);
        setup
    }

    fn local(&self) -> PathBuf {
        self.fixture.path(NAME)
    }

    fn remote(&self) -> PathBuf {
        self.remote.path().join(NAME)
    }

    fn backup(&self) -> PathBuf {
        self.fixture.paths.backups.join(NAME)
    }

    fn write(&self, path: PathBuf, count: usize, last_modify: i64) {
        let _ = fs::remove_file(&path);
        let types = ["Food".to_string()];
        let cancel = Cancel::default();
        db::create(&path, "x", &types, &transactions(count), &cancel, |_| {}).unwrap();
        db::stamp(&path, last_modify).unwrap();
    }

    fn task(&self) -> Task {
        let paths = &self.fixture.paths;
        Task {
            file: self.local(),
            name: NAME.into(),
            config: Config {
                method: Method::Ftp,
                test_folder: Some(self.remote.path().into()),
                ..Default::default()
            },
            secret: String::new(),
            format: FORMAT,
            state: paths.sync_state.clone(),
            backups: paths.backups.clone(),
            temp: paths.temp.clone(),
        }
    }

    /// Returns the question too, if there was one.
    fn run(&self, answer: Answer) -> (Option<Question>, Result<Outcome, Error>) {
        let (sync, mut messages) = sync::start(self.task());
        let mut asked = None;
        loop {
            match messages.blocking_recv().expect("no result") {
                Message::Step(_) | Message::Secret(_) => {}
                Message::Trust(identity) => panic!("{identity:?}"),
                Message::Ask(question) => {
                    asked = Some(question);
                    sync.answer(answer);
                }
                Message::Done(result) => {
                    self.check_leftovers();
                    return (asked, result);
                }
            }
        }
    }

    fn check_leftovers(&self) {
        assert!(fs::read_dir(self.remote.path()).unwrap().count() <= 1);
        let temp = fs::read_dir(&self.fixture.paths.temp);
        assert_eq!(temp.map_or(0, |d| d.count()), 0);
    }

    fn expect(&self, outcome: Outcome) {
        let (asked, result) = self.run(Answer::No);
        assert_eq!(asked, None);
        assert_eq!(result.unwrap(), outcome);
    }
}

/// The number of transactions and the time of the last change.
fn content(path: PathBuf) -> (usize, i64) {
    let database = Database::open(&path).unwrap();
    let transactions = database.transactions(&Cancel::default(), |_| {}).unwrap();
    (transactions.len(), database.info().last_modify)
}

#[test]
fn copies_changes_in_both_directions() {
    let s = Setup::new();
    s.expect(Outcome::Created);
    assert_eq!(content(s.remote()), (2, 1000));
    s.expect(Outcome::Same);

    s.write(s.local(), 3, 1100);
    s.expect(Outcome::Uploaded);
    assert_eq!(content(s.remote()), (3, 1100));
    assert!(!s.backup().exists());

    s.write(s.remote(), 5, 1200);
    s.expect(Outcome::Downloaded);
    assert_eq!(content(s.local()), (5, 1200));
    assert_eq!(content(s.backup()), (3, 1100));
    s.expect(Outcome::Same);
}

#[test]
fn a_new_file_takes_the_remote_content() {
    let s = Setup::new();
    s.expect(Outcome::Created);
    // With and without remembering the last synchronization, as on another computer.
    for remembers in [true, false] {
        if !remembers {
            fs::remove_file(&s.fixture.paths.sync_state).unwrap();
        }
        fs::remove_file(s.local()).unwrap();
        s.fixture.create(NAME, "x", &[], &[]);
        s.expect(Outcome::Downloaded);
        assert_eq!(content(s.local()), (2, 1000));
        s.expect(Outcome::Same);
    }
}

#[test]
fn never_uploads_a_new_file() {
    let s = Setup::new();
    fs::remove_file(s.local()).unwrap();
    s.fixture.create(NAME, "x", &[], &[]);
    let (asked, result) = s.run(Answer::Yes);
    assert_eq!(asked, None);
    assert!(matches!(result, Err(Error::Missing(name)) if name == NAME));
    assert!(!s.remote().exists());
}

#[test]
fn never_replaces_everything_with_nothing_unasked() {
    let s = Setup::new();
    s.expect(Outcome::Created);
    s.write(s.local(), 0, 2000);
    let (asked, result) = s.run(Answer::No);
    assert!(matches!(asked, Some(Question::Restored { .. })));
    assert!(matches!(result, Err(Error::Stopped(_))));
    assert_eq!(content(s.remote()), (2, 1000));
    let (_, result) = s.run(Answer::KeepRemote);
    assert_eq!(result.unwrap(), Outcome::Downloaded);
    assert_eq!(content(s.local()), (2, 1000));

    // It may have been on purpose.
    s.write(s.local(), 0, 2000);
    let (_, result) = s.run(Answer::KeepLocal);
    assert_eq!(result.unwrap(), Outcome::Uploaded);
    assert_eq!(content(s.remote()).0, 0);
    assert_eq!(content(s.backup()), (2, 1000));
    s.expect(Outcome::Same);
}

#[test]
fn asks_when_both_sides_have_changed() {
    for (remote_time, outcome) in [(900, Outcome::Uploaded), (1100, Outcome::Downloaded)] {
        let s = Setup::new();
        s.write(s.remote(), 4, remote_time);
        let (asked, result) = s.run(Answer::No);
        assert!(matches!(asked, Some(Question::Conflict { .. })));
        assert!(matches!(result, Err(Error::Stopped(_))));
        assert_eq!(content(s.local()), (2, 1000));
        assert_eq!(content(s.remote()), (4, remote_time));
        assert!(!s.backup().exists());

        let (_, result) = s.run(Answer::Yes);
        assert_eq!(result.unwrap(), outcome);
        let (winner, loser) = if outcome == Outcome::Uploaded {
            ((2, 1000), (4, remote_time))
        } else {
            ((4, remote_time), (2, 1000))
        };
        assert_eq!(content(s.local()), winner);
        assert_eq!(content(s.remote()), winner);
        assert_eq!(content(s.backup()), loser);
        s.expect(Outcome::Same);
    }
}

#[test]
fn asks_when_an_old_file_was_restored() {
    for answer in [Answer::KeepLocal, Answer::KeepRemote] {
        let s = Setup::new();
        s.expect(Outcome::Created);
        s.write(s.local(), 1, 500);
        let (asked, result) = s.run(Answer::No);
        assert!(matches!(asked, Some(Question::Restored { .. })));
        assert!(matches!(result, Err(Error::Stopped(_))));
        assert_eq!(content(s.remote()), (2, 1000));

        let (_, result) = s.run(answer);
        result.unwrap();
        let (local, remote) = (content(s.local()), content(s.remote()));
        assert_eq!(local, remote);
        if answer == Answer::KeepLocal {
            assert_eq!(local.0, 1);
            // Newer than what other computers have, so that they take it.
            assert!(local.1 > 1000);
            assert_eq!(content(s.backup()), (2, 1000));
        } else {
            assert_eq!(local, (2, 1000));
            assert_eq!(content(s.backup()), (1, 500));
        }
        s.expect(Outcome::Same);
    }
}

#[test]
fn asks_before_taking_a_file_it_cannot_open() {
    let s = Setup::new();
    s.expect(Outcome::Created);
    s.write(s.remote(), 2, 1200);
    let newer = rusqlite::Connection::open(s.remote()).unwrap();
    newer
        .execute_batch("UPDATE db_info SET version = 3")
        .unwrap();
    drop(newer);
    let (asked, result) = s.run(Answer::No);
    let expected = |q| matches!(q, Question::NewerFormat { local_changed, .. } if !local_changed);
    assert!(asked.is_some_and(expected));
    assert!(matches!(result, Err(Error::Stopped(_))));
    assert_eq!(content(s.local()), (2, 1000));
    let (_, result) = s.run(Answer::Yes);
    assert_eq!(result.unwrap(), Outcome::Downloaded);
    assert_eq!(db::probe(&s.local()).unwrap().unwrap().version, 3);
    assert_eq!(content(s.backup()), (2, 1000));
}

#[test]
fn leaves_damaged_files_alone() {
    let s = Setup::new();
    fs::write(s.remote(), "<html>not a database</html>").unwrap();
    assert!(matches!(s.run(Answer::Yes).1, Err(Error::RemoteInvalid)));
    assert_eq!(content(s.local()), (2, 1000));
    fs::remove_file(s.remote()).unwrap();
    fs::write(s.local(), "nothing").unwrap();
    assert!(s.run(Answer::Yes).1.is_err());
    assert!(!s.remote().exists());
}

#[test]
fn can_be_cancelled_until_a_file_is_replaced() {
    let s = Setup::new();
    s.expect(Outcome::Created);
    s.write(s.local(), 3, 1100);
    let (sync, mut messages) = sync::start(s.task());
    assert!(sync.pause());
    // Only what had started before goes on.
    std::thread::sleep(std::time::Duration::from_millis(300));
    while let Ok(message) = messages.try_recv() {
        assert!(!matches!(
            message,
            Message::Step(Step::Replace) | Message::Done(_)
        ));
    }
    drop(sync);
    while let Some(message) = messages.blocking_recv() {
        assert!(!matches!(message, Message::Done(_)), "{message:?}");
    }
    s.check_leftovers();
    assert_eq!(content(s.remote()), (2, 1000));

    let (sync, mut messages) = sync::start(s.task());
    sync.pause();
    sync.resume();
    while let Some(message) = messages.blocking_recv() {
        match message {
            Message::Step(Step::Replace) => assert!(!sync.pause()),
            Message::Done(result) => assert_eq!(result.unwrap(), Outcome::Uploaded),
            _ => {}
        }
    }
    assert_eq!(content(s.remote()), (3, 1100));
}

/// Needs a server whose folder does not have the file yet. For example:
///
/// `SYNC_SERVER=ftps SYNC_PORT=2121 SYNC_USER=me SYNC_SECRET=... cargo test --release --test sync
/// -- --ignored`
///
/// The kinds are `ftp`, `ftps`, `implicit` and `sftp`. `SYNC_KEY` is the path of a private key.
#[test]
#[ignore = "needs a server"]
fn works_with_a_real_server() {
    let variable = |name: &str| std::env::var(format!("SYNC_{name}")).ok();
    let kind = variable("SERVER").expect("SYNC_SERVER");
    let host = variable("HOST").unwrap_or("127.0.0.1".into());
    let port = variable("PORT").unwrap().parse().unwrap();
    let user = variable("USER").unwrap();
    let folder = variable("FOLDER").unwrap_or_default();
    let secret = variable("SECRET").unwrap_or_default();
    let mut config = Config::default();
    if kind == "sftp" {
        config.method = Method::Sftp;
        let key = variable("KEY").map(Into::into);
        config.sftp = Sftp {
            host,
            port,
            user,
            key,
            folder,
        };
    } else {
        config.method = Method::Ftp;
        let tls = match &*kind {
            "ftp" => Tls::Off,
            "ftps" => Tls::Explicit,
            _ => Tls::Implicit,
        };
        config.ftp = Ftp {
            host,
            port,
            tls,
            user,
            folder,
        };
    }
    let (here, there) = (Setup::new(), Setup::new());
    let run = |setup: &Setup, config: &Config, secret: &str, trust: Answer| {
        let (sync, mut messages) = sync::start(Task {
            config: config.clone(),
            secret: secret.into(),
            ..setup.task()
        });
        let mut trusts = 0;
        loop {
            match messages.blocking_recv().expect("no result") {
                Message::Step(_) | Message::Secret(_) => {}
                Message::Trust(identity) => {
                    println!("{identity:?}");
                    trusts += 1;
                    sync.answer(trust);
                }
                Message::Ask(question) => panic!("{question:?}"),
                Message::Done(result) => {
                    setup.check_leftovers();
                    return (trusts, result);
                }
            }
        }
    };
    let expect = |setup: &Setup, outcome| {
        let (trusts, result) = run(setup, &config, &secret, Answer::No);
        assert_eq!((trusts, result.unwrap()), (0, outcome));
    };

    if kind != "ftp" {
        let (trusts, result) = run(&here, &config, &secret, Answer::No);
        assert!(matches!(result, Err(Error::Untrusted(_))), "{result:?}");
        assert_eq!(trusts, 1);
    }
    let (_, result) = run(&here, &config, &secret, Answer::Yes);
    assert_eq!(result.unwrap(), Outcome::Created);
    expect(&here, Outcome::Same);
    // This replaces an existing file.
    here.write(here.local(), 90, 1100);
    expect(&here, Outcome::Uploaded);
    expect(&here, Outcome::Same);

    // Another computer that had the same file before.
    there.write(there.local(), 90, 1100);
    let (_, result) = run(&there, &config, &secret, Answer::Yes);
    assert_eq!(result.unwrap(), Outcome::Same);
    there.write(there.local(), 5, 1200);
    expect(&there, Outcome::Uploaded);
    expect(&here, Outcome::Downloaded);
    assert_eq!(content(here.local()), (5, 1200));

    let mut wrong = config.clone();
    wrong.ftp.folder = "no such folder".into();
    wrong.sftp.folder = "no such folder".into();
    let (_, result) = run(&here, &wrong, &secret, Answer::No);
    assert!(matches!(result, Err(Error::Folder)), "{result:?}");
    if variable("SECRET").is_some() {
        let (_, result) = run(&here, &config, "wrong", Answer::No);
        let refused = matches!(result, Err(Error::Login | Error::Passphrase));
        assert!(refused, "{result:?}");
    }
}
