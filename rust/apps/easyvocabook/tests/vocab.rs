use easyvocabook::vocab::{
    Answer, Cancel, Database, Date, Entry, Error, Form, Info, Language, Moment, Outcome, PAIR,
    Sentence, Transitivity, VerbGroup, Word, conjugate, csv, db,
    list::{self, Band, Class, Condition, Group, Needle, Search, SortBy},
    merge::{self, Side},
    practice::{Reason, Round},
    quiz::{self, Kind, Kinds, Reply, TYPE, Task, WORD},
    stats,
};
use rusqlite::Connection;
use std::path::PathBuf;
use tempfile::TempDir;

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn entry(word: &str, reading: &str, class: &str, meanings: &[&str]) -> Entry {
    Entry {
        word: word.into(),
        reading: reading.into(),
        class: class.into(),
        meanings: strings(meanings),
        ..Entry::default()
    }
}

fn form(label: &str, value: &str, reading: &str) -> Form {
    Form {
        label: label.into(),
        value: value.into(),
        reading: reading.into(),
    }
}

fn verb(word: &str, reading: &str, kind: Transitivity, meanings: &[&str]) -> Entry {
    Entry {
        transitivity: Some(kind),
        ..entry(word, reading, "verb", meanings)
    }
}

/// Answers at 08:00:00 of days from 2027-01-01 on; `1` is right.
fn log(results: &str) -> Vec<Answer> {
    let answer = |(i, c)| Answer {
        time: Moment((20_270_101 + i as i64) * 1_000_000 + 80_000),
        item: WORD.into(),
        outcome: if c == '1' {
            Outcome::Right
        } else {
            Outcome::Wrong
        },
    };
    results.chars().enumerate().map(answer).collect()
}

fn numbered(entries: impl IntoIterator<Item = Entry>) -> Vec<Word> {
    let word = |(i, entry)| Word {
        id: 1000 + i as i64,
        entry,
        created: Moment(20_261_201_100_000 + i as i64),
        modified: 500,
        log: Vec::new(),
    };
    entries.into_iter().enumerate().map(word).collect()
}

/// "Open", "close" and more, in Latin letters.
fn verbs() -> Vec<Word> {
    let mut aku = verb(
        "AKU",
        "aku",
        Transitivity::Intransitive,
        &["open", "be free"],
    );
    aku.forms = vec![
        form("te_form", "AITE", "aite"),
        form(PAIR, "AKERU", "akeru"),
    ];
    aku.group = Some(VerbGroup::Godan);
    let mut akeru = verb("AKERU", "akeru", Transitivity::Transitive, &["open"]);
    akeru.forms = vec![form("te_form", "AKETE", "akete"), form(PAIR, "AKU", "aku")];
    akeru.sentences = vec![Sentence {
        text: "mado o akeru".into(),
        translation: "Open the window".into(),
    }];
    akeru.tags = strings(&["Lesson 10", "Lesson 2"]);
    let mut taberu = verb("TABERU", "taberu", Transitivity::Transitive, &["eat"]);
    taberu.forms = vec![form("te_form", "TABETE", "tabete")];
    taberu.note = "Daily, \"often\"".into();
    let kuu = verb("KUU", "kuu", Transitivity::Transitive, &["eat"]);
    numbered([
        aku,
        akeru,
        taberu,
        kuu,
        entry("AME", "ame", "noun", &["rain", "candy"]),
    ])
}

struct Fixture {
    folder: TempDir,
    cancel: Cancel,
}

