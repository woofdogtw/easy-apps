//! Drives the real user interface without a screen.

mod common;

use common::{
    Fixture,
    cloud::{Cloud, browse},
    transactions,
};
use easycashaccount::{
    ledger::{Cancel, Database, Date, Kind, Transaction, db},
    settings::{Appearance, Settings},
    sync::{
        Config, Method,
        config::{Ftp, Tls},
        oauth,
        secret::Place,
    },
    ui::{self, AppView},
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

    /// Opens a window with a database that has five transactions.
    fn open(cx: &'a mut TestAppContext) -> Self {
        let mut ui = Self::new(WIDE, Fixture::sample(), cx);
        ui.click("file:trip.db");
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
    fn saved(&self, name: &str) -> Vec<Transaction> {
        let database = Database::open(&self.path(name)).unwrap();
        database.transactions(&Cancel::default(), |_| {}).unwrap()
    }

    fn types(&self, name: &str) -> Vec<String> {
        Database::open(&self.path(name)).unwrap().types().unwrap()
    }
}

fn row(i: usize) -> (&'static str, u64) {
    ("transaction", transactions(i + 1)[i].no as u64)
}

#[gpui_kit::test]
fn opens_files_by_their_kind(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    assert_eq!(ui.title(), "Database List");
    assert!(ui.find("create").is_none());
    for name in ["home.db", "empty.db", "trip.db", "old.db", "future.db"] {
        assert!(
            ui.find(ElementId::Name(format!("file:{name}").into()))
                .is_some()
        );
    }

    ui.click("file:trip.db");
    assert_eq!(ui.title(), "Trip to Tainan");
    assert!(ui.find(row(4)).is_some());
    assert!(ui.enabled("create"));

    ui.click("file:old.db");
    assert_eq!(ui.title(), "Before 2013 [Read Only Mode]");
    assert!(!ui.enabled("create"));
    assert!(ui.find("upgrade").is_some());

    ui.click("file:future.db");
    assert_eq!(ui.title(), "future.db");
    assert!(ui.find("download").is_some());
    assert!(ui.find("create").is_none());

    ui.click("file:empty.db");
    assert_eq!(ui.title(), "[Untitled]");
    assert!(ui.find("hint-types").is_some());
    assert!(ui.find("hint-sync").is_some(), "nothing can get lost");
    // A changed database has something to lose, even if it is empty again.
    db::stamp(&ui.fixture.paths.databases.join("empty.db"), 1).unwrap();
    ui.click("file:home.db").click("file:empty.db");
    assert!(ui.find("hint-types").is_some());
    assert!(ui.find("hint-sync").is_none());
}

#[gpui_kit::test]
fn a_narrow_window_has_one_pane(cx: &mut TestAppContext) {
    let mut ui = Ui::new(NARROW, Fixture::sample(), cx);
    assert!(ui.find("back").is_none());
    ui.click("file:home.db");
    assert!(ui.find("file:home.db").is_none());
    // The newest transaction is visible.
    assert!(ui.find(row(119)).is_some());
    assert!(ui.find(row(0)).is_none());
    ui.press("alt-left");
    assert_eq!(ui.title(), "Database List");
    assert!(ui.find("file:home.db").is_some());
}

#[gpui_kit::test]
fn the_scrollbar_of_a_narrow_list_reaches_both_ends(cx: &mut TestAppContext) {
    let mut ui = Ui::new(NARROW, Fixture::sample(), cx);
    ui.click("file:home.db");
    let ends = |ui: &mut Ui| [0, 119].map(|i| ui.find(row(i)).is_some());
    ui.drag_scrollbar(630., 0.);
    assert_eq!(ends(&mut ui), [true, false]);
    // The top of the list, where the first month is.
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
fn creates_transactions(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    ui.click("create");
    assert!(ui.has_dialog());
    ui.click("dialog-ok");
    assert!(ui.has_dialog(), "the type and the amount are missing");
    assert_eq!(ui.saved("trip.db").len(), 5);

    // The field for the type has the focus: open it and take the first one.
    ui.press("enter").press("down").press("enter");
    ui.fill("money", "12.5")
        .fill("descript", "Coffee")
        .press("enter");
    let saved = ui.saved("trip.db");
    let new = saved.iter().find(|t| t.entry.descript == "Coffee").unwrap();
    assert_eq!(new.entry.money.to_string(), "12.5");
    assert_eq!(new.entry.kind, Kind::Expense);
    assert_eq!(new.entry.date, Date::today());
    assert!(ui.has_dialog(), "it stays open for the next one");

    ui.click("keep-adding").press("escape");
    assert!(!ui.has_dialog());
    let settings = Settings::load(&ui.fixture.paths);
    assert!(!settings.keep_adding);
    assert_eq!(ui.saved("trip.db").len(), 6);
    assert!(ui.find(("transaction", new.no as u64)).is_some());
}

#[gpui_kit::test]
fn modifies_and_deletes_with_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    ui.click(row(4)).press("up").press("enter");
    assert!(ui.has_dialog());
    ui.fill("money", "7").press("enter");
    assert!(!ui.has_dialog());
    let before = transactions(5);
    let saved = ui.saved("trip.db");
    assert_eq!(saved[3].entry.money, 7.into());
    assert_eq!(saved[3].entry.descript, before[3].entry.descript);

    ui.press("delete");
    assert!(ui.has_dialog());
    ui.press("escape");
    assert_eq!(ui.saved("trip.db").len(), 5);
    ui.press("delete").press("enter");
    assert!(!ui.has_dialog());
    let left: Vec<_> = ui.saved("trip.db").iter().map(|t| t.no).collect();
    assert_eq!(left, [0, 1, 2, 4].map(|i| before[i].no));
}

#[gpui_kit::test]
fn an_untouched_description_keeps_its_lines(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    ui.double_click(row(4))
        .fill("money", "8")
        .click("dialog-ok");
    let saved = ui.saved("trip.db");
    assert_eq!(saved[4].entry.money, 8.into());
    assert_eq!(saved[4].entry.descript, "Second\nline");
}

#[gpui_kit::test]
fn read_only_files_can_only_be_viewed(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click("file:old.db").double_click(row(0));
    assert!(ui.has_dialog());
    assert!(ui.find("dialog-ok").is_none());
    ui.press("escape").press("delete");
    assert!(!ui.has_dialog());
}

#[gpui_kit::test]
fn creates_renames_merges_and_deletes_types(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    ui.click_label("Transaction Types");
    ui.click("create_type").fill("type-name", "Food");
    assert!(!ui.enabled("dialog-ok"), "the name is taken");
    ui.fill("type-name", "Garden").press("enter");
    assert!(ui.has_dialog(), "it stays open for the next one");
    assert!(!ui.enabled("dialog-ok"), "the name is empty again");
    // The field has the focus, so the next name can be typed at once.
    ui.input("Garden");
    assert!(!ui.enabled("dialog-ok"), "the name was just taken");
    ui.press("ctrl-a").input("Gifts").click("keep-adding");
    ui.click("dialog-ok");
    assert!(!ui.has_dialog());
    for name in ["Garden", "Gifts"] {
        assert!(ui.types("trip.db").contains(&name.into()));
    }
    let settings = Settings::load(&ui.fixture.paths);
    assert!(settings.keep_adding && !settings.keep_adding_types);

    // The new type is selected.
    ui.click("modify_type")
        .fill("type-name", "Presents")
        .press("enter");
    assert!(ui.types("trip.db").contains(&"Presents".into()));

    ui.click("modify_type")
        .fill("type-name", "Food")
        .press("enter");
    assert!(ui.has_dialog(), "merging has to be confirmed");
    ui.press("escape");
    assert!(ui.has_dialog(), "back to the name");
    ui.press("enter").press("enter");
    assert!(!ui.has_dialog());
    assert!(!ui.types("trip.db").contains(&"Presents".into()));

    ui.click("delete_type");
    assert!(!ui.enabled("dialog-ok"), "Food is in use");
}

#[gpui_kit::test]
fn creates_renames_and_deletes_files(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::new(), cx);
    ui.click("empty-create").fill("file-name", "a/b");
    assert!(!ui.enabled("dialog-ok"));
    ui.fill("file-name", "first")
        .fill("file-descript", "My first")
        .press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(ui.title(), "My first");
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
    assert_eq!(ui.title(), "Database List");
    assert!(ui.find("empty-create").is_some());
}

