//! Drives the real user interface without a screen.

mod common;

use common::{
    Fixture,
    cloud::{Cloud, browse},
    record, records,
};
use easyhealthrecord::{
    health::{Cancel, Database, Date, Kind, Meal, Record, Records, db},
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

    /// Opens a window with a database that has five records of each kind.
    fn open(cx: &'a mut TestAppContext) -> Self {
        let mut ui = Self::new(WIDE, Fixture::sample(), cx);
        ui.click("file:dad.db");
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
    fn saved(&self, name: &str) -> Records {
        let database = Database::open(&self.path(name)).unwrap();
        database.all(&Cancel::default(), |_| {}).unwrap()
    }

    /// The record of one kind that is not one of the first five.
    fn added(&self, name: &str, kind: Kind) -> Record {
        let last = record(kind, 4).id;
        let records = self.saved(name);
        let mut new = records[kind].iter().filter(|r| r.id > last);
        new.next().expect("nothing was added").clone()
    }
}

fn row(i: usize) -> (&'static str, u64) {
    ("record", record(Kind::Weight, i).id as u64)
}

#[gpui_kit::test]
fn opens_files_by_their_kind(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    assert_eq!(ui.title(), "Database List");
    assert!(ui.find("create").is_none());
    for name in ["home.db", "empty.db", "dad.db", "old.db", "future.db"] {
        assert!(
            ui.find(ElementId::Name(format!("file:{name}").into()))
                .is_some()
        );
    }

    ui.click("file:dad.db");
    assert_eq!(ui.title(), "Dad");
    assert!(ui.find(row(4)).is_some());
    assert!(ui.enabled("create"));

    ui.click("file:old.db");
    assert_eq!(ui.title(), "Before 2015 [Read Only Mode]");
    assert!(!ui.enabled("create"));
    assert!(ui.find("upgrade").is_some());

    ui.click("file:future.db");
    assert_eq!(ui.title(), "future.db");
    assert!(ui.find("download").is_some());
    assert!(ui.find("create").is_none());

    ui.click("file:empty.db");
    assert_eq!(ui.title(), "[Untitled]");
    assert!(ui.find("hint-first").is_some());
}

#[gpui_kit::test]
fn only_an_untouched_database_offers_to_fetch_another(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click("file:empty.db");
    assert!(ui.find("hint-sync").is_some());
    ui.click("hint-first").fill("value-0", "70").press("enter");
    assert!(!ui.has_dialog());
    let only_first = |ui: &mut Ui| {
        assert!(ui.find("hint-first").is_some());
        assert!(ui.find("hint-sync").is_none());
    };
    ui.press("ctrl-2");
    only_first(&mut ui);
    // The same after reading the file again, and without any records.
    ui.click("file:dad.db")
        .click("file:empty.db")
        .press("ctrl-2");
    only_first(&mut ui);
    ui.press("ctrl-1")
        .press("down")
        .press("delete")
        .press("enter");
    assert_eq!(ui.saved("empty.db").count(), 0);
    only_first(&mut ui);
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
fn creates_a_weight(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    ui.click("create");
    assert!(!ui.enabled("dialog-ok"), "the weight is missing");
    // The first value has the focus.
    ui.input("70.255");
    assert!(!ui.enabled("dialog-ok"), "there are too many decimals");
    ui.press("ctrl-a").input("70.25");
    assert!(ui.enabled("dialog-ok"));
    ui.fill("value-9", "38.5");
    assert!(!ui.enabled("dialog-ok"), "the age has no decimals");
    ui.fill("value-9", "38").fill("comment", "Evening");
    ui.press("enter");
    assert!(!ui.has_dialog(), "it closes after saving");
    let new = ui.added("dad.db", Kind::Weight);
    let values: Vec<_> = new.entry.values.iter().map(|v| v.to_string()).collect();
    assert_eq!(
        values,
        ["70.25", "0", "0", "0", "0", "0", "0", "0", "0", "38"]
    );
    assert_eq!(new.entry.comment, "Evening");
    assert_eq!(new.entry.time.date(), Date::today());
    let added = ui.find(("record", new.id as u64)).unwrap();
    assert_eq!(added.selected(), Some(true));
    assert_eq!(ui.saved("dad.db").count(), 16);
}

#[gpui_kit::test]
fn the_pulse_is_optional_and_swapped_values_only_warn(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    ui.press("ctrl-2").press("ctrl-n").input("80");
    assert!(!ui.enabled("dialog-ok"));
    ui.fill("value-1", "120");
    assert!(ui.enabled("dialog-ok"), "the values may be right");
    ui.press("enter");
    let new = ui.added("dad.db", Kind::Pressure);
    assert_eq!(new.entry.values, [80.into(), 120.into(), 0.into()]);
}

#[gpui_kit::test]
fn remembers_the_meal(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    ui.press("ctrl-3").press("ctrl-n").input("5.6");
    ui.click(("meal", 2usize)).click("dialog-ok");
    let new = ui.added("dad.db", Kind::Glucose);
    assert_eq!(new.entry.meal, Meal::After);
    // A copy takes the values, but not the time.
    ui.menu("Create As This").press("enter");
    let records = ui.saved("dad.db");
    let copy = records[Kind::Glucose].last().unwrap();
    assert!(copy.id > new.id);
    assert_eq!(
        (copy.entry.meal, &copy.entry.values),
        (Meal::After, &new.entry.values)
    );
}

#[gpui_kit::test]
fn modifies_and_deletes_with_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = Ui::open(cx);
    ui.click(row(4)).press("up").press("enter");
    assert!(ui.has_dialog());
    ui.fill("value-0", "77.7").press("enter");
    assert!(!ui.has_dialog());
    let mut expected = records(5);
    expected[Kind::Weight][3].entry.values[0] = "77.7".parse().unwrap();
    assert_eq!(ui.saved("dad.db"), expected, "nothing else has changed");

    ui.press("delete");
    assert!(ui.has_dialog());
    ui.press("escape");
    assert_eq!(ui.saved("dad.db"), expected);
    ui.press("delete").press("enter");
    assert!(!ui.has_dialog());
    expected[Kind::Weight].remove(3);
    assert_eq!(ui.saved("dad.db"), expected);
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
fn every_kind_has_its_own_layout(cx: &mut TestAppContext) {
    // The table for the weight needs more than this window has, the others do not.
    let mut ui = Ui::new(940., Fixture::sample(), cx);
    ui.click("file:dad.db");
    let height = |ui: &mut Ui| ui.find(row(4)).unwrap().bounds().size.height;
    assert!(height(&mut ui) > px(50.));
    ui.press("ctrl-2");
    assert!(height(&mut ui) < px(40.));
    ui.press("ctrl-3");
    assert!(height(&mut ui) < px(40.));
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
    ui.click("file:dad.db").press("ctrl-n");
    assert!(ui.find("value-0").is_some());
    ui.press("ctrl-n").press("escape");
    assert!(!ui.has_dialog(), "there was only one dialog");
    ui.press("ctrl-g").press("ctrl-n");
    assert!(!ui.has_dialog(), "the statistics cover the list");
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

    ui.press("ctrl-g").press("delete");
    assert!(!ui.has_dialog(), "the statistics hide it too");
}

#[gpui_kit::test]
fn shows_months(cx: &mut TestAppContext) {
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
    ui.press("alt-left");
    assert!(ui.find(row(45)).is_some());
}

#[gpui_kit::test]
fn the_range_applies_to_every_kind(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click("file:home.db").click("range").click("this-month");
    ui.press("enter");
    assert!(!ui.has_dialog());
    let month = Date::today().year_month();
    let records = records(120);
    let is_visible = |r: &&Record| r.entry.time.date().year_month() == month;
    let expected = records[Kind::Weight].iter().filter(is_visible).count();
    for key in ["ctrl-1", "ctrl-2", "ctrl-3"] {
        ui.press(key);
        let rows = (0..120).filter(|i| ui.find(row(*i)).is_some()).count();
        assert_eq!(rows, expected, "{key}");
        assert!(ui.find("clear-range").is_some());
    }
    ui.click("clear-range").press("ctrl-1");
    assert!(ui.find(row(119)).is_some());
    assert!(ui.find("clear-range").is_none());
    ui.press("ctrl-r");
    assert!(ui.has_dialog(), "the key opens it too");
    ui.press("escape");
}

#[gpui_kit::test]
fn saves_a_copy_and_imports_it(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.click("file:old.db")
        .click("upgrade")
        .fill("file-name", "new")
        .press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(ui.saved("new.db").count(), 15);

    ui.click("file:empty.db")
        .menu("Import")
        .click("dialog-cancel");
    assert!(ui.saved("empty.db").count() == 0);

    // Takes the second file of the list, which is home.db.
    ui.menu("Import")
        .press("enter")
        .press("down")
        .press("down")
        .press("enter");
    ui.click("dialog-ok");
    assert!(ui.enabled("dialog-ok"));
    assert!(
        ui.saved("empty.db").count() == 0,
        "it asks before it starts"
    );
    ui.press("escape");
    assert!(ui.has_dialog(), "back to the choice of the file");
    ui.click("dialog-ok").press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(ui.saved("empty.db"), records(120));

    ui.menu("Import")
        .press("enter")
        .press("down")
        .press("down")
        .press("enter");
    ui.click("dialog-ok");
    assert!(!ui.enabled("dialog-ok"), "everything exists already");
    ui.press("escape").press("escape");
    assert!(!ui.has_dialog());
}

#[gpui_kit::test]
fn shows_statistics(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.press("ctrl-g");
    assert_eq!(ui.title(), "Database List");
    ui.click("file:empty.db").press("ctrl-g");
    assert_eq!(ui.title(), "[Untitled]", "there is nothing to count");

    ui.click("file:dad.db").menu("Statistics");
    assert_eq!(ui.title(), "Body Weight Analysis");
    assert!(ui.find(("summary", 9usize)).is_some());
    let is_selected = |ui: &mut Ui, i: usize| {
        let row = ui.find(("summary", i)).unwrap();
        row.selected() == Some(true)
    };
    ui.click(("summary", 1usize));
    assert!(is_selected(&mut ui, 1) && !is_selected(&mut ui, 0));
    ui.press("alt-left").press("ctrl-2").press("ctrl-g");
    assert_eq!(ui.title(), "Blood Pressure Analysis");
    assert!(is_selected(&mut ui, 0) && is_selected(&mut ui, 1));
    ui.press("alt-left").press("ctrl-n").press("ctrl-g");
    assert!(ui.has_dialog());
    assert_eq!(ui.title(), "Dad");
}

#[gpui_kit::test]
fn turns_the_tabs_with_keys(cx: &mut TestAppContext) {
    let mut ui = Ui::new(WIDE, Fixture::sample(), cx);
    ui.press("ctrl-right").click("file:dad.db");
    let kind = |ui: &mut Ui| {
        let app = ui.app.clone();
        app.read_with(ui.cx, |app, _| app.book.as_ref().unwrap().kind)
    };
    assert_eq!(kind(&mut ui), Kind::Weight, "there was nothing to turn");
    let keys = [
        ("ctrl-right", Kind::Pressure),
        ("ctrl-right", Kind::Glucose),
        ("ctrl-right", Kind::Glucose),
        ("ctrl-left", Kind::Pressure),
        ("ctrl-left", Kind::Weight),
        ("ctrl-left", Kind::Weight),
        ("ctrl-3", Kind::Glucose),
        ("ctrl-1", Kind::Weight),
        ("ctrl-2", Kind::Pressure),
    ];
    for (key, expected) in keys {
        ui.press(key);
        assert_eq!(kind(&mut ui), expected, "{key}");
    }
    ui.press("ctrl-n").press("ctrl-left").press("escape");
    assert_eq!(kind(&mut ui), Kind::Pressure, "a dialog keeps the keys");
    ui.press("ctrl-g").press("ctrl-left").press("alt-left");
    assert_eq!(kind(&mut ui), Kind::Pressure);
    ui.click("file:home.db").click("file:dad.db");
    assert_eq!(kind(&mut ui), Kind::Weight, "it is not remembered");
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
    let remote = folder.path().join("dad.db");
    ui.press("ctrl-y").wait_for("Password");
    ui.input("secret").press("enter").wait_until_synchronized();
    assert!(remote.exists());
    ui.press("enter");
    assert!(!ui.has_dialog());

    // Another computer has changed it, and so has this one.
    std::fs::copy(ui.path("home.db"), &remote).unwrap();
    db::stamp(&remote, i64::from(u32::MAX)).unwrap();
    ui.click(row(0)).press("delete").press("enter");
    assert_eq!(ui.saved("dad.db").count(), 14);
    // The password is still known.
    ui.click("sync").wait_for("Overwrite Local").press("escape");
    ui.wait_for("Retry");
    assert_eq!(ui.saved("dad.db").count(), 14);
    ui.click_label("Retry")
        .wait_for("Overwrite Local")
        .press("enter");
    ui.wait_until_synchronized().press("escape");
    assert!(!ui.has_dialog());
    assert_eq!(ui.saved("dad.db").count(), 360);
    assert_eq!(ui.title(), "My health");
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
        assert!(browse(&page).contains("return to EasyHealthRecord"));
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

    ui.fill("sync-folder", "health").click("sync-apply");
    let saved = Settings::load(&ui.fixture.paths).sync;
    assert_eq!(saved.method, Method::Google);
    assert_eq!(saved.google.account.id, "7");
    assert_eq!(saved.google.folder, "health");
    ui.press("ctrl-y").wait_for("Retry");
    assert!(cloud.state().files.is_empty(), "it makes no folder");
    cloud.state().add_folder("health", "root");
    ui.click_label("Retry")
        .wait_until_synchronized()
        .press("enter");
    assert!(!ui.has_dialog());
    assert_eq!(cloud.google("dad.db").len(), 1);

    ui.click("menu").click("menu-sync").click("sync-logout");
    assert!(ui.find("sync-login").is_some());
    assert!(!ui.credentials().contains("Google 1"));
    let saved = Settings::load(&ui.fixture.paths).sync;
    assert_eq!(saved.google.account.id, "");
    assert_eq!(saved.google.folder, "health");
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
    assert!(cloud.state().items.contains_key("dad.db"));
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
        cloud.state().items.contains_key("dad.db"),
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
