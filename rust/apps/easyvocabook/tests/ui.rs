//! Drives the real user interface without a screen.

mod common;

use common::{
    Fixture,
    cloud::{Cloud, browse},
    id, run_sql, words,
};
use easyvocabook::{
    settings::{Appearance, Settings},
    sync::{
        Config, Method,
        config::{Ftp, Tls},
        oauth,
        secret::Place,
    },
    ui::{self, AppView, Command, Tab},
    vocab::{
        Cancel, Database, Entry, Language, Outcome, PAIR, Transitivity, VerbGroup, Word,
        practice::Reason,
        quiz::{MEANING, Question, TYPE, Task, WORD},
    },
};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ElementId, Entity, MouseButton, TestAppContext, Window,
    base::Root,
    component::{ActiveTheme as _, WindowExt as _},
    point, px, size,
    test::{ElementSnapshot, TestEventExt as _, TestQueryExt as _, TestWindowExt as _},
};
use std::{path::PathBuf, time::Duration};

struct Ui<'a> {
    cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
    app: Entity<AppView>,
    fixture: Fixture,
}

const WIDE: f32 = 1000.;
const NARROW: f32 = 420.;

impl<'a> Ui<'a> {
    fn new(width: f32, fixture: Fixture, cx: &'a mut TestAppContext) -> Self {
        cx.update(|cx| {
            ui::init(Some("en"), cx);
            cx.set_reduce_motion(true);
        });
        let paths = fixture.paths.clone();
        let mut app = None;
        let window = cx.open_window(size(px(width), px(700.)), |window, cx| {
            let view = cx.new(|cx| AppView::new(paths, window, cx));
            // The keyring of whoever runs the tests is none of our business.
            view.update(cx, |app, _| {
                app.secrets = app.secrets.clone().without_system()
            });
            app = Some(view.clone());
            Root::new(view, window, cx)
        });
        let mut ui = Self {
            cx,
            window: window.into(),
            app: app.unwrap(),
            fixture,
        };
        ui.settle();
        ui
    }

    /// Opens the words of a book.
    fn open(name: &'static str, cx: &'a mut TestAppContext) -> Self {
        let mut ui = Self::new(WIDE, Fixture::sample(), cx);
        ui.click(name).press("ctrl-2");
        ui
    }

    fn settle(&mut self) {
        for _ in 0..3 {
            self.cx.run_until_parked();
            self.cx.executor().advance_clock(Duration::from_millis(400));
            self.cx.run_until_parked();
            self.window(|window, cx| window.render_frame(cx));
        }
    }

    fn window<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.cx
            .update_window(self.window, |_, window, cx| f(window, cx))
            .unwrap()
    }

    fn click(&mut self, id: impl Into<ElementId>) -> &mut Self {
        self.window(|window, cx| window.click(id, cx));
        self.settle();
        self
    }

    fn double_click(&mut self, id: impl Into<ElementId>) -> &mut Self {
        self.window(|window, cx| window.double_click(id, cx));
        self.settle();
        self
    }

    fn press(&mut self, key: &str) -> &mut Self {
        self.window(|window, cx| window.press(key, cx));
        self.settle();
        self
    }

    fn input(&mut self, text: &str) -> &mut Self {
        self.window(|window, cx| window.input(text, cx));
        self.settle();
        self
    }

    fn fill(&mut self, id: &'static str, text: &str) -> &mut Self {
        self.click(id).press("ctrl-a").input(text)
    }

    /// Clicks the middle of the element that a screen reader would call `label`.
    fn click_label(&mut self, label: &str) -> &mut Self {
        self.window(|window, cx| {
            let place = window.find_by_label(label).bounds().center();
            window.pointer_move(place, None, cx);
            window.pointer_down(place, MouseButton::Left, cx);
            window.pointer_up(place, MouseButton::Left, cx);
        });
        self.settle();
        self
    }

    /// Runs a command of the menu behind the three dots.
    fn menu(&mut self, label: &str) -> &mut Self {
        self.click("book-more").click_label(label)
    }

    /// Holds the bar at the right edge of a narrow window, and moves it once.
    fn drag_scrollbar(&mut self, from: f32, to: f32) {
        let right = self.window(|window, _| window.viewport_size().width);
        let place = |y| point(right - px(6.), px(y));
        let left = MouseButton::Left;
        self.window(|window, cx| {
            window.pointer_move(place(from), None, cx);
            window.pointer_down(place(from), left, cx);
        });
        self.settle();
        self.window(|window, cx| window.pointer_move(place(to), Some(left), cx));
        self.settle();
        self.window(|window, cx| window.pointer_up(place(to), left, cx));
        self.settle();
    }

    fn find(&mut self, id: impl Into<ElementId>) -> Option<ElementSnapshot> {
        self.window(|window, _| window.try_find(id))
    }

    fn enabled(&mut self, id: &'static str) -> bool {
        self.find(id).expect(id).disabled() != Some(true)
    }

    fn has_dialog(&mut self) -> bool {
        self.window(|window, cx| window.has_active_dialog(cx))
    }

    fn has_sheet(&mut self) -> bool {
        self.window(|window, cx| window.has_active_sheet(cx))
    }

    fn title(&mut self) -> String {
        self.app.read_with(self.cx, |app, _| app.title())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.fixture.path(name)
    }

    /// What is in the file, not on the screen.
    fn saved(&self, name: &str) -> Vec<Word> {
        let database = Database::open(&self.path(name)).unwrap();
        database.words(&Cancel::default(), |_| {}).unwrap()
    }

    /// The word that has been added last.
    fn added(&self, name: &str) -> Entry {
        let words = self.saved(name);
        let last = words.iter().max_by_key(|w| w.id);
        last.expect("nothing was added").entry.clone()
    }

    /// Reads something from the program.
    fn app<R>(&mut self, f: impl FnOnce(&mut AppView) -> R) -> R {
        let app = self.app.clone();
        self.window(|_, cx| app.update(cx, |app, _| f(app)))
    }

    fn tab(&mut self) -> Tab {
        self.app(|app| app.book.as_ref().unwrap().tab)
    }

    fn run(&mut self, command: Command) -> &mut Self {
        let app = self.app.clone();
        self.window(|window, cx| app.update(cx, |app, cx| app.run(command, window, cx)));
        self.settle();
        self
    }

    /// The number of the word in the question.
    fn asked(&mut self) -> Option<i64> {
        self.app(|app| app.book.as_mut()?.quiz_mut()?.asked())
    }

    fn is_answered(&mut self) -> bool {
        self.app(|app| {
            let page = app.book.as_mut().unwrap().quiz_mut().unwrap();
            page.is_answered()
        })
    }

    fn result(&mut self) -> Option<String> {
        self.app(|app| app.book.as_mut()?.quiz_mut()?.result())
    }

    /// Asks about the word at this place of the book.
    fn ask(&mut self, place: usize, task: Task) -> &mut Self {
        let app = self.app.clone();
        self.window(|window, cx| {
            app.update(cx, |app, cx| {
                app.next_question(window, cx);
                let page = app.book.as_mut().unwrap().quiz_mut().unwrap();
                page.question = Some(Question {
                    id: id(place),
                    reason: Reason::Review,
                    task,
                });
                app.focus_page(window, cx);
                cx.notify();
            });
        });
        self.settle();
        self
    }

    /// What was asked about a word since the book was made, and how it went.
    fn answers(&self, name: &str, place: usize, before: usize) -> Vec<(String, Outcome)> {
        let words = self.saved(name);
        let word = words.iter().find(|w| w.id == id(place)).unwrap();
        let new = word.log[before..].iter();
        let mut new: Vec<_> = new.map(|a| (a.item.to_string(), a.outcome)).collect();
        // The items of one question have the same time.
        new.sort_by(|a, b| b.0.cmp(&a.0));
        new
    }
}