#[gpui_kit::test]
fn searches_and_goes_back(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    ui.press("ctrl-f").press("enter");
    assert!(ui.has_dialog(), "no condition is selected");
    ui.fill("find-type", "food").press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(ui.title(), "Find Result - 1");
    assert!(ui.find("create").is_none());
    assert!(ui.find(row(0)).is_some());
    assert!(ui.find(row(1)).is_none());
    ui.click("back");
    assert_eq!(ui.title(), "Trip to Tainan");
    assert!(ui.find(row(1)).is_some());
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
    assert!(!ui.has_dialog(), "no database is open");
    ui.click("file:old.db").press("ctrl-n");
    assert!(!ui.has_dialog(), "the database is read-only");
    ui.click("file:trip.db").press("ctrl-n");
    assert!(ui.find("money").is_some());
    ui.press("ctrl-n").press("escape");
    assert!(!ui.has_dialog(), "there was only one dialog");
    ui.click_label("Transaction Types").press("ctrl-n");
    assert!(ui.find("type-name").is_some());
    ui.press("escape").press("ctrl-f");
    ui.fill("find-type", "food").press("enter").press("ctrl-n");
    assert!(!ui.has_dialog(), "results cannot be changed");
}

#[gpui_kit::test]
fn keys_act_on_what_is_visible(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    ui.click(row(1)).click("month").press("delete");
    assert!(!ui.has_dialog(), "the months hide the selection");
    ui.press("enter");
    assert!(!ui.has_dialog());
    ui.click("month").press("delete");
    assert!(ui.has_dialog());
    ui.press("escape");

    // The result covers the types, so the keys must not reach them.
    ui.click_label("Transaction Types").press("ctrl-f");
    ui.fill("find-type", "food").press("enter");
    assert_eq!(ui.title(), "Find Result - 1");
    ui.press("down").press("enter");
    assert!(ui.has_dialog(), "shows the selected transaction");
}

