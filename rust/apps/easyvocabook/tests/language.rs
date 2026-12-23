//! Choosing a language changes the texts at once. The language belongs to the whole process, so
//! this runs apart from the other tests of the user interface, which expect English.

mod common;

use common::Fixture;
use easyvocabook::{
    settings::Settings,
    ui::{self, AppView},
};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, TestAppContext, Window,
    base::Root,
    px, size,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use rust_i18n::t;
use std::time::Duration;

// The texts of the program, to know what they look like in another language.
rust_i18n::i18n!("locales", fallback = "en");

struct Ui<'a> {
    cx: &'a mut TestAppContext,
    window: AnyWindowHandle,
    app: Entity<AppView>,
    fixture: Fixture,
}

impl<'a> Ui<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        cx.update(|cx| {
            ui::init(Some("en"), cx);
            cx.set_reduce_motion(true);
        });
        let fixture = Fixture::sample();
        let paths = fixture.paths.clone();
        let mut app = None;
        let window = cx.open_window(size(px(1000.), px(700.)), |window, cx| {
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

    fn click(&mut self, id: &'static str) -> &mut Self {
        self.window(|window, cx| window.click(id, cx));
        self.settle();
        self
    }

    fn press(&mut self, key: &str) -> &mut Self {
        self.window(|window, cx| window.press(key, cx));
        self.settle();
        self
    }

    fn has_text(&mut self, text: &str) -> bool {
        self.window(|window, _| window.try_find_by_label(text).is_some())
    }

    fn title(&mut self) -> String {
        self.app.read_with(self.cx, |app, _| app.title())
    }

    fn language(&self) -> String {
        Settings::load(&self.fixture.paths).language
    }
}

#[gpui_kit::test]
fn the_texts_change_at_once(cx: &mut TestAppContext) {
    let mut ui = Ui::new(cx);
    assert_eq!(ui.title(), "Books");
    ui.click("menu").click("menu-look").click("look-language-3");
    assert_eq!(ui.language(), "zh-TW");
    assert!(
        ui.has_text(&t!("app.look", locale = "zh-TW")),
        "the panel itself"
    );
    assert_eq!(
        ui.title(),
        t!("title.files", locale = "zh-TW"),
        "the page behind the panel"
    );
    ui.click("look-language-2");
    assert!(ui.has_text(&t!("app.look", locale = "zh-CN")));
    ui.click("look-language-1");
    assert_eq!(ui.language(), "en");
    assert!(ui.has_text("Language and Theme"));
    assert_eq!(ui.title(), "Books");
    ui.click("look-language-0");
    assert_eq!(ui.language(), "", "the language of the system");
    ui.click("look-language-1");
    // A page keeps what its title is about, not the words.
    ui.press("escape").click("file:japanese.db").press("ctrl-g");
    assert_eq!(ui.title(), "Practice Statistics");
    ui.click("practice_weakest");
    assert_eq!(ui.title(), "Practice - Weakest");
    ui.click("menu").click("menu-look").click("look-language-3");
    let weakest = t!("stats.weakest", locale = "zh-TW");
    let title = t!("title.practice", locale = "zh-TW", title = weakest);
    assert_eq!(ui.title(), title);
    ui.click("look-language-1");
}