fn row(place: usize) -> (&'static str, u64) {
    ("word", id(place) as u64)
}

fn write(meaning: &str, extra: Option<&'static str>) -> Task {
    Task::Write {
        meaning: meaning.into(),
        hint: None,
        extra,
    }
}

const JAPANESE: &str = "file:japanese.db";
const ENGLISH: &str = "file:english.db";
/// How many words these books have.
const JAPANESE_WORDS: usize = 29;
const ENGLISH_WORDS: usize = 21;

// Places in the Japanese book.
const OPEN: usize = 0;
const OPEN_IT: usize = 1;
const EAT: usize = 8;
const RAIN: usize = 14;
const CANDY: usize = 15;
const BRIDGE: usize = 16;
const CHOPSTICKS: usize = 17;

#[gpui_kit::test]
fn opens_books_by_their_state(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    assert_eq!(ui.title(), "Books");
    assert!(ui.find("create").is_none());
    for name in [
        "empty", "english", "future", "japanese", "korean", "toeic", "trip",
    ] {
        let id = ElementId::Name(format!("file:{name}.db").into());
        assert!(ui.find(id).is_some(), "{name}");
    }
    // It starts with a question at once.
    ui.click(ENGLISH);
    assert_eq!(ui.tab(), Tab::Practice);
    assert!(ui.asked().is_some());
    assert!(ui.find("submit").is_some());

    ui.click("file:future.db");
    assert_eq!(ui.title(), "future.db");
    assert!(ui.find("download").is_some());
    assert!(ui.find("create").is_none());

    ui.click("file:empty.db");
    assert_eq!(ui.title(), "[Untitled]");
    assert_eq!(ui.tab(), Tab::Words, "there is nothing to practice");
    assert!(ui.find("hint-first").is_some());
    ui.press("ctrl-1").click("to-words");
    assert_eq!(ui.tab(), Tab::Words);
}

#[gpui_kit::test]
fn only_an_untouched_book_offers_to_fetch_another(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click("file:empty.db");
    assert!(ui.find("hint-sync").is_some());
    ui.click("hint-first").input("cat");
    ui.click("meanings")
        .input("CAT")
        .click("class")
        .press("down")
        .press("enter");
    ui.click("dialog-ok").press("escape");
    assert_eq!(ui.saved("empty.db").len(), 1);
    ui.press("down").press("delete").press("enter");
    assert!(ui.saved("empty.db").is_empty());
    // The same after reading the file again.
    for _ in 0..2 {
        assert!(ui.find("hint-first").is_some());
        assert!(ui.find("hint-sync").is_none());
        ui.click(ENGLISH).click("file:empty.db");
    }
}

#[gpui_kit::test]
fn a_narrow_window_has_one_pane(cx: &mut TestAppContext) {
    let mut ui = Ui::new(NARROW, Fixture::sample(), cx);
    assert!(ui.find("back").is_none());
    ui.click(JAPANESE);
    assert!(ui.find(JAPANESE).is_none());
    ui.press("ctrl-2");
    assert!(ui.find(row(OPEN)).is_some());
    ui.press("alt-left");
    assert_eq!(ui.title(), "Books");
    assert!(ui.find(JAPANESE).is_some());
}

#[gpui_kit::test]
fn the_scrollbar_of_a_narrow_list_reaches_both_ends(cx: &mut TestAppContext) {
    let fixture = Fixture::new();
    fixture.create("many.db", "", Language::English, &words(300));
    let mut ui = Ui::new(NARROW, fixture, cx);
    ui.click("file:many.db").press("ctrl-2");
    // Sorted like texts: 99 is the last one.
    let ends = |ui: &mut Ui| [0, 99].map(|i| ui.find(row(i)).is_some());
    assert_eq!(ends(&mut ui), [true, false]);
    let top = ui.find(row(0)).unwrap().bounds().top().as_f32() - 20.;
    ui.drag_scrollbar(top, 700.);
    assert_eq!(ends(&mut ui), [false, true]);
    let window = ui.window;
    ui.cx
        .simulate_window_resize(window, size(px(NARROW - 40.), px(700.)));
    ui.settle();
    ui.drag_scrollbar(630., 0.);
    assert_eq!(ends(&mut ui), [true, false]);
}