impl Fixture {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
            cancel: Cancel::default(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    fn create(&self, name: &str, words: &[Word]) -> PathBuf {
        let path = self.path(name);
        let info = Info::new(Language::Japanese, "Book");
        db::create(&path, &info, words, &self.cancel, |_| ()).unwrap();
        path
    }

    fn open(&self, name: &str) -> Database {
        Database::open(&self.path(name)).unwrap()
    }

    fn words(&self, name: &str) -> Vec<Word> {
        self.open(name).words(&self.cancel, |_| ()).unwrap()
    }

    fn info(&self, name: &str) -> Info {
        self.open(name).info().clone()
    }

    fn sql(&self, name: &str, sql: &str) {
        Connection::open(self.path(name))
            .unwrap()
            .execute_batch(sql)
            .unwrap();
    }

    fn count(&self, name: &str, table: &str) -> i64 {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let conn = Connection::open(self.path(name)).unwrap();
        conn.query_row(&sql, [], |r| r.get(0)).unwrap()
    }
}

// The database

#[test]
fn keeps_everything() {
    let f = Fixture::new();
    let mut words = verbs();
    words[0].log = log("0110");
    words[0].log[2].outcome = Outcome::GaveUp;
    f.create("a.db", &words);
    assert_eq!(f.words("a.db"), words);
    let info = f.info("a.db");
    assert_eq!(
        (info.descript.as_str(), info.language),
        ("Book", Language::Japanese)
    );
    assert!(info.last_modify > 0 && info.last_modify == info.words_modify);
    // A new book must not look newer than one on a server.
    f.create("empty.db", &[]);
    let info = f.info("empty.db");
    assert_eq!((info.last_modify, info.words_modify), (0, 0));
    let copy = db::create(&f.path("a.db"), &info, &[], &f.cancel, |_| ());
    assert!(matches!(copy, Err(Error::FileExists)));
}

#[test]
fn adds_changes_and_deletes() {
    let f = Fixture::new();
    f.create("a.db", &[]);
    let mut messy = entry(" AME ", "", "noun", &["rain ", "", "rain", "candy"]);
    messy.tags = strings(&["a", " a", ""]);
    messy.forms = vec![form("te_form", " ", ""), form("own", "x", "")];
    let first = f.open("a.db").add(messy.clone(), &f.cancel).unwrap();
    assert_eq!(first.entry.word, "AME");
    assert_eq!(first.entry.meanings, ["rain", "candy"]);
    assert_eq!(first.entry.tags, ["a"]);
    assert_eq!(first.entry.forms, [form("own", "x", "")]);
    let second = f.open("a.db").add(messy, &f.cancel).unwrap();
    assert!(second.id > first.id);
    let before = f.info("a.db");
    let mut changed = verbs()[1].entry.clone();
    changed.note = "New".into();
    let stored = f.open("a.db").update(first.id, changed, &f.cancel).unwrap();
    let words = f.words("a.db");
    assert_eq!(
        (&words[0].entry, words[0].created),
        (&stored, first.created)
    );
    assert_eq!(words[1], second);
    // The times grow even within one second.
    let after = f.info("a.db");
    assert!(after.last_modify > before.last_modify && after.words_modify > before.words_modify);
    f.open("a.db")
        .record(first.id, &[(WORD, Outcome::Right)], &f.cancel)
        .unwrap();
    f.open("a.db").delete(first.id, &f.cancel).unwrap();
    assert_eq!(f.words("a.db"), [second]);
    for table in ["word_forms", "sentences", "tags", "practice"] {
        let left = i64::from(table == "word_forms" || table == "tags");
        assert_eq!(f.count("a.db", table), left, "{table}");
    }
    let missing = f.open("a.db").delete(first.id, &f.cancel);
    assert!(matches!(missing, Err(Error::NotFound)));
}

#[test]
fn records_answers_without_touching_the_words() {
    let f = Fixture::new();
    let words = verbs();
    f.create("a.db", &words);
    let before = f.info("a.db");
    let items = [(WORD, Outcome::Right), ("te_form", Outcome::Wrong)];
    let first = f.open("a.db").record(1000, &items, &f.cancel).unwrap();
    let second = f.open("a.db").record(1000, &items, &f.cancel).unwrap();
    assert_eq!(first[0].time, first[1].time);
    assert!(second[0].time > first[0].time);
    let word = &f.words("a.db")[0];
    let all: Vec<_> = first.iter().chain(&second).cloned().collect();
    // Within one question, the order does not matter.
    assert_eq!(word.log.len(), 4);
    assert!(all.iter().all(|a| word.log.contains(a)));
    assert_eq!(stats::questions(word), 2);
    let after = f.info("a.db");
    assert_eq!(after.words_modify, before.words_modify);
    assert!(after.last_modify > before.last_modify);
    f.open("a.db").clear_practice(&f.cancel).unwrap();
    let cleared = f.info("a.db");
    assert!(cleared.practice_clear >= second[0].time);
    assert_eq!(cleared.words_modify, before.words_modify);
    assert_eq!(f.count("a.db", "practice"), 0);
    // An answer in the same second must not count as cleared.
    let next = f.open("a.db").record(1000, &items, &f.cancel).unwrap();
    assert!(next[0].time > cleared.practice_clear);
    let missing = f.open("a.db").record(1, &items, &f.cancel);
    assert!(matches!(missing, Err(Error::NotFound)));
}

#[test]
fn recognizes_files() {
    let f = Fixture::new();
    f.create("a.db", &verbs());
    f.sql("a.db", "UPDATE db_info SET version = 2, language = 'xx'");
    assert!(matches!(
        Database::open(&f.path("a.db")),
        Err(Error::TooNew(2))
    ));
    assert_eq!(db::probe(&f.path("a.db")).unwrap().unwrap().version, 2);
    f.create("b.db", &[]);
    f.sql("b.db", "UPDATE db_info SET name = 'Easy Health Record'");
    assert!(db::probe(&f.path("b.db")).unwrap().is_none());
    std::fs::write(
        f.path("c.db"),
        "This is no database, but a long enough text.",
    )
    .unwrap();
    assert!(db::probe(&f.path("c.db")).unwrap().is_none());
    assert!(db::probe(&f.path("d.db")).is_err());
}

#[test]
fn cancelling_leaves_nothing_behind() {
    let f = Fixture::new();
    f.create("a.db", &verbs());
    let before = f.info("a.db");
    let cancel = Cancel::default();
    cancel.cancel();
    let info = Info::new(Language::Japanese, "");
    let result = db::create(&f.path("b.db"), &info, &verbs(), &cancel, |_| ());
    assert!(matches!(result, Err(Error::Cancelled)));
    let result = f
        .open("a.db")
        .import(Language::Japanese, &verbs(), true, &cancel, |_| ());
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(f.info("a.db"), before);
    assert_eq!(std::fs::read_dir(f.folder.path()).unwrap().count(), 1);
}

#[test]
fn imports_new_words_and_the_tags_of_known_ones() {
    let f = Fixture::new();
    let old = verbs();
    f.create("a.db", &old[..2]);
    let mut words = verbs();
    words[1].entry.word = " akeru ".into();
    words[1].entry.tags = strings(&["Lesson 2", "Trip"]);
    words[1].log = log("1");
    words[2].log = log("01");
    let expected = db::Imported {
        added: 3,
        skipped: 2,
        tagged: 1,
    };
    let preview = f.open("a.db").preview_import(&words, &f.cancel).unwrap();
    assert_eq!(preview, expected);
    let import = |with_log| {
        let language = Language::Japanese;
        f.open("a.db")
            .import(language, &words, with_log, &f.cancel, |_| ())
            .unwrap()
    };
    assert_eq!(import(true), expected);
    let all = f.words("a.db");
    assert_eq!(all[1].entry.tags, ["Lesson 10", "Lesson 2", "Trip"]);
    assert!(all[1].log.is_empty() && all[1].modified > old[1].modified);
    assert_eq!(all[0], old[0]);
    assert_eq!(all[2].entry, words[2].entry);
    assert_eq!(
        (all[2].created, &all[2].log),
        (words[2].created, &words[2].log)
    );
    assert!(all[2].id != words[2].id);
    // Again: there is nothing new, so the book does not count as changed.
    let before = f.info("a.db");
    assert_eq!(import(true).added, 0);
    assert_eq!(f.info("a.db"), before);
    let other = f
        .open("a.db")
        .import(Language::English, &words, true, &f.cancel, |_| ());
    assert!(matches!(other, Err(Error::OtherLanguage)));
    f.create("b.db", &[]);
    let language = Language::Japanese;
    f.open("b.db")
        .import(language, &words, false, &f.cancel, |_| ())
        .unwrap();
    assert_eq!(f.count("b.db", "practice"), 0);
}

// Merging

struct Sides {
    f: Fixture,
}

impl Sides {
    /// Two devices with the same words, and different answers after that.
    fn new() -> Self {
        let f = Fixture::new();
        let mut words = verbs();
        words[0].log = log("01");
        f.create("local.db", &words);
        std::fs::copy(f.path("local.db"), f.path("remote.db")).unwrap();
        Self { f }
    }

