//! Logs in to an imitation of Google Drive and OneDrive, and synchronizes real databases with it.

mod common;

use common::{
    Fixture,
    cloud::{Cloud, Conflict, browse},
    words,
};
use easyvocabook::{
    sync::{
        self, Config, Error, Message, Method, Outcome, Side, Task,
        oauth::{self, Event},
    },
    ui::format::FORMAT,
    vocab::{Cancel, Database, Language},
};
use serde_json::json;
use std::{fs, path::PathBuf};

// Names with characters that mean something in queries and addresses.
const NAME: &str = "it's 100% #1+2.db";
const TEMP: &str = ".it's 100% #1+2.db";
const PATH: &str = "my files/a & b/it's 100% #1+2.db";

const BOTH: [Method; 2] = [Method::Google, Method::OneDrive];

struct Computer {
    fixture: Fixture,
    config: Config,
    secret: String,
}

fn config(cloud: &Cloud, method: Method) -> Config {
    let mut config = Config {
        method,
        test_server: Some(cloud.address.clone()),
        ..Default::default()
    };
    config.cloud_mut(method).unwrap().folder = "/my files/a & b/".into();
    config
}

/// A cloud with the folder.
fn start() -> Cloud {
    let cloud = Cloud::start();
    let folders = ["my files", "my files/a & b"].map(|f| (f.to_owned(), None));
    cloud.state().items.extend(folders);
    let outer = cloud.state().add_folder("my files", "root");
    cloud.state().add_folder("a & b", &outer);
    cloud
}

fn log_in(config: &Config) -> Result<oauth::Login, Error> {
    let (_login, mut events) = oauth::login(config, config.method, "Finished".into());
    let mut page = String::new();
    loop {
        match events.blocking_recv().expect("no result") {
            Event::Open(url) => page = browse(&url),
            Event::Done(result) => {
                assert!(page.contains("<title>Finished</title>"), "{page}");
                return result;
            }
        }
    }
}

#[derive(Debug, PartialEq)]
enum Expected {
    Is(Outcome),
    Words(Side),
}

const UPLOADED: Expected = Expected::Words(Side::Local);
const DOWNLOADED: Expected = Expected::Words(Side::Remote);

impl Computer {
    fn new(cloud: &Cloud, method: Method) -> Self {
        let mut config = config(cloud, method);
        let login = log_in(&config).unwrap();
        assert_eq!(login.account.name, "me@example.com");
        config.cloud_mut(method).unwrap().account = login.account;
        let computer = Self {
            fixture: Fixture::new(),
            config,
            secret: login.secret,
        };
        computer.write(2, 1000);
        computer
    }

    fn local(&self) -> PathBuf {
        self.fixture.path(NAME)
    }

    fn write(&self, count: usize, time: i64) {
        let _ = fs::remove_file(self.local());
        self.fixture
            .create(NAME, "x", Language::English, &words(count));
        let sql = format!("UPDATE db_info SET last_modify = {time}, words_modify = {time}");
        self.fixture.sql(NAME, &sql);
    }

    fn count(&self) -> usize {
        let database = Database::open(&self.local()).unwrap();
        database.words(&Cancel::default(), |_| {}).unwrap().len()
    }

    fn run(&mut self) -> Result<Outcome, Error> {
        let paths = &self.fixture.paths;
        let (_sync, mut messages) = sync::start(Task {
            file: self.local(),
            name: NAME.into(),
            config: self.config.clone(),
            secret: self.secret.clone(),
            format: FORMAT,
            state: paths.sync_state.clone(),
            backups: paths.backups.clone(),
            temp: paths.temp.clone(),
        });
        loop {
            match messages.blocking_recv().expect("no result") {
                Message::Step(_) => {}
                Message::Secret(secret) => self.secret = secret,
                Message::Done(result) => return result,
                other => panic!("{other:?}"),
            }
        }
    }

    fn expect(&mut self, expected: Expected) {
        let words = match self.run().unwrap() {
            Outcome::Merged { words, .. } => words,
            other => return assert_eq!(Expected::Is(other), expected),
        };
        assert_eq!(Expected::Words(words.unwrap()), expected);
    }
}