#[gpui_kit::test]
fn creates_words_one_after_another(cx: &mut TestAppContext) {
    let mut ui = Ui::open(ENGLISH, cx);
    ui.click("create");
    assert!(!ui.enabled("dialog-ok"), "the word is missing");
    // The word has the focus.
    ui.input("umbrella");
    assert!(!ui.enabled("dialog-ok"), "the meaning is missing");
    ui.click("meanings").input("for rain");
    ui.click("class").press("down").press("enter");
    assert!(ui.enabled("dialog-ok"));
    ui.click(("form-value", 0usize)).input("umbrellas");
    // Enter adds the tag. What is only typed counts too.
    ui.click("tag").input("Lesson 20").press("enter");
    assert!(ui.has_dialog());
    ui.input("rain").click("dialog-ok");

    assert!(ui.has_dialog(), "it goes on with the next one");
    let new = ui.added("english.db");
    assert_eq!((&*new.word, &*new.class), ("umbrella", "noun"));
    assert_eq!(new.meanings, ["for rain"]);
    assert_eq!(new.form("plural").unwrap().value, "umbrellas");
    assert_eq!(new.tags, ["Lesson 20", "rain"]);

    // The class and the tags stay, and the word has the focus again.
    ui.input("coat").click("meanings").input("to wear");
    ui.click("keep-adding").click("dialog-ok");
    assert!(!ui.has_dialog());
    let new = ui.added("english.db");
    assert_eq!((&*new.word, &*new.class), ("coat", "noun"));
    assert_eq!(new.tags, ["Lesson 20", "rain"]);
    assert!(new.forms.is_empty());
    assert!(!Settings::load(&ui.fixture.paths).keep_adding);
    assert_eq!(ui.saved("english.db").len(), ENGLISH_WORDS + 2);

    ui.press("ctrl-n")
        .input("hat")
        .click("meanings")
        .input("for heads");
    ui.click("class").press("down").press("enter");
    ui.click("word").press("enter");
    assert!(!ui.has_dialog(), "only one word is added now");
    assert_eq!(ui.added("english.db").word, "hat");
}

#[gpui_kit::test]
fn fills_in_japanese_forms(cx: &mut TestAppContext) {
    let mut ui = Ui::open(JAPANESE, cx);
    ui.press("ctrl-n").input("\u{6025}\u{3050}");
    ui.click("reading").input("\u{3044}\u{305d}\u{3050}");
    ui.click("meanings").input("hurry");
    assert!(ui.find("suggest").is_none(), "there are no rules for it");
    // The second class is the verb.
    ui.click("class").press("down").press("down").press("enter");
    ui.click(("transitivity", 0usize));
    ui.click(("verb-group", 0usize));
    // What is there already stays.
    ui.click(("form-value", 0usize)).input("mine");
    ui.click("suggest").click("dialog-ok");
    let new = ui.added("japanese.db");
    assert_eq!(new.transitivity, Some(Transitivity::Intransitive));
    assert_eq!(new.group, Some(VerbGroup::Godan));
    assert_eq!(new.form("masu_form").unwrap().value, "mine");
    let te = new.form("te_form").unwrap();
    assert_eq!(te.value, "\u{6025}\u{3044}\u{3067}");
    assert_eq!(te.reading, "\u{3044}\u{305d}\u{3044}\u{3067}");
}

#[gpui_kit::test]
fn a_duplicate_can_be_merged_into_the_existing_word(cx: &mut TestAppContext) {
    let mut ui = Ui::open(JAPANESE, cx);
    let old = ui.saved("japanese.db")[RAIN].clone();
    ui.press("ctrl-n").input("\u{96e8}");
    ui.click("reading").input("\u{3042}\u{3081}");
    assert!(ui.find("modify-duplicate").is_none());
    ui.click("class").press("down").press("enter");
    ui.click("meanings").input("rainy day");
    ui.click("tag").input("Lesson 20").press("enter");
    assert!(ui.enabled("dialog-ok"), "it only warns");
    ui.click("modify-duplicate").click("dialog-ok");
    assert!(ui.has_dialog(), "it goes back to adding words");

    let words = ui.saved("japanese.db");
    assert_eq!(words.len(), JAPANESE_WORDS);
    let new = &words[RAIN];
    let mut expected = old.entry.clone();
    expected.meanings.push("rainy day".into());
    expected.tags.push("Lesson 20".into());
    assert_eq!(new.entry, expected);
    assert_eq!(new.log, old.log);

    ui.input("\u{96ea}")
        .click("meanings")
        .input("snow")
        .click("dialog-ok");
    let snow = ui.added("japanese.db");
    assert_eq!(
        (&*snow.class, &*snow.tags),
        ("noun", &["Lesson 20".to_owned()][..])
    );
}

#[gpui_kit::test]
fn modifies_and_deletes_with_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = Ui::open(JAPANESE, cx);
    let mut expected = ui.saved("japanese.db");
    // Enter shows the word, and from there it can be modified.
    ui.click(row(CANDY)).press("up").press("enter");
    assert!(ui.find("following").is_some());
    ui.click("view-modify").fill("note", "wet").press("enter");
    ui.press("escape");
    assert!(!ui.has_dialog());
    expected[RAIN].entry.note = "wet".into();
    let saved = ui.saved("japanese.db");
    expected[RAIN].modified = saved[RAIN].modified;
    assert_eq!(saved, expected, "nothing else has changed");

    ui.press("delete");
    assert!(ui.has_dialog());
    ui.press("escape");
    assert_eq!(ui.saved("japanese.db"), expected);
    ui.press("delete").press("enter");
    assert!(!ui.has_dialog());
    expected.remove(RAIN);
    assert_eq!(ui.saved("japanese.db"), expected);
    // In the filter the key is for the text.
    ui.click(row(CANDY)).press("ctrl-e").press("delete");
    assert!(!ui.has_dialog());
}