    fn answer(&self, name: &str, id: i64, time: i64) {
        self.f.sql(
            name,
            &format!(
                "INSERT INTO practice VALUES ({id}, {time}, 'word', 1);
                UPDATE db_info SET last_modify = last_modify + 1"
            ),
        );
    }

    fn merge(&self, words: Side, renew: bool) -> merge::Merged {
        let out = self.f.path("out.db");
        let _ = std::fs::remove_file(&out);
        let (local, remote) = (self.f.path("local.db"), self.f.path("remote.db"));
        merge::merge(&local, &remote, &out, words, renew).unwrap()
    }

    fn times(&self, id: i64) -> Vec<i64> {
        let words = self.f.words("out.db");
        let word = words.iter().find(|w| w.id == id);
        word.map_or(Vec::new(), |w| w.log.iter().map(|a| a.time.0).collect())
    }
}

#[test]
fn merges_the_answers_of_both_sides() {
    let s = Sides::new();
    s.answer("local.db", 1000, 20_270_105_080_000);
    s.answer("remote.db", 1000, 20_270_106_080_000);
    s.answer("remote.db", 1001, 20_270_106_080_000);
    let merged = s.merge(Side::Local, false);
    assert!(!merged.same_as_local && !merged.same_as_remote);
    assert_eq!(s.times(1000).len(), 4);
    assert_eq!(s.times(1001).len(), 1);
    let (local, remote) = (s.f.info("local.db"), s.f.info("remote.db"));
    let out = s.f.info("out.db");
    assert!(out.last_modify > local.last_modify.max(remote.last_modify));
    assert_eq!(out.words_modify, local.words_modify);
    assert_eq!(
        (merged.last_modify, merged.words_modify),
        (out.last_modify, out.words_modify)
    );
    // Merging again changes nothing any more.
    std::fs::copy(s.f.path("out.db"), s.f.path("local.db")).unwrap();
    let again = s.merge(Side::Local, false);
    assert!(again.same_as_local && !again.same_as_remote);
    assert_eq!(s.f.info("out.db"), out);
}

#[test]
fn copies_a_side_that_has_everything() {
    let s = Sides::new();
    s.answer("remote.db", 1000, 20_270_106_080_000);
    let merged = s.merge(Side::Local, false);
    assert!(!merged.same_as_local && merged.same_as_remote);
    assert_eq!(s.f.info("out.db"), s.f.info("remote.db"));
    assert_eq!(s.f.words("out.db"), s.f.words("remote.db"));
    // When older words win, both sides have to be written.
    let merged = s.merge(Side::Local, true);
    assert!(!merged.same_as_local && !merged.same_as_remote);
    assert!(merged.words_modify > s.f.info("remote.db").words_modify);
}

#[test]
fn answers_of_deleted_words_are_dropped() {
    let s = Sides::new();
    s.f.open("local.db").delete(1001, &s.f.cancel).unwrap();
    s.answer("remote.db", 1001, 20_270_106_080_000);
    s.answer("remote.db", 1002, 20_270_106_080_000);
    let merged = s.merge(Side::Local, false);
    assert!(!merged.same_as_local && !merged.same_as_remote);
    assert_eq!(s.f.words("out.db").len(), 4);
    assert_eq!(s.times(1002).len(), 1);
    assert_eq!(s.f.count("out.db", "practice"), 3);
    // The other way round, the word stays with all its answers.
    s.merge(Side::Remote, false);
    assert_eq!(s.times(1001).len(), 1);
}

#[test]
fn cleared_answers_do_not_come_back() {
    let s = Sides::new();
    s.answer("remote.db", 1001, 20_270_103_080_000);
    s.f.sql(
        "local.db",
        "DELETE FROM practice;
        UPDATE db_info SET practice_clear = 20270103120000, last_modify = last_modify + 5",
    );
    for words in [Side::Local, Side::Remote] {
        let merged = s.merge(words, false);
        assert!(merged.same_as_local && !merged.same_as_remote, "{words:?}");
        assert_eq!(s.f.count("out.db", "practice"), 0);
        assert_eq!(
            s.f.info("out.db").practice_clear,
            Moment(20_270_103_120_000)
        );
    }
    s.answer("remote.db", 1001, 20_270_104_080_000);
    s.merge(Side::Remote, false);
    assert_eq!(s.times(1001), [20_270_104_080_000]);
}

#[test]
fn different_languages_are_different_books() {
    let s = Sides::new();
    s.f.sql("remote.db", "UPDATE db_info SET language = 'en'");
    let (local, remote) = (s.f.path("local.db"), s.f.path("remote.db"));
    let result = merge::merge(&local, &remote, &s.f.path("out.db"), Side::Local, false);
    assert!(matches!(result, Err(Error::OtherLanguage)));
    assert!(!s.f.path("out.db").exists());
}

// Questions

fn write(meaning: &str, hint: Option<Transitivity>, extra: Option<&'static str>) -> Task {
    Task::Write {
        meaning: meaning.into(),
        hint,
        extra,
    }
}

fn reply(word: &str, form: &str) -> Reply {
    Reply {
        word: word.into(),
        form: form.into(),
        ..Reply::default()
    }
}

/// The results in the order of the items: `1` is right, `0` wrong and `-` given up.
fn grade(words: &[Word], id: usize, task: &Task, reply: Option<&Reply>) -> (String, quiz::Verdict) {
    let verdict = quiz::grade(words, &words[id], task, reply);
    let sign = |o: &Outcome| match o {
        Outcome::Right => '1',
        Outcome::Wrong => '0',
        Outcome::GaveUp => '-',
    };
    (
        verdict.items.iter().map(|(_, o)| sign(o)).collect(),
        verdict,
    )
}

#[test]
fn grades_what_was_written() {
    let words = verbs();
    let task = write("eat", None, Some("te_form"));
    for (word, form, expected) in [
        ("TABERU", "TABETE", "11"),
        (" taberu\u{3000}", "tabete", "11"),
        ("taberu", "tabeta", "10"),
        ("nomu", "tabete", "01"),
        ("", "", "00"),
        // A synonym without this form.
        ("kuu", "anything", "11"),
    ] {
        let (result, verdict) = grade(&words, 2, &task, Some(&reply(word, form)));
        assert_eq!(result, expected, "{word} {form}");
        assert_eq!(verdict.is_right(), expected == "11");
        assert_eq!(
            verdict.is_partly_right(),
            expected.contains('0') && expected.contains('1')
        );
        let (answer, synonym) = if word == "kuu" { (3, 2) } else { (2, 3) };
        assert_eq!(verdict.answer, words[answer].id);
        assert_eq!(verdict.synonyms, [words[synonym].id]);
    }
    let (result, verdict) = grade(&words, 2, &task, None);
    assert_eq!(result, "--");
    assert!(verdict.has_given_up() && !verdict.is_partly_right());
    // There is no other verb, so it must stay empty.
    let task = write("eat", None, Some(PAIR));
    assert_eq!(grade(&words, 2, &task, Some(&reply("taberu", " "))).0, "11");
    assert_eq!(grade(&words, 2, &task, Some(&reply("taberu", "x"))).0, "10");
    let mut typed = reply("taberu", "");
    typed.transitivity = Some(Transitivity::Transitive);
    let task = write("eat", None, Some(TYPE));
    assert_eq!(grade(&words, 2, &task, Some(&typed)).0, "11");
    typed.transitivity = None;
    assert_eq!(grade(&words, 2, &task, Some(&typed)).0, "10");
}

#[test]
fn a_hint_excludes_the_other_verb() {
    let words = verbs();
    let hint = Some(Transitivity::Transitive);
    let task = write("open", hint, Some("te_form"));
    let (result, verdict) = grade(&words, 1, &task, Some(&reply("aku", "akete")));
    assert_eq!((result.as_str(), verdict.other), ("01", Some(1000)));
    assert_eq!(verdict.answer, 1001);
    let (result, verdict) = grade(&words, 1, &task, Some(&reply("akeru", "akete")));
    assert_eq!((result.as_str(), verdict.other), ("11", None));
    // Without the hint, it would be a synonym with its own forms.
    let task = write("open", None, Some("te_form"));
    assert_eq!(grade(&words, 1, &task, Some(&reply("aku", "aite"))).0, "11");
}

#[test]
fn grades_pairs_and_choices() {
    let words = verbs();
    assert_eq!(
        grade(&words, 0, &Task::Pair, Some(&reply("", "akeru"))).0,
        "1"
    );
    assert_eq!(
        grade(&words, 0, &Task::Pair, Some(&reply("", "aku"))).0,
        "0"
    );
    let (result, verdict) = grade(&words, 0, &Task::Pair, None);
    assert_eq!((result.as_str(), verdict.items[0].0), ("-", PAIR));
    let task = Task::Choose {
        options: strings(&["eat", "rain", "candy"]),
    };
    for (chosen, expected) in [(vec![1, 2], "1"), (vec![1], "0"), (vec![0, 1, 2], "0")] {
        let reply = Reply {
            chosen: chosen.into_iter().collect(),
            ..Reply::default()
        };
        assert_eq!(grade(&words, 4, &task, Some(&reply)).0, expected);
    }
}

fn random(mut seed: u64) -> impl FnMut() -> f64 {
    move || {
        seed = seed * 16807 % 2_147_483_647;
        seed as f64 / 2_147_483_647.0
    }
}

fn questions(words: &[Word], language: Language, kinds: Kinds) -> Vec<quiz::Question> {
    let mut random = random(42);
    let mut round = Round::default();
    let mut next = || {
        let today = Date(20270110);
        let q = quiz::next(words, words, language, kinds, &round, today, &mut random)?;
        round.note(q.id);
        Some(q)
    };
    (0..600).filter_map(|_| next()).collect()
}

const PAIRS: Kinds = Kinds {
    write: false,
    choose: false,
    pair: true,
};

#[test]
fn asks_only_what_the_word_has() {
    let words = verbs();
    let all = questions(&words, Language::Japanese, Kinds::default());
    assert_eq!(all.len(), 600);
    let mut extras = [0; 3];
    let mut pairs = 0;
    for q in &all {
        assert_eq!(q.reason, Reason::New);
        let entry = &words[(q.id - 1000) as usize].entry;
        match &q.task {
            Task::Pair => {
                pairs += 1;
                assert!(q.id <= 1001);
            }
            Task::Choose { options } => {
                assert!(entry.meanings.iter().all(|m| options.contains(m)));
                assert_eq!(options.len(), entry.meanings.len() + 3);
            }
            Task::Write {
                meaning,
                hint,
                extra,
            } => {
                assert!(entry.meanings.contains(meaning));
                assert_eq!(*hint, entry.transitivity.filter(|_| meaning == "open"));
                assert!(hint.is_none() || *extra != Some(TYPE));
                assert_eq!(extra.is_none(), q.id == 1004);
                assert!(*extra != Some("te_form") || entry.form("te_form").is_some());
                for (i, item) in ["te_form", PAIR, TYPE].into_iter().enumerate() {
                    extras[i] += usize::from(*extra == Some(item));
                }
            }
        }
    }
    assert!(
        pairs > 40 && extras.iter().all(|n| *n > 20),
        "{pairs} {extras:?}"
    );
    let pairs = questions(&words, Language::Japanese, PAIRS);
    assert!(pairs.iter().all(|q| q.task == Task::Pair));
    assert!(questions(&words[2..], Language::Japanese, PAIRS).is_empty());
    // English has no such pairs.
    let english = questions(&words, Language::English, PAIRS);
    assert_eq!(english.len(), 600);
    assert!(english.iter().all(|q| q.task != Task::Pair));
    assert_eq!(Kind::of(Language::Other).len(), 2);
}

// Conjugation

#[test]
fn suggests_japanese_forms() {
    let mut count = 0;
    let lines = include_str!("data/conjugation.txt").lines();
    for line in lines.filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let (word, forms) = line.split_once(':').unwrap();
        let [word, reading, group] = word.split(',').collect::<Vec<_>>()[..] else {
            panic!("{line}");
        };
        let (values, readings) = forms.split_once('/').unwrap();
        let class = if VerbGroup::from_key(group).is_some() {
            "verb"
        } else {
            group
        };
        let entry = Entry {
            group: VerbGroup::from_key(group),
            ..entry(word, reading, class, &[])
        };
        let labels = Language::Japanese.forms(class);
        let found = conjugate::suggest(&entry);
        let mut readings = readings.split(',');
        for (label, value) in labels.iter().zip(values.split(',')) {
            let found = found.iter().find(|s| s.label == *label);
            assert_eq!(found.map_or("", |s| &s.value), value, "{line}");
            let reading = readings.next().unwrap_or_default();
            assert_eq!(found.map_or("", |s| &s.reading), reading, "{line}");
        }
        count += 1;
    }
    assert_eq!(count, 26);
}