/// The only copy of the database in the cloud.
fn content(cloud: &Cloud, method: Method) -> Vec<u8> {
    if method == Method::Google {
        assert!(cloud.google(TEMP).is_empty());
        let mut files = cloud.google(NAME);
        assert_eq!(files.len(), 1);
        return files.remove(0);
    }
    let state = cloud.state();
    assert_eq!(state.items.len(), 3, "{:?}", state.items.keys());
    state.items[PATH].clone().unwrap()
}

/// Older programs also look there, so nothing may have the name of the database.
fn trash(cloud: &Cloud) -> Vec<String> {
    let state = cloud.state();
    let trash = state.files.iter().filter(|f| f.trashed);
    trash.map(|f| f.name.clone()).collect()
}

#[test]
fn synchronizes_two_computers() {
    for method in BOTH {
        let cloud = start();
        let mut here = Computer::new(&cloud, method);
        let first = here.secret.clone();
        here.expect(Expected::Is(Outcome::Created));
        assert_eq!(content(&cloud, method), fs::read(here.local()).unwrap());
        here.expect(Expected::Is(Outcome::Same));
        // Only Microsoft replaces its tokens.
        assert_eq!(here.secret == first, method == Method::Google);

        let mut there = Computer::new(&cloud, method);
        there.expect(Expected::Is(Outcome::Same));
        there.write(90, 1200);
        there.expect(UPLOADED);
        assert_eq!(content(&cloud, method), fs::read(there.local()).unwrap());
        assert!(cloud.state().files.iter().all(|f| !f.trashed));
        here.expect(DOWNLOADED);
        assert_eq!(here.count(), 90);
        here.expect(Expected::Is(Outcome::Same));
    }
}

#[test]
fn does_not_choose_between_folders_with_the_same_name() {
    let cloud = start();
    let mut here = Computer::new(&cloud, Method::Google);
    here.expect(Expected::Is(Outcome::Created));
    let outer = cloud.state().files[0].id.clone();
    let other = cloud.state().add_folder("a & b", &outer);
    here.write(3, 1100);
    let result = here.run();
    assert!(matches!(result, Err(Error::SeveralFolders(name)) if name == "a & b"));
    assert_eq!(cloud.google(NAME).len(), 1);
    // The user has removed the one that this program knew.
    cloud.state().files[1].trashed = true;
    here.expect(Expected::Is(Outcome::Created));
    assert_eq!(cloud.state().files.last().unwrap().parent, other);
}

#[test]
fn needs_access_to_all_files_on_google_drive() {
    let cloud = start();
    let mut here = Computer::new(&cloud, Method::Google);
    // An older version of this program has asked for less.
    cloud.state().limited = true;
    assert!(matches!(here.run(), Err(Error::LoggedOut)));
    let result = log_in(&config(&cloud, Method::Google));
    assert!(matches!(result, Err(Error::Denied)));
}

#[test]
fn a_new_file_makes_nothing_in_the_cloud() {
    for method in BOTH {
        let cloud = start();
        let mut here = Computer::new(&cloud, method);
        here.write(0, 0);
        assert!(matches!(here.run(), Err(Error::Missing(_))));
        assert_eq!(cloud.state().files.len(), 2);
        assert_eq!(cloud.state().items.len(), 2);
    }
}

#[test]
fn does_not_depend_on_the_search_of_google_drive() {
    let cloud = start();
    let mut here = Computer::new(&cloud, Method::Google);
    here.expect(Expected::Is(Outcome::Created));
    here.write(3, 1100);
    cloud.state().lags = true;
    // It does not find the one from before either.
    here.expect(Expected::Is(Outcome::Created));
    assert_eq!(
        content(&cloud, Method::Google),
        fs::read(here.local()).unwrap()
    );
    assert_eq!(trash(&cloud), [format!(".{NAME}.old")]);
}

#[test]
fn takes_the_newest_of_several_files() {
    let cloud = start();
    let mut here = Computer::new(&cloud, Method::Google);
    here.expect(Expected::Is(Outcome::Created));
    here.write(4, 1300);
    let parent = cloud.state().files[1].id.clone();
    let newest = fs::read(here.local()).unwrap();
    let file = json!({"name": NAME, "parents": [parent]});
    cloud.state().add(&file, newest);
    here.write(2, 1000);
    here.expect(DOWNLOADED);
    assert_eq!(here.count(), 4);
    here.write(5, 1400);
    here.expect(UPLOADED);
    content(&cloud, Method::Google);
    // Only the newest one had been compared, so the other one is not deleted for ever.
    assert_eq!(trash(&cloud), [format!(".{NAME}.old")]);
}