#[gpui_kit::test]
fn a_new_word_can_start_from_another_one(cx: &mut TestAppContext) {
    let mut ui = Ui::open(ENGLISH, cx);
    ui.click(row(0)).menu("Create As This");
    ui.fill("word", "desert").click("dialog-ok");
    assert!(!ui.has_dialog());
    let first = ui.saved("english.db")[0].clone();
    let copy = ui.added("english.db");
    assert_eq!(copy.word, "desert");
    assert_eq!(
        (copy.meanings, copy.forms),
        (first.entry.meanings, first.entry.forms)
    );
}

#[gpui_kit::test]
fn turns_the_pages_like_a_book(cx: &mut TestAppContext) {
    let mut ui = Ui::open(JAPANESE, cx);
    let selected = |ui: &mut Ui| ui.app(|app| app.list_page().unwrap().selected());
    ui.double_click(row(RAIN));
    assert!(ui.has_dialog());
    ui.press("right");
    assert_eq!(selected(&mut ui), Some(id(CANDY)));
    ui.click("previous")
        .press("left")
        .press("left")
        .press("left");
    assert_eq!(selected(&mut ui), Some(id(OPEN)));
    assert!(!ui.enabled("previous"));

    // All words with the same tag.
    ui.click(("tag", 0usize));
    assert!(!ui.has_dialog());
    assert_eq!(ui.title(), "Tag - \u{7b2c} 1 \u{8ab2}");
    assert!(ui.find(row(OPEN)).is_some());
    assert!(ui.find(row(RAIN)).is_none());
    ui.press("alt-left");
    assert_eq!(ui.title(), "\u{65e5}\u{6587} N4");
    assert!(ui.find(row(RAIN)).is_some());
}

#[gpui_kit::test]
fn filters_while_typing(cx: &mut TestAppContext) {
    let mut ui = Ui::open(JAPANESE, cx);
    let shown = |ui: &mut Ui| {
        let places = [BRIDGE, CHOPSTICKS, OPEN];
        places.map(|place| ui.find(row(place)).is_some())
    };
    ui.press("ctrl-e").input("\u{306f}\u{3057}");
    assert_eq!(shown(&mut ui), [true, true, false]);
    ui.press("escape");
    assert!(shown(&mut ui)[2]);
    // Katakana finds the same.
    ui.press("ctrl-e").input("\u{30cf}\u{30b7}");
    assert_eq!(shown(&mut ui), [true, true, false]);

    // A new word has to be visible.
    ui.press("ctrl-n")
        .input("\u{5098}")
        .click("meanings")
        .input("umbrella");
    ui.click("class").press("down").press("enter");
    ui.click("keep-adding").click("dialog-ok");
    let added = ui.saved("japanese.db").iter().map(|w| w.id).max().unwrap();
    let new = ui.find(("word", added as u64)).expect("the filter is off");
    assert_eq!(new.selected(), Some(true));
}

#[gpui_kit::test]
fn sorts_and_jumps_to_a_group(cx: &mut TestAppContext) {
    let mut ui = Ui::open(JAPANESE, cx);
    let first = |ui: &mut Ui| ui.app(|app| app.list_page().unwrap().content.ids().first().copied());
    assert_eq!(first(&mut ui), Some(id(OPEN)));
    ui.click(("sort", 0usize));
    assert_ne!(first(&mut ui), Some(id(OPEN)), "the other way round");
    ui.click(("sort", 0usize));
    assert_eq!(first(&mut ui), Some(id(OPEN)));

    ui.click(row(RAIN)).click("index").press("delete");
    assert!(!ui.has_dialog(), "the index hides the selection");
    ui.press("enter");
    assert!(!ui.has_dialog());
    assert!(ui.find(row(OPEN)).is_none());
    ui.click(("group", 2usize));
    let groups = ui.app(|app| app.list_page().unwrap().by_group);
    assert!(!groups);
    assert!(ui.find(row(OPEN)).is_none(), "it starts further down");
}

#[gpui_kit::test]
fn practices_what_a_search_finds(cx: &mut TestAppContext) {
    let mut ui = Ui::open(JAPANESE, cx);
    ui.press("ctrl-f");
    assert!(!ui.enabled("dialog-ok"), "there is no condition");
    ui.input("\u{306f}\u{3057}").press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(ui.title(), "Search Results - 1");
    assert!(ui.find(row(BRIDGE)).is_some());
    assert!(ui.find(row(OPEN)).is_none());
    assert!(
        ui.find("create").is_none(),
        "that belongs to the whole book"
    );

    ui.click("practice");
    for _ in 0..4 {
        let asked = ui.asked().unwrap();
        assert!([id(BRIDGE), id(CHOPSTICKS)].contains(&asked));
        ui.click("give-up").press("enter");
    }
    assert!(ui.find("quiz-view").is_none(), "this is the next question");
    ui.press("alt-left");
    assert_eq!(ui.title(), "Search Results - 1");
    let messages = ui.window(|window, cx| window.notifications(cx).len());
    assert_eq!(messages, 1, "it tells the result");
    ui.press("alt-left");
    assert_eq!(ui.title(), "\u{65e5}\u{6587} N4");
}

#[gpui_kit::test]
fn practices_with_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click(JAPANESE);
    let before = ui
        .saved("japanese.db")
        .iter()
        .map(|w| w.log.len())
        .collect::<Vec<_>>();
    ui.ask(EAT, write("eat", Some("te_form")));
    ui.input("\u{305f}\u{3079}\u{308b}").press("tab");
    ui.input("\u{305f}\u{3079}\u{3063}\u{3066}").press("enter");
    assert!(ui.is_answered());
    assert_eq!(ui.result().unwrap(), "Questions practiced: 1, right: 0");
    let expected = [
        (WORD.into(), Outcome::Right),
        ("te_form".into(), Outcome::Wrong),
    ];
    assert_eq!(ui.answers("japanese.db", EAT, before[EAT]), expected);

    // The next one, without touching the mouse.
    ui.press("enter");
    assert!(!ui.is_answered());
    assert_ne!(ui.asked(), Some(id(EAT)));

    // Of this pair the meaning says which one it is.
    let task = Task::Write {
        meaning: "open".into(),
        hint: Some(Transitivity::Transitive),
        extra: None,
    };
    ui.ask(OPEN_IT, task)
        .input("\u{958b}\u{304f}")
        .press("enter");
    let expected = [(WORD.into(), Outcome::Wrong)];
    assert_eq!(
        ui.answers("japanese.db", OPEN_IT, before[OPEN_IT]),
        expected
    );

    // The answer belongs to the verb that was shown.
    ui.ask(OPEN, Task::Pair)
        .input("\u{3042}\u{3051}\u{308b}")
        .press("enter");
    let expected = [(PAIR.into(), Outcome::Right)];
    assert_eq!(ui.answers("japanese.db", OPEN, before[OPEN]), expected);
    assert_eq!(ui.result().unwrap(), "Questions practiced: 3, right: 1");

    ui.ask(EAT, write("eat", Some(TYPE)));
    ui.input("\u{98df}\u{3079}\u{308b}")
        .click(("quiz-type", 1usize));
    ui.click("submit");
    let expected = [(WORD.into(), Outcome::Right), (TYPE.into(), Outcome::Right)];
    assert_eq!(ui.answers("japanese.db", EAT, before[EAT] + 2), expected);
}