// The list

fn names(groups: &[(Group, Vec<&Word>)]) -> Vec<String> {
    let name = |(_, words): &(_, Vec<&Word>)| {
        let words = words.iter().map(|w| w.entry.word.as_str());
        words.collect::<Vec<_>>().join(" ")
    };
    groups.iter().map(name).collect()
}

fn initials(language: Language, words: &[(&str, &str)]) -> (Vec<Option<char>>, Vec<String>) {
    let words = numbered(words.iter().map(|(w, r)| entry(w, r, "noun", &["x"])));
    let groups = list::arrange(&words, language, SortBy::Word, false);
    let initial = |g: &(Group, _)| match g.0 {
        Group::Initial(c) => c,
        _ => panic!(),
    };
    (groups.iter().map(initial).collect(), names(&groups))
}

#[test]
fn sorts_by_word() {
    let (heads, words) = initials(
        Language::English,
        &[
            ("run", ""),
            ("Apple", ""),
            ("7up", ""),
            ("ant", ""),
            ("Run", ""),
        ],
    );
    assert_eq!(heads, [Some('A'), Some('R'), None]);
    assert_eq!(words, ["ant Apple", "run Run", "7up"]);
    // ka, ga, ki, small tsu before tsu, n, and a word that has no reading.
    let (heads, words) = initials(
        Language::Japanese,
        &[
            ("ki", "\u{304d}"),
            ("gasa", "\u{304c}\u{3055}"),
            ("kasa", "\u{30ab}\u{30b5}"),
            ("kasu", "\u{304b}\u{3059}"),
            ("n", "\u{3093}"),
            ("do", "\u{3069}"),
            ("\u{96e8}", ""),
        ],
    );
    let rows = ['\u{304b}', '\u{305f}', '\u{308f}'];
    assert_eq!(heads[..3], rows.map(Some));
    assert_eq!(heads[3], None);
    assert_eq!(words[0], "kasa gasa kasu ki");
    let (heads, words) = initials(
        Language::Other,
        &[
            ("\u{c9}lan", ""),
            ("eta", ""),
            ("\u{b098}\u{bb34}", ""),
            ("\u{ac00}\u{b2e4}", ""),
            ("\u{ac01}", ""),
        ],
    );
    assert_eq!(heads, [Some('E'), Some('\u{3131}'), Some('\u{3134}')]);
    assert_eq!(words[..2], ["\u{c9}lan eta", "\u{ac00}\u{b2e4} \u{ac01}"]);
}