#[gpui_kit::test]
fn shows_months_statistics_and_ranges(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click("file:home.db").click("month");
    assert!(
        ui.find(("month", 12usize)).is_some(),
        "it starts at the newest"
    );
    assert!(ui.find(("month", 0usize)).is_none());
    assert!(ui.find(row(119)).is_none());
    ui.click(("month", 5usize));
    assert!(ui.find(row(45)).is_some(), "the first one of June");
    assert!(ui.find(row(119)).is_none());
    ui.click("month");
    assert!(ui.find(("month", 5usize)).is_some());
    assert!(
        ui.find(("month", 0usize)).is_none(),
        "it starts where the list was"
    );
    ui.click("month");

    for (label, title) in [
        ("Budget", "Budget Analysis"),
        ("Grand Total", "Grand Total Analysis"),
        ("Percentage", "Percentage Analysis"),
    ] {
        ui.menu(label);
        assert_eq!(ui.title(), title);
        ui.press("alt-left");
    }

    ui.menu("Display Range").click("this-month").press("enter");
    assert!(!ui.has_dialog());
    let today = Date::today();
    let visible = transactions(120)
        .iter()
        .filter(|t| t.entry.date.year_month() == today.year_month())
        .count();
    let rows = (0..120).filter(|i| ui.find(row(*i)).is_some()).count();
    assert_eq!(rows, visible);
    ui.click("clear-range");
    assert!(ui.find(row(119)).is_some());
    ui.press("ctrl-r");
    assert!(ui.has_dialog(), "the key opens it too");
    ui.press("escape").press("ctrl-b").press("ctrl-r");
    assert!(!ui.has_dialog(), "not over the statistics");
}

#[gpui_kit::test]
fn saves_a_copy_and_imports_it(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click("file:old.db")
        .click("upgrade")
        .fill("file-name", "new")
        .press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(ui.saved("new.db").len(), 5);

    ui.click("file:empty.db")
        .menu("Import")
        .click("dialog-cancel");
    assert!(ui.saved("empty.db").is_empty());

    // Takes the first file of the list, which is home.db.
    ui.menu("Import")
        .press("enter")
        .press("down")
        .press("enter");
    ui.click("dialog-ok");
    assert!(ui.enabled("dialog-ok"));
    assert!(ui.saved("empty.db").is_empty(), "it asks before it starts");
    ui.press("escape");
    assert!(ui.has_dialog(), "back to the choice of the file");
    ui.click("dialog-ok").press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(ui.saved("empty.db"), transactions(120));

    ui.menu("Import")
        .press("enter")
        .press("down")
        .press("enter");
    ui.click("dialog-ok");
    assert!(!ui.enabled("dialog-ok"), "everything exists already");
    ui.press("escape").press("escape");
    assert!(!ui.has_dialog());
}

#[gpui_kit::test]
fn shows_statistics_with_keys(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    let keys = [
        ("ctrl-b", "Budget Analysis"),
        ("ctrl-g", "Grand Total Analysis"),
        ("ctrl-p", "Percentage Analysis"),
    ];
    ui.press("ctrl-b");
    assert_eq!(ui.title(), "Database List");
    ui.click("file:empty.db").press("ctrl-b");
    assert_eq!(ui.title(), "[Untitled]", "there is nothing to count");

    ui.click("file:trip.db");
    for (key, title) in keys {
        ui.press(key);
        assert_eq!(ui.title(), title);
    }
    ui.press("alt-left");
    assert_eq!(ui.title(), "Trip to Tainan", "they replace each other");
    ui.click_label("Transaction Types").press("ctrl-b");
    assert_eq!(ui.title(), "Budget Analysis");
    ui.press("alt-left").press("ctrl-f").press("ctrl-b");
    assert!(ui.has_dialog());
    assert_eq!(ui.title(), "Trip to Tainan");
}