#[gpui_kit::test]
fn chooses_meanings_with_numbers(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click(ENGLISH);
    let bank = 7;
    let word = ui.saved("english.db")[bank].clone();
    let mut options = word.entry.meanings.clone();
    assert_eq!(options.len(), 2);
    options.insert(0, "run".into());
    let task = Task::Choose { options };
    ui.ask(bank, task.clone());
    assert!(!ui.enabled("submit"), "nothing is chosen");
    // The first one is taken back.
    ui.press("1")
        .press("2")
        .press("3")
        .press("1")
        .press("enter");
    ui.press("1");
    let right = (MEANING.to_owned(), Outcome::Right);
    assert_eq!(ui.answers("english.db", bank, word.log.len()), [right]);
    ui.ask(bank, task).click(("option", 1usize)).press("enter");
    let wrong = (MEANING.to_owned(), Outcome::Wrong);
    assert_eq!(ui.answers("english.db", bank, word.log.len() + 1), [wrong]);
    assert_eq!(ui.result().unwrap(), "Questions practiced: 2, right: 1");
}

#[gpui_kit::test]
fn a_question_can_be_skipped_or_given_up(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click(JAPANESE);
    let answers = |ui: &Ui| {
        ui.saved("japanese.db")
            .iter()
            .map(|w| w.log.len())
            .sum::<usize>()
    };
    let before = answers(&ui);
    ui.click("skip");
    assert_eq!(answers(&ui), before);
    assert_eq!(ui.result(), None, "nothing was answered");
    ui.ask(EAT, write("eat", None));
    ui.press("enter");
    assert!(!ui.is_answered(), "there is nothing to submit");
    ui.click("give-up");
    assert_eq!(answers(&ui), before + 1);
    // The word can be corrected at once.
    ui.click("quiz-view").click("view-modify");
    ui.fill("note", "with chopsticks")
        .click("dialog-ok")
        .press("escape");
    assert_eq!(ui.saved("japanese.db")[EAT].entry.note, "with chopsticks");
    assert!(ui.is_answered());
    assert_eq!(ui.asked(), Some(id(EAT)));
}

#[gpui_kit::test]
fn an_answer_that_cannot_be_saved_does_not_count(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click(JAPANESE).ask(EAT, write("eat", None));
    run_sql(
        &ui.path("japanese.db"),
        "ALTER TABLE practice RENAME TO other",
    );
    ui.input("\u{305f}\u{3079}\u{308b}").press("enter");
    assert!(!ui.is_answered());
    assert_eq!(ui.result(), None);
    run_sql(
        &ui.path("japanese.db"),
        "ALTER TABLE other RENAME TO practice",
    );
    ui.press("enter");
    assert!(ui.is_answered(), "what was typed is still there");
    assert_eq!(ui.result().unwrap(), "Questions practiced: 1, right: 1");
}

#[gpui_kit::test]
fn the_kinds_of_questions_are_remembered(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click(JAPANESE);
    let asked = ui.asked();
    ui.click("kinds").press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(ui.asked(), asked, "nothing has changed");
    ui.click("kinds")
        .click("write")
        .click("choose")
        .click("pair");
    assert!(!ui.enabled("dialog-ok"), "one is needed");
    ui.click("pair").click("dialog-ok");
    let is_pair = |ui: &mut Ui| {
        ui.app(|app| {
            let page = app.book.as_mut().unwrap().quiz_mut().unwrap();
            matches!(page.question.as_ref().unwrap().task, Task::Pair)
        })
    };
    assert!(is_pair(&mut ui));
    // The cursor is in the field of the new question.
    ui.input("x").press("enter");
    assert!(ui.is_answered());
    let kinds = Settings::load(&ui.fixture.paths).questions;
    assert!(kinds.pair && !kinds.write && !kinds.choose);
    // English has no such verbs, so the choice does not leave it without questions.
    ui.click(ENGLISH);
    assert!(ui.asked().is_some());
    ui.click("kinds");
    assert!(ui.find("pair").is_none());
}

#[gpui_kit::test]
fn the_question_stays_while_the_words_are_shown(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click(JAPANESE)
        .ask(RAIN, write("rain", None))
        .input("abc");
    ui.press("ctrl-2").press("ctrl-1");
    assert_eq!(ui.asked(), Some(id(RAIN)));
    ui.press("ctrl-2")
        .click(row(CANDY))
        .press("delete")
        .press("enter");
    ui.press("ctrl-1");
    assert_eq!(ui.asked(), Some(id(RAIN)));
    ui.press("ctrl-2")
        .click(row(RAIN))
        .press("delete")
        .press("enter");
    ui.press("ctrl-1");
    assert!(ui.asked().is_some_and(|asked| asked != id(RAIN)));
}