#[test]
fn sorts_by_other_columns() {
    let mut words = verbs();
    words[0].log = log("0");
    words[1].log = log("1");
    words[2].log = log("1111");
    words[4].created = Moment(20_270_102_000_000);
    let arrange = |by, down| list::arrange(&words, Language::Japanese, by, down);
    let classes = arrange(SortBy::Class, false);
    assert_eq!(names(&classes), ["AKU", "AKERU KUU TABERU", "AME"]);
    assert_eq!(
        classes[0].0,
        Group::Class(Class::Verb(Transitivity::Intransitive))
    );
    assert_eq!(classes[2].0, Group::Class(Class::Other("noun".into())));
    let skills = arrange(SortBy::Skill, false);
    assert_eq!(names(&skills), ["AME KUU", "AKU", "AKERU", "TABERU"]);
    let bands = [Band::New, Band::Weak, Band::Known, Band::Firm];
    assert!(skills.iter().map(|g| &g.0).eq(&bands.map(Group::Band)));
    assert_eq!(
        names(&arrange(SortBy::Skill, true)),
        ["TABERU", "AKERU", "AKU", "AME KUU"]
    );
    let months = arrange(SortBy::Created, true);
    assert_eq!(names(&months), ["AME", "KUU TABERU AKERU AKU"]);
    assert_eq!(months[0].0, Group::Month(202701));
}