#[test]
fn replaces_files_however_onedrive_renames() {
    for conflict in [Conflict::Replaces, Conflict::Fails, Conflict::Renames] {
        let cloud = start();
        cloud.state().conflict = conflict;
        let mut here = Computer::new(&cloud, Method::OneDrive);
        here.expect(Expected::Is(Outcome::Created));
        here.write(3, 1100);
        here.expect(UPLOADED);
        assert_eq!(
            content(&cloud, Method::OneDrive),
            fs::read(here.local()).unwrap()
        );
        // The program itself puts nothing else there, and nothing under another name.
        let replaced = conflict == Conflict::Replaces;
        let expected = if replaced {
            vec![]
        } else {
            vec![PATH.to_owned()]
        };
        assert_eq!(cloud.state().recycled, expected);
    }
}

#[test]
fn uses_the_top_folder_when_there_is_no_other() {
    for method in BOTH {
        let cloud = Cloud::start();
        let mut here = Computer::new(&cloud, method);
        here.config.cloud_mut(method).unwrap().folder = " / ".into();
        here.expect(Expected::Is(Outcome::Created));
        here.expect(Expected::Is(Outcome::Same));
        if method == Method::Google {
            assert_eq!(cloud.state().files[0].parent, "root");
        } else {
            assert!(cloud.state().items.contains_key(NAME));
        }
    }
}

#[test]
fn explains_what_went_wrong() {
    for method in BOTH {
        let cloud = start();
        let mut here = Computer::new(&cloud, method);
        here.expect(Expected::Is(Outcome::Created));
        let before = content(&cloud, method);
        here.write(3, 1100);
        cloud.state().full = true;
        assert!(matches!(here.run(), Err(Error::Full)));
        assert_eq!(content(&cloud, method), before);
        cloud.state().expired = true;
        assert!(matches!(here.run(), Err(Error::LoggedOut)));
    }
    for method in BOTH {
        let cloud = Cloud::start();
        let mut here = Computer::new(&cloud, method);
        assert!(matches!(here.run(), Err(Error::Folder)));
        assert!(cloud.state().files.is_empty() && cloud.state().items.is_empty());
    }
    // There was a file where the folder should be.
    let cloud = Cloud::start();
    let mut here = Computer::new(&cloud, Method::OneDrive);
    let file = ("my files/a & b".to_owned(), Some(Vec::new()));
    cloud.state().items.extend([file]);
    assert!(matches!(here.run(), Err(Error::Folder)));
}

#[test]
fn the_user_can_refuse_the_login() {
    for method in BOTH {
        let cloud = start();
        cloud.state().denies = true;
        let result = log_in(&config(&cloud, method));
        assert!(matches!(result, Err(Error::Denied)));
    }
}

#[test]
fn other_requests_do_not_disturb_the_login() {
    let cloud = start();
    let config = config(&cloud, Method::Google);
    let (login, mut events) = oauth::login(&config, config.method, "Finished".into());
    let Some(Event::Open(page)) = events.blocking_recv() else {
        panic!("no page");
    };
    let url = reqwest::Url::parse(&page).unwrap();
    let address = url.query_pairs().find(|(k, _)| k == "redirect_uri");
    let address = address.unwrap().1.into_owned();
    // Browsers open connections in advance.
    let port = address.rsplit(':').next().unwrap().parse().unwrap();
    let _unused = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    for path in ["/favicon.ico", "/?code=stolen&state=guessed"] {
        assert!(browse(&format!("{address}{path}")).contains(" 404 "));
    }
    assert!(browse(&page).contains("Finished"));
    let Some(Event::Done(result)) = events.blocking_recv() else {
        panic!("no result");
    };
    assert_eq!(result.unwrap().account.id, "7");

    // Nobody listens any more.
    drop(login);
    let connected = || std::net::TcpStream::connect(("127.0.0.1", port)).is_ok();
    assert!((0..100).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        !connected()
    }));
}