#[gpui_kit::test]
fn shows_statistics(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.press("ctrl-g");
    assert_eq!(ui.title(), "Books");
    ui.click("file:empty.db").press("ctrl-1").press("ctrl-g");
    assert_eq!(ui.title(), "[Untitled]", "there is nothing to count");

    ui.click(JAPANESE).press("ctrl-g");
    assert_eq!(ui.title(), "Practice Statistics");
    assert!(ui.find(("summary", 0usize)).is_some());
    let weakest = ui.app(|app| {
        let page = app.book.as_ref().unwrap().stats().unwrap();
        page.weakest.iter().map(|(id, _)| *id).collect::<Vec<_>>()
    });
    assert!((1..=10).contains(&weakest.len()));
    ui.click("practice_weakest");
    assert!(weakest.contains(&ui.asked().unwrap()));
    ui.click("give-up").press("alt-left");
    assert_eq!(ui.title(), "Practice Statistics");

    ui.run(Command::ClearPractice).press("escape");
    assert!(ui.saved("japanese.db").iter().any(|w| !w.log.is_empty()));
    ui.run(Command::ClearPractice).press("enter");
    let words = ui.saved("japanese.db");
    assert_eq!(words.len(), JAPANESE_WORDS);
    assert!(words.iter().all(|w| w.log.is_empty()));
    assert!(ui.find("practice_weakest").is_none(), "none is weak now");
}

#[gpui_kit::test]
fn creates_renames_and_deletes_books(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::new(), cx);
    ui.click("empty-create").fill("file-name", "a/b");
    assert!(!ui.enabled("dialog-ok"));
    ui.fill("file-name", "first")
        .fill("file-descript", "My first");
    // English, Japanese, others.
    ui.click("file-language").press("down").press("enter");
    ui.click("dialog-ok");
    assert!(!ui.has_dialog());
    assert_eq!(ui.title(), "My first");
    let language = Database::open(&ui.path("first.db")).unwrap();
    assert_eq!(language.info().language, Language::Japanese);
    drop(language);
    // The description of a new file does not count as a change, but editing it later does.
    assert!(ui.find("hint-sync").is_some());
    ui.click("files-more")
        .click_label("Edit Description")
        .fill("file-descript", "Mine")
        .press("enter");
    assert_eq!(ui.title(), "Mine");
    assert!(ui.find("hint-sync").is_none());

    ui.click("create_file").fill("file-name", "FIRST.db");
    assert!(!ui.enabled("dialog-ok"), "the name is taken");
    ui.press("escape");

    ui.click("files-more");
    ui.press("escape");
    ui.click("select_files")
        .click("file:first.db")
        .click("delete_files");
    assert!(ui.has_dialog());
    ui.press("enter");
    assert!(!ui.path("first.db").exists());
    assert_eq!(ui.title(), "Books");
    assert!(ui.find("empty-create").is_some());
}

#[gpui_kit::test]
fn tells_about_the_program(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click("menu").click("menu-about");
    assert!(ui.has_text("About"));
    assert!(ui.find("mail").is_some());
    assert!(ui.find("website").is_some());
    ui.press("escape");
    assert!(!ui.has_sheet());
}

#[gpui_kit::test]
fn changes_the_theme(cx: &mut TestAppContext) {
    // The language is tried in tests/language.rs, since it belongs to the whole process.
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    let is_dark = |ui: &mut Ui| ui.window(|_, cx| cx.theme().mode.is_dark());
    ui.click("menu").click("menu-look");
    assert!(ui.has_text("Language and Theme"));
    ui.click("look-appearance-2");
    assert_eq!(
        Settings::load(&ui.fixture.paths).appearance,
        Appearance::Dark
    );
    assert!(is_dark(&mut ui));
    ui.click("look-appearance-1");
    assert!(!is_dark(&mut ui));

    ui.press("escape");
    assert!(!ui.has_sheet());
}

#[gpui_kit::test]
fn creates_with_a_key(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.press("ctrl-n");
    assert!(!ui.has_dialog(), "no book is open");
    ui.click(JAPANESE).press("ctrl-n");
    assert!(!ui.has_dialog(), "the practice covers the words");
    ui.press("ctrl-2").press("ctrl-n");
    assert!(ui.find("word").is_some());
    ui.press("ctrl-n").press("escape");
    assert!(!ui.has_dialog(), "there was only one dialog");
    ui.press("ctrl-1").press("ctrl-g").press("ctrl-n");
    assert!(!ui.has_dialog(), "so do the statistics");
}

#[gpui_kit::test]
fn copies_and_imports_books(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click(ENGLISH).press("ctrl-2").run(Command::SaveAs);
    ui.fill("file-name", "new").press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(ui.saved("new.db"), ui.saved("english.db"));

    ui.click("file:empty.db").run(Command::Import);
    // Takes the first file of the list.
    ui.press("enter").press("down").press("enter");
    ui.click("dialog-ok");
    assert!(ui.enabled("dialog-ok"));
    assert!(ui.saved("empty.db").is_empty(), "it asks before it starts");
    ui.press("escape");
    assert!(ui.has_dialog(), "back to the choice of the file");
    ui.click("dialog-ok").press("enter");
    assert!(!ui.has_dialog());
    let entries = |words: Vec<Word>| {
        words
            .into_iter()
            .map(|w| (w.entry, w.log))
            .collect::<Vec<_>>()
    };
    let original = entries(ui.saved("english.db"));
    assert_eq!(entries(ui.saved("empty.db")), original);

    ui.run(Command::Import);
    ui.press("enter").press("down").press("enter");
    ui.click("dialog-ok");
    assert!(!ui.enabled("dialog-ok"), "everything exists already");
    ui.press("escape").press("escape");
    assert!(!ui.has_dialog());
}