#[gpui_kit::test]
fn turns_the_tabs_with_keys(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    let is_on_types = |ui: &mut Ui| {
        ui.press("ctrl-n");
        assert!(ui.has_dialog());
        let types = ui.find("type-name").is_some();
        ui.press("escape");
        types
    };
    ui.press("ctrl-right").click("file:trip.db");
    assert!(
        !is_on_types(&mut ui),
        "without a database there is nothing to turn"
    );
    ui.press("ctrl-right").press("ctrl-right");
    assert!(is_on_types(&mut ui), "it stops at the last tab");
    ui.press("ctrl-f").press("ctrl-left").press("escape");
    assert!(is_on_types(&mut ui), "a dialog keeps the keys for itself");
    ui.press("ctrl-left").press("ctrl-left");
    assert!(!is_on_types(&mut ui));

    ui.press("ctrl-p").press("ctrl-right");
    ui.press("alt-left");
    assert!(
        !is_on_types(&mut ui),
        "only the tabs of the statistics were turned"
    );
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
    let mut ui = Ui::open(cx);
    let folder = ui.set_up_sync();
    let remote = folder.path().join("trip.db");
    ui.press("ctrl-y").wait_for("Password");
    ui.input("secret").press("enter").wait_until_synchronized();
    assert!(remote.exists());
    ui.press("enter");
    assert!(!ui.has_dialog());

    // Another computer has changed it, and so has this one.
    std::fs::copy(ui.path("home.db"), &remote).unwrap();
    db::stamp(&remote, i64::from(u32::MAX)).unwrap();
    ui.click(row(0)).press("delete").press("enter");
    assert_eq!(ui.saved("trip.db").len(), 4);
    // The password is still known.
    ui.click("sync").wait_for("Overwrite Local").press("escape");
    ui.wait_for("Retry");
    assert_eq!(ui.saved("trip.db").len(), 4);
    ui.click_label("Retry")
        .wait_for("Overwrite Local")
        .press("enter");
    ui.wait_until_synchronized().press("escape");
    assert!(!ui.has_dialog());
    assert_eq!(ui.saved("trip.db").len(), 120);
    assert_eq!(ui.title(), "Household");
    assert!(ui.find(row(119)).is_some(), "the new content is shown");
}

#[gpui_kit::test]
fn explains_why_it_cannot_synchronize(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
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
    let mut ui = Ui::open(cx);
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
fn changes_the_way_of_synchronizing_with_keys(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    // The texts of the notifications cannot be read here, only how many there are.
    let toasts = |ui: &mut Ui| ui.window(|window, cx| window.notifications(cx).len());
    let saved = |ui: &Ui| Settings::load(&ui.fixture.paths).sync.method;
    ui.press("ctrl-shift-down");
    assert_eq!(toasts(&mut ui), 1, "it says that nothing is set up");
    assert_eq!(saved(&ui), Method::Off);
    let app = ui.app.clone();
    ui.window(|_, cx| {
        app.update(cx, |app, _| {
            let config = &mut app.settings.sync;
            (config.ftp.host, config.ftp.user) = ("nas".into(), "me".into());
            (config.sftp.host, config.sftp.user) = ("server".into(), "me".into());
            config.method = Method::Ftp;
        });
    });
    ui.press("ctrl-shift-down");
    assert_eq!(toasts(&mut ui), 2);
    assert_eq!(saved(&ui), Method::Sftp);
    ui.press("ctrl-shift-down");
    assert_eq!(saved(&ui), Method::Ftp, "around the end");
    ui.click("menu").click("menu-sync");
    // They also go away after a while.
    let before = toasts(&mut ui);
    ui.press("ctrl-shift-up");
    assert!(toasts(&mut ui) <= before, "not under the options");
    assert_eq!(saved(&ui), Method::Ftp);
}

#[gpui_kit::test]
fn sets_up_synchronization(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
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
        assert!(browse(&page).contains("return to EasyCashAccount"));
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
    let mut ui = Ui::open(cx);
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

    ui.fill("sync-folder", "ledger").click("sync-apply");
    let saved = Settings::load(&ui.fixture.paths).sync;
    assert_eq!(saved.method, Method::Google);
    assert_eq!(saved.google.account.id, "7");
    assert_eq!(saved.google.folder, "ledger");
    ui.press("ctrl-y").wait_for("Retry");
    assert!(cloud.state().files.is_empty(), "it makes no folder");
    cloud.state().add_folder("ledger", "root");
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
    assert_eq!(saved.google.folder, "ledger");
}

#[gpui_kit::test]
fn asks_for_the_login_when_it_is_needed(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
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
    let mut ui = Ui::open(cx);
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