#[test]
fn filters_and_searches() {
    let mut words = verbs();
    words[0].log = log("0");
    words[2].log = log("1111");
    let filter = |text: &str| {
        let needle = Needle::new(text);
        let words = words.iter().filter(|w| needle.matches(w));
        words.map(|w| w.id - 1000).collect::<Vec<_>>()
    };
    assert_eq!(filter(" "), [0, 1, 2, 3, 4]);
    assert_eq!(filter("AKETE"), [1]);
    assert_eq!(filter("lesson 1"), [1]);
    assert_eq!(filter("eat"), [2, 3]);
    // The quick filter does not look at sentences and notes.
    assert!(filter("window").is_empty());
    let search = |search: Search| {
        let words = words.iter().filter(|w| search.matches(w, Date(20270105)));
        words.map(|w| w.id - 1000).collect::<Vec<_>>()
    };
    let content = |text| Search {
        content: Some(Needle::new(text)),
        ..Search::default()
    };
    assert_eq!(search(content("window")), [1]);
    assert_eq!(search(content("often")), [2]);
    let condition = |condition| Search {
        condition: Some(condition),
        ..Search::default()
    };
    assert_eq!(search(condition(Condition::New)), [1, 3, 4]);
    assert_eq!(search(condition(Condition::Weak)), [0]);
    assert_eq!(search(condition(Condition::Due)), [0]);
    let mut both = Search {
        classes: Some(strings(&["noun"])),
        tags: Some(strings(&["Lesson 2"])),
        ..Search::default()
    };
    assert!(search(both.clone()).is_empty());
    both.any = true;
    assert_eq!(search(both), [1, 4]);
    let created = Search {
        created: Some((Date(20261201), Date(20261201))),
        ..Search::default()
    };
    assert_eq!(search(created).len(), 5);
}