#[gpui_kit::test]
fn turns_the_tabs_with_keys(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.press("ctrl-right").click(JAPANESE);
    assert_eq!(ui.tab(), Tab::Practice, "there was nothing to turn");
    ui.ask(EAT, write("eat", None)).press("ctrl-right");
    assert_eq!(ui.tab(), Tab::Practice, "it moves the cursor in a text");
    let options = vec!["eat".into(), "drink".into()];
    ui.ask(EAT, Task::Choose { options });
    let keys = [
        ("ctrl-right", Tab::Words),
        ("ctrl-right", Tab::Words),
        ("ctrl-left", Tab::Practice),
        ("ctrl-2", Tab::Words),
        ("ctrl-1", Tab::Practice),
    ];
    for (key, expected) in keys {
        ui.press(key);
        assert_eq!(ui.tab(), expected, "{key}");
    }
    ui.press("ctrl-2")
        .press("ctrl-n")
        .press("ctrl-1")
        .press("escape");
    assert_eq!(ui.tab(), Tab::Words, "a dialog keeps the keys");
    ui.click(ENGLISH).click(JAPANESE);
    assert_eq!(ui.tab(), Tab::Practice, "it is not remembered");
}

impl Ui<'_> {
    fn has_text(&mut self, text: &str) -> bool {
        self.window(|window, _| window.try_find_by_label(text).is_some())
    }

    /// Synchronizations run outside of the simulated time.
    fn wait_for(&mut self, text: &str) -> &mut Self {
        for _ in 0..200 {
            self.settle();
            if self.has_text(text) {
                return self;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("{text} did not appear");
    }

    /// Uses a folder instead of a server.
    fn set_up_sync(&mut self) -> tempfile::TempDir {
        // The program waits for a thread that the test does not control.
        self.cx.executor().allow_parking();
        let remote = tempfile::tempdir().unwrap();
        let config = Config {
            method: Method::Ftp,
            ftp: Ftp {
                host: "nas".into(),
                user: "me".into(),
                ..Default::default()
            },
            secrets: Place::Session,
            test_folder: Some(remote.path().into()),
            ..Default::default()
        };
        let app = self.app.clone();
        self.window(|_, cx| app.update(cx, |app, _| app.settings.sync = config));
        remote
    }
}

#[gpui_kit::test]
fn synchronizes_with_a_server(cx: &mut TestAppContext) {
    let mut ui = Ui::open("file:trip.db", cx);
    let folder = ui.set_up_sync();
    let remote = folder.path().join("trip.db");
    ui.press("ctrl-y").wait_for("Password");
    ui.input("secret").press("enter").wait_until_synchronized();
    assert!(remote.exists());
    ui.press("enter");
    assert!(!ui.has_dialog());

    // Another computer has changed it, and so has this one.
    std::fs::copy(ui.path("japanese.db"), &remote).unwrap();
    run_sql(
        &remote,
        "UPDATE db_info SET last_modify = 4e9, words_modify = 4e9",
    );
    ui.click(row(0)).press("delete").press("enter");
    let count = |ui: &Ui| ui.saved("trip.db").len();
    assert_eq!(count(&ui), 5);
    // The password is still known.
    ui.click("sync").wait_for("Overwrite Local").press("escape");
    ui.wait_for("Retry");
    assert_eq!(count(&ui), 5);
    ui.click_label("Retry")
        .wait_for("Overwrite Local")
        .press("enter");
    ui.wait_until_synchronized().press("escape");
    assert!(!ui.has_dialog());
    assert_eq!(count(&ui), JAPANESE_WORDS);
    assert_eq!(ui.title(), "\u{65e5}\u{6587} N4");
    assert_eq!(ui.tab(), Tab::Words);
    assert!(ui.find(row(RAIN)).is_some(), "the new content is shown");
}

#[gpui_kit::test]
fn explains_why_it_cannot_synchronize(cx: &mut TestAppContext) {
    let mut ui = Ui::open("file:trip.db", cx);
    ui.press("ctrl-y");
    assert!(ui.has_dialog());
    ui.press("enter");
    assert!(!ui.has_dialog());
    assert!(ui.find("sync-apply").is_some(), "it leads to the options");
    ui.press("ctrl-y");
    assert!(!ui.has_dialog(), "the options are in front");
    ui.press("escape");

    let folder = ui.set_up_sync();
    drop(folder);
    ui.press("ctrl-y").wait_for("Password").input("secret");
    ui.press("enter")
        .wait_for("Retry")
        .click_label("Sync Options");
    assert!(!ui.has_dialog());
    assert!(ui.find("sync-apply").is_some());
}

#[gpui_kit::test]
fn asks_before_it_cancels(cx: &mut TestAppContext) {
    let mut ui = Ui::open("file:trip.db", cx);
    let _folder = ui.set_up_sync();
    // A server that never answers.
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let app = ui.app.clone();
    ui.window(|_, cx| {
        app.update(cx, |app, _| {
            let config = &mut app.settings.sync;
            config.test_folder = None;
            (config.ftp.host, config.ftp.port) = ("127.0.0.1".into(), port);
            config.ftp.tls = Tls::Off;
        });
    });
    ui.press("ctrl-y").wait_for("Password").input("secret");
    ui.press("enter");
    let (mut connection, _) = server.accept().unwrap();
    ui.press("enter");
    assert!(ui.has_dialog(), "Enter does not cancel");
    ui.press("escape");
    assert!(ui.has_text("Stop"));
    ui.press("escape");
    assert!(ui.has_dialog() && !ui.has_text("Stop"), "it goes on");
    ui.click_label("Cancel").click_label("Stop");
    assert!(!ui.has_dialog());
    let timeout = Some(Duration::from_secs(5));
    connection.set_read_timeout(timeout).unwrap();
    let end = std::io::Read::read(&mut connection, &mut [0; 16]);
    assert_eq!(end.unwrap(), 0, "the connection is closed at once");
}

#[gpui_kit::test]
fn sets_up_synchronization(cx: &mut TestAppContext) {
    let mut ui = Ui::open("file:trip.db", cx);
    ui.click("menu").click("menu-sync");
    assert!(!ui.enabled("sync-apply"), "nothing has changed");
    ui.click("sync-method-1").fill("sync-host", "ftp://nas");
    ui.fill("sync-user", "me").fill("sync-password", "secret");
    assert!(!ui.enabled("sync-apply"), "that is not a host name");
    ui.fill("sync-host", "nas").click("sync-tls-1");
    assert!(ui.enabled("sync-apply"));
    ui.click("sync-apply");
    let ftp = Ftp {
        host: "nas".into(),
        port: 990,
        tls: Tls::Implicit,
        user: "me".into(),
        folder: String::new(),
    };
    let saved = Settings::load(&ui.fixture.paths).sync;
    assert_eq!((saved.method, saved.ftp), (Method::Ftp, ftp));

    // There is no keyring here, so it asks what to do.
    let credentials = ui.fixture.paths.credentials.clone();
    assert!(ui.has_dialog());
    ui.click("dialog-ok");
    assert!(ui.has_dialog(), "trying again does not help");
    ui.click("keyring-1").click("dialog-ok");
    assert!(!ui.has_dialog());
    let text = std::fs::read_to_string(&credentials).unwrap();
    assert!(text.contains("secret"));
    let saved = Settings::load(&ui.fixture.paths).sync;
    assert_eq!(saved.secrets, Place::File);

    // The password of the old server goes away with it.
    ui.click("menu")
        .click("menu-sync")
        .fill("sync-host", "other");
    ui.click("sync-apply");
    let text = std::fs::read_to_string(&credentials).unwrap();
    assert!(!text.contains("secret"));
}

impl Ui<'_> {
    fn set_up_cloud(&mut self, method: Method) -> Cloud {
        self.cx.executor().allow_parking();
        let cloud = Cloud::start();
        let config = Config {
            method,
            secrets: Place::File,
            test_server: Some(cloud.address.clone()),
            ..Default::default()
        };
        let app = self.app.clone();
        self.window(|_, cx| app.update(cx, |app, _| app.settings.sync = config));
        cloud
    }

    /// Does in the browser what the user has to do.
    fn log_in(&mut self) -> &mut Self {
        self.wait_for("Open the Browser Again");
        let before = self.cx.opened_url();
        for _ in 0..200 {
            if self.enabled("dialog-ok") {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
            self.settle();
        }
        let page = self.cx.opened_url().or(before).expect("no page");
        self.click("login-copy");
        let copied = self.cx.read_from_clipboard().and_then(|c| c.text());
        assert_eq!(copied.as_ref(), Some(&page));
        assert!(browse(&page).contains("return to EasyVocaBook"));
        self
    }

    /// Messages and the title bar on Windows have a button to close them too, so this looks for
    /// the one of the dialog.
    fn wait_until_synchronized(&mut self) -> &mut Self {
        for _ in 0..200 {
            self.settle();
            let button = self.find(("sync-button", 0u64));
            if button.is_some_and(|b| b.label() == Some("Close")) {
                return self;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the synchronization did not end");
    }

    fn credentials(&self) -> String {
        std::fs::read_to_string(&self.fixture.paths.credentials).unwrap_or_default()
    }
}

#[gpui_kit::test]
fn logs_in_and_out_in_the_options(cx: &mut TestAppContext) {
    let mut ui = Ui::open("file:trip.db", cx);
    let cloud = ui.set_up_cloud(Method::Off);
    ui.click("menu").click("menu-sync").click("sync-method-3");
    cloud.state().denies = true;
    ui.click("sync-login").log_in().wait_for("Retry");
    assert!(ui.credentials().is_empty());
    cloud.state().denies = false;
    ui.click_label("Retry").log_in().wait_for("Log Out");
    assert!(!ui.has_dialog());
    assert!(ui.credentials().contains("Google 1"));
    let saved = Settings::load(&ui.fixture.paths).sync;
    assert_eq!(saved.google.account.id, "7");
    assert_eq!(saved.method, Method::Off, "that needs to be applied");

    ui.fill("sync-folder", "vocabulary").click("sync-apply");
    let saved = Settings::load(&ui.fixture.paths).sync;
    assert_eq!(saved.method, Method::Google);
    assert_eq!(saved.google.account.id, "7");
    assert_eq!(saved.google.folder, "vocabulary");
    ui.press("ctrl-y").wait_for("Retry");
    assert!(cloud.state().files.is_empty(), "it makes no folder");
    cloud.state().add_folder("vocabulary", "root");
    ui.click_label("Retry")
        .wait_until_synchronized()
        .press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(cloud.google("trip.db").len(), 1);

    ui.click("menu").click("menu-sync").click("sync-logout");
    assert!(ui.find("sync-login").is_some());
    assert!(!ui.credentials().contains("Google 1"));
    let saved = Settings::load(&ui.fixture.paths).sync;
    assert_eq!(saved.google.account.id, "");
    assert_eq!(saved.google.folder, "vocabulary");
}

#[gpui_kit::test]
fn asks_for_the_login_when_it_is_needed(cx: &mut TestAppContext) {
    let mut ui = Ui::open("file:trip.db", cx);
    let cloud = ui.set_up_cloud(Method::OneDrive);
    ui.press("ctrl-y")
        .log_in()
        .wait_until_synchronized()
        .press("enter");
    assert!(!ui.has_dialog());
    assert!(cloud.state().items.contains_key("trip.db"));
    // The login has given out the first one, and the synchronization has replaced it.
    assert!(ui.credentials().contains("Microsoft 2"));

    cloud.state().expired = true;
    ui.press("ctrl-y").wait_for("Log In with the Browser");
    cloud.state().expired = false;
    ui.press("enter")
        .log_in()
        .wait_until_synchronized()
        .press("enter");
    assert!(!ui.has_dialog());

    cloud.state().items.clear();
    ui.press("ctrl-y").wait_until_synchronized().press("enter");
    assert!(
        cloud.state().items.contains_key("trip.db"),
        "it is still logged in"
    );
}

#[gpui_kit::test]
fn only_offers_services_that_work(cx: &mut TestAppContext) {
    let mut ui = Ui::open("file:trip.db", cx);
    ui.click("menu").click("menu-sync");
    let registered = |method| oauth::is_available(&Config::default(), method);
    let count = [Method::Google, Method::OneDrive]
        .into_iter()
        .filter(|m| registered(*m));
    let count = count.count();
    assert!(ui.find("sync-method-2").is_some());
    assert_eq!(ui.find("sync-method-3").is_some(), count > 0);
    assert_eq!(ui.find("sync-method-4").is_some(), count > 1);
}