#[test]
fn suggests_tags() {
    let mut words = verbs();
    words[4].entry.tags = strings(&["Lesson 10", "Trip"]);
    assert_eq!(list::tags(&words), ["Lesson 2", "Lesson 10", "Trip"]);
    let suggest = |given: &[&str], typed| list::suggest_tags(&words, &strings(given), typed);
    assert_eq!(suggest(&[], ""), ["Lesson 10", "Trip", "Lesson 2"]);
    assert_eq!(suggest(&["Trip"], "LESS"), ["Lesson 10", "Lesson 2"]);
    assert_eq!(list::split_tags(" a,b\u{3001}\u{ff0c}a "), ["a", "b"]);
}

#[test]
fn summarizes() {
    let mut words = verbs();
    words[0].log = log("0");
    words[1].log = log("1");
    words[2].log = log("0");
    let (all, classes) = stats::summarize(&words, Language::Japanese, Date(20270102));
    assert_eq!((all.words, all.practiced, all.due), (5, 3, 2));
    assert!((all.skill().unwrap() - 2.0 / 9.0).abs() < 1e-9);
    assert_eq!(classes.len(), 3);
    assert_eq!((classes[1].1.words, classes[1].1.due), (3, 1));
    assert_eq!(classes[2].1.skill(), None);
    let weakest = stats::weakest(&words);
    assert_eq!(
        weakest.iter().map(|(w, _)| w.id).collect::<Vec<_>>(),
        [1000, 1002]
    );
}

#[test]
fn exports_csv() {
    let mut words = verbs();
    words[1].log = log("1");
    let header = std::array::from_fn(|i| format!("h{i}"));
    let mut out = Vec::new();
    csv::write(&mut out, &words[1..3], &header, |key| format!("<{key}>")).unwrap();
    let text = String::from_utf8(out).unwrap();
    let lines: Vec<_> = text.split("\r\n").collect();
    assert!(lines[0].starts_with("\u{feff}\"h0\",\"h1\"") && lines[0].ends_with("\"h12\""));
    let expected = [
        "AKERU",
        "akeru",
        "<verb>",
        "<transitive>",
        "",
        "open",
        "<te_form>: AKETE (akete)\n<transitive_pair>: AKU (aku)",
        "mado o akeru (Open the window)",
        "",
        "Lesson 10\nLesson 2",
        "2026-12-01",
        "1",
        "67%",
    ];
    assert_eq!(lines[1], expected.map(|c| format!("\"{c}\"")).join(","));
    assert!(lines[2].contains("\"Daily, \"\"often\"\"\"") && lines[2].ends_with("\"0\",\"\""));
    assert_eq!(lines[3..], [""]);
}
