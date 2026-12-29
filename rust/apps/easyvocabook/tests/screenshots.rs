//! Pictures of the user interface for looking at, not for comparing. Nothing is drawn unless
//! `SCREENSHOTS` names a folder:
//!
//! `SCREENSHOTS=/tmp/shots cargo test --release --test screenshots`
//!
//! With `STORE_DATA` too, the pictures of the Microsoft Store instead: see `shots::store`.

#[cfg(target_os = "linux")]
mod common;

fn main() {
    #[cfg(target_os = "linux")]
    if let Some(folder) = std::env::var_os("SCREENSHOTS") {
        match std::env::var_os("STORE_DATA") {
            Some(data) => shots::store(folder.as_ref(), data.as_ref()),
            None => shots::run(folder.as_ref()),
        }
    }
}

#[cfg(target_os = "linux")]
mod shots {
    use super::common::{Fixture, cloud::Cloud, id, run_sql};
    use easyvocabook::{
        settings::Appearance,
        sync::{
            Config, Method,
            config::{Ftp, Sftp},
            secret::Place,
        },
        ui::{self, AppView, Command},
        vocab::{
            PAIR, Transitivity,
            list::SortBy,
            practice::Reason,
            quiz::{self, Question, TYPE},
        },
    };
    use gpui_kit::{
        AnyWindowHandle, App, AppContext as _, Bounds, Entity, HeadlessAppContext, MouseButton,
        MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point, ScrollDelta,
        Task, Window, WindowBounds, WindowOptions,
        component::{Theme, ThemeMode},
        platform::{current_headless_renderer, current_platform},
        point, px, size,
        test::TestWindowExt as _,
    };
    use std::{path::Path, sync::Arc, time::Duration};

    struct Screen<'a> {
        cx: HeadlessAppContext,
        window: AnyWindowHandle,
        app: Entity<AppView>,
        folder: &'a Path,
        name: String,
        fixture: Fixture,
    }

    /// For the Store: the fonts of Windows from `STORE_DATA/fonts`, which the repository does not
    /// have. Their Latin letters are those of Segoe UI, so English looks right too.
    fn windows_fonts(language: &str, cx: &mut App) {
        let Some(data) = std::env::var_os("STORE_DATA") else {
            return;
        };
        let mut fonts = Vec::new();
        for entry in std::fs::read_dir(Path::new(&data).join("fonts")).unwrap() {
            fonts.push(std::fs::read(entry.unwrap().path()).unwrap().into());
        }
        cx.text_system().add_fonts(fonts).unwrap();
        let family = match language {
            "zh-CN" => "Microsoft YaHei UI",
            _ => "Microsoft JhengHei UI",
        };
        Theme::global_mut(cx).font_family = family.into();
    }

    fn ready<T: 'static>(task: Task<T>) -> T {
        let mut task = std::pin::pin!(task);
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        match task.as_mut().poll(&mut context) {
            std::task::Poll::Ready(output) => output,
            std::task::Poll::Pending => panic!("the window did not open"),
        }
    }

    impl<'a> Screen<'a> {
        fn new(
            folder: &'a Path,
            name: &str,
            (width, height): (f32, f32),
            language: &str,
            mode: ThemeMode,
            fixture: Fixture,
        ) -> Self {
            let platform = current_platform(true);
            let assets = Arc::new(ui::Assets);
            let mut cx = HeadlessAppContext::with_platform(
                platform.text_system(),
                assets,
                current_headless_renderer,
            );
            let paths = fixture.paths.clone();
            let appearance = match mode {
                ThemeMode::Dark => Appearance::Dark,
                ThemeMode::Light => Appearance::Light,
            };
            let opening = cx.update(|cx| {
                ui::init(Some(language), cx);
                cx.set_reduce_motion(true);
                Theme::change(mode, None, cx);
                windows_fonts(language, cx);
                let bounds = Bounds {
                    origin: Default::default(),
                    size: size(px(width), px(height)),
                };
                let options = WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                };
                gpui_kit::open_window(options, cx, move |window, cx| {
                    cx.new(|cx| {
                        let mut app = AppView::new(paths, window, cx);
                        app.secrets = app.secrets.without_system();
                        // Otherwise the colors would follow the system.
                        app.settings.appearance = appearance;
                        app
                    })
                })
            });
            cx.run_until_parked();
            let (window, app) = ready(opening).unwrap();
            let mut screen = Self {
                cx,
                window,
                app,
                folder,
                name: name.into(),
                fixture,
            };
            screen.settle();
            screen
        }

        fn act(&mut self, action: impl FnOnce(&mut Window, &mut App)) -> &mut Self {
            self.cx
                .update_window(self.window, |_, window, cx| {
                    window.render_frame(cx);
                    action(window, cx);
                })
                .unwrap();
            self.settle();
            self
        }

        fn click(&mut self, id: &'static str) -> &mut Self {
            let app = self.app.clone();
            let is_covered = |app: &AppView| !app.wide && app.book.is_some();
            if id.starts_with("file:") && self.cx.read_entity(&app, |app, _| is_covered(app)) {
                self.back();
            }
            self.act(|window, cx| window.click(id, cx))
        }

        fn command(&mut self, command: Command) -> &mut Self {
            let app = self.app.clone();
            self.act(|window, cx| app.update(cx, |app, cx| app.run(command, window, cx)))
        }

        fn key(&mut self, key: &str) -> &mut Self {
            self.act(|window, cx| window.press(key, cx))
        }

        /// Replaces the question by one about the word at this place of the book.
        fn ask(&mut self, place: usize, task: quiz::Task) -> &mut Self {
            let app = self.app.clone();
            self.act(|window, cx| {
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
            })
        }

        /// Writes the texts into the fields of the question.
        fn answer(&mut self, word: Option<&str>, form: Option<&str>) -> &mut Self {
            for (id, text) in [("quiz-word", word), ("quiz-form", form)] {
                if let Some(text) = text {
                    self.click(id);
                    self.act(|window, cx| window.input(text, cx));
                }
            }
            self.key("enter")
        }

        /// Turns the wheel over an element.
        fn scroll(&mut self, id: &'static str, distance: f32) -> &mut Self {
            let delta = ScrollDelta::Pixels(point(px(0.), px(distance)));
            self.act(|window, cx| window.scroll(id, delta, cx))
        }

        /// Takes the thumb of the scrollbar at the right of `over` and moves it down, without
        /// letting go.
        fn hold_scrollbar(&mut self, over: &'static str, down: f32) -> &mut Self {
            self.act(|window, cx| {
                let (from, _) = scrollbar_drag(window, over, down);
                let hover = PlatformInput::MouseMove(MouseMoveEvent {
                    position: from,
                    ..Default::default()
                });
                window.dispatch_event(hover, cx);
            });
            // The scrollbar shows up while the pointer is over it, and takes no clicks before.
            self.act(|window, cx| {
                let (from, to) = scrollbar_drag(window, over, down);
                let left = MouseButton::Left;
                let pointer = |position: Point<Pixels>, pressed_button| {
                    PlatformInput::MouseMove(MouseMoveEvent {
                        position,
                        pressed_button,
                        ..Default::default()
                    })
                };
                let down = MouseDownEvent {
                    button: left,
                    position: from,
                    click_count: 1,
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseDown(down), cx);
                for step in 1..=4 {
                    let y = from.y + (to.y - from.y) * (step as f32 / 4.);
                    window.dispatch_event(pointer(point(from.x, y), Some(left)), cx);
                }
            })
        }

        /// Lets go of what [`Screen::hold_scrollbar`] took.
        fn release_scrollbar(&mut self, over: &'static str, down: f32) -> &mut Self {
            self.act(|window, cx| {
                let (_, to) = scrollbar_drag(window, over, down);
                let up = MouseUpEvent {
                    button: MouseButton::Left,
                    position: to,
                    click_count: 1,
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseUp(up), cx);
            })
        }

        fn click_word(&mut self, place: usize) -> &mut Self {
            let row = ("word", id(place) as u64);
            self.act(|window, cx| window.click(row, cx))
        }

        fn type_into(&mut self, id: &'static str, text: &str) -> &mut Self {
            self.click(id);
            self.act(|window, cx| window.input(text, cx))
        }

        /// Selects from a list that is opened with a click.
        fn choose(&mut self, id: &'static str, steps: usize) -> &mut Self {
            self.click(id);
            for _ in 0..steps {
                self.key("down");
            }
            self.key("enter")
        }

        /// Synchronizations run outside of the simulated time.
        fn wait(&mut self) -> &mut Self {
            std::thread::sleep(Duration::from_millis(300));
            self.settle();
            self
        }

        fn back(&mut self) -> &mut Self {
            self.act(|window, cx| window.press("alt-left", cx))
        }

        fn settle(&mut self) {
            for _ in 0..5 {
                self.cx.advance_clock(Duration::from_millis(300));
                self.cx.run_until_parked();
                self.cx
                    .update_window(self.window, |_, window, cx| window.render_frame(cx))
                    .unwrap();
            }
        }

        fn shot(&mut self, name: &str) -> &mut Self {
            let path = self.folder.join(format!("{}-{name}.png", self.name));
            let image = self.cx.capture_screenshot(self.window).unwrap();
            image.save(path).unwrap();
            self
        }
    }

    fn synchronization(mut s: Screen) {
        let remote = tempfile::tempdir().unwrap();
        s.cx.allow_parking();
        s.click("file:trip.db").key("ctrl-y").shot("not-set-up");
        s.key("enter").click("sync-method-1").shot("options-ftp");
        s.click("sync-tls-2").shot("options-plain");
        s.click("sync-method-2")
            .click("sync-login-1")
            .shot("options-sftp");
        s.key("escape");
        let config = Config {
            method: Method::Ftp,
            ftp: Ftp {
                host: "nas.local".into(),
                user: "me".into(),
                ..Default::default()
            },
            secrets: Place::File,
            test_folder: Some(remote.path().into()),
            ..Default::default()
        };
        let app = s.app.clone();
        s.act(|_, cx| app.update(cx, |app, _| app.settings.sync = config));
        s.key("ctrl-y").shot("password");
        s.act(|window, cx| window.input("secret", cx)).key("enter");
        s.wait().shot("done").key("enter");
        let copy = remote.path().join("trip.db");
        std::fs::copy(s.fixture.path("japanese.db"), &copy).unwrap();
        let stamp =
            |time| format!("UPDATE db_info SET last_modify = {time}, words_modify = {time}");
        run_sql(&copy, &stamp(1_900_000_000));
        run_sql(&s.fixture.path("trip.db"), &stamp(1_800_000_000));
        s.key("ctrl-y").wait().shot("conflict");
        s.key("escape").wait().shot("stopped").key("escape");
        run_sql(&copy, "UPDATE db_info SET version = 3");
        s.key("ctrl-y").wait().shot("newer-format");
        s.key("escape").wait().key("escape");
        s.click("menu").click("menu-sync").shot("options-saved");
        s.scroll("sync-apply", -600.);
        s.click("sync-place").shot("keyring-file");
        s.click("keyring-0").shot("keyring-install");
        s.key("escape");
        // A server that never answers.
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let app = s.app.clone();
        s.act(|_, cx| {
            app.update(cx, |app, _| {
                app.settings.sync.test_folder = None;
                app.settings.sync.ftp.host = "127.0.0.1".into();
                app.settings.sync.ftp.port = port;
            })
        });
        s.key("ctrl-y");
        s.act(|window, cx| window.input("secret", cx)).key("enter");
        s.wait().shot("running").key("escape").shot("confirm");
        s.key("enter").shot("cancelled");
    }

    fn cloud(mut s: Screen) {
        s.cx.allow_parking();
        let cloud = Cloud::start();
        let config = Config {
            secrets: Place::File,
            test_server: Some(cloud.address.clone()),
            ..Default::default()
        };
        let app = s.app.clone();
        s.act(|_, cx| app.update(cx, |app, _| app.settings.sync = config));
        s.click("file:trip.db").click("menu").click("menu-sync");
        s.click("sync-method-4").shot("onedrive");
        s.click("sync-method-3").shot("google");
        s.click("sync-login").wait().shot("login").key("escape");
        // There is no browser here, so this is what it looks like after a login.
        let app = s.app.clone();
        s.act(|_, cx| {
            app.update(cx, |app, cx| {
                let account = &mut app.settings.sync.google.account;
                (account.id, account.name) = ("7".into(), "me@example.com".into());
                let name = "Google Drive";
                app.secrets.save(Place::File, name, "Google 1").unwrap();
                cx.notify();
            })
        });
        s.shot("logged-in").click("sync-apply");
        s.key("ctrl-y").wait().shot("done").key("enter");
        cloud.state().expired = true;
        s.key("ctrl-y").wait().shot("logged-out");
    }

    fn write(meaning: &str, extra: Option<&'static str>) -> quiz::Task {
        quiz::Task::Write {
            meaning: meaning.into(),
            hint: None,
            extra,
        }
    }

    /// The pages of the practice.
    fn quizzes(mut s: Screen) {
        // To open, which is one verb with an object and another one without.
        let open = quiz::Task::Write {
            meaning: "\u{6253}\u{958b}".into(),
            hint: Some(Transitivity::Transitive),
            extra: Some("te_form"),
        };
        let to_open = "\u{3042}\u{3051}\u{3066}";
        s.click("file:japanese.db")
            .ask(1, open.clone())
            .shot("write");
        s.answer(Some("\u{3042}\u{304f}"), Some(to_open))
            .shot("other-verb");
        s.click("quiz-view").shot("view").key("escape");
        s.ask(0, quiz::Task::Pair).shot("pair");
        s.ask(5, quiz::Task::Pair);
        s.answer(None, Some("\u{306f}\u{3058}\u{307e}\u{308b}"))
            .shot("pair-right");
        s.ask(8, write("\u{5403}", Some(PAIR))).shot("may-be-empty");
        s.answer(Some("\u{305f}\u{3079}\u{308b}"), None)
            .shot("right");
        s.ask(6, write("\u{6d88}\u{5931}", Some(TYPE))).shot("type");
        s.click("give-up").shot("gave-up");
        s.command(Command::Kinds).shot("kinds").key("escape");
        s.key("ctrl-g").shot("stats");
        s.command(Command::ClearPractice)
            .shot("clear")
            .key("escape")
            .back();
        s.click("file:english.db");
        s.ask(6, write("\u{5beb}", Some("past_participle")));
        s.answer(Some("write"), Some("wrote")).shot("partly");
        s.ask(0, write("\u{653e}\u{68c4}", Some("past_tense")));
        s.answer(Some("forsake"), Some("forsook")).shot("synonym");
        let options = [
            "\u{8dd1}\u{6b65}",
            "\u{9280}\u{884c}",
            "\u{6cb3}\u{5cb8}",
            "\u{6536}\u{64da}",
        ];
        let options = options.map(String::from).to_vec();
        s.ask(7, quiz::Task::Choose { options });
        s.key("1")
            .key("2")
            .shot("choose")
            .key("enter")
            .shot("chosen");
        s.click("file:empty.db").key("ctrl-1").shot("empty");
    }

    /// Where the thumb of the scrollbar at the right of `over` is taken, and where it is moved to.
    /// The thumb is near the top of the list.
    fn scrollbar_drag(
        window: &Window,
        over: &'static str,
        down: f32,
    ) -> (Point<Pixels>, Point<Pixels>) {
        let bounds = window.find(over).bounds();
        // The middle of the thumb, which is narrower than the bar: a click beside it jumps.
        let from = point(bounds.right() - px(8.), bounds.top() + px(80.));
        (from, point(from.x, from.y + px(down)))
    }

    fn words(mut s: Screen) {
        s.click("file:japanese.db").key("ctrl-2").shot("list");
        s.click_word(14).shot("selected");
        s.click("book-more").shot("menu").key("escape");
        s.key("enter").shot("view").key("escape");
        s.key("ctrl-n");
        // A verb: the class is the second one after "unspecified".
        s.type_into("word", "\u{6025}\u{3050}")
            .type_into("reading", "\u{3044}\u{305d}\u{3050}");
        s.choose("class", 2).shot("create-verb");
        s.act(|window, cx| window.click(("verb-group", 0usize), cx));
        // Below the other fields, unless there are two columns.
        if s.name.contains("narrow") {
            s.scroll("class", -600.);
        }
        s.click("suggest").shot("suggested").key("escape");
        s.key("ctrl-n")
            .type_into("word", "\u{96e8}")
            .type_into("reading", "\u{3042}\u{3081}");
        s.choose("class", 1)
            .type_into("tag", "\u{7b2c} 7 \u{8ab2}")
            .key("enter");
        s.shot("duplicate").key("escape");
        s.click_word(14)
            .command(Command::Modify)
            .shot("modify")
            .key("escape");
        s.command(Command::Delete).shot("delete").key("escape");
        s.command(Command::Find).shot("search").key("escape");
        s.type_into("filter", "\u{306f}\u{3057}")
            .shot("filter")
            .key("escape");
        s.command(Command::Index)
            .shot("index")
            .command(Command::Index);
        // The header of the group at the top stays there.
        s.act(|window, cx| {
            let down = ScrollDelta::Pixels(point(px(0.), px(-100.)));
            window.scroll(("word", id(14) as u64), down, cx)
        })
        .shot("pinned");
        s.hold_scrollbar("group-pinned", 200.)
            .shot("dragging")
            .release_scrollbar("group-pinned", 200.)
            .shot("dropped");
        let app = s.app.clone();
        s.act(|_, cx| app.update(cx, |app, cx| app.sort(SortBy::Skill, cx)))
            .shot("by-skill");
        s.command(Command::Import);
        s.key("enter").key("down").key("enter").shot("import");
        s.click("dialog-ok").shot("import-confirm");
        s.key("escape").key("escape");
        s.click("file:korean.db").key("ctrl-2").shot("korean");
        s.click("file:english.db").key("ctrl-2").shot("english");
        s.type_into("filter", "run").click_word(2);
        s.key("enter").shot("same-word");
        s.key("escape").command(Command::Create).shot("create");
    }

    pub fn run(folder: &Path) {
        std::fs::create_dir_all(folder).unwrap();
        // One part of them, to draw several at the same time.
        let part = std::env::var("PART").unwrap_or_default();
        let wide = (1000., 680.);
        let narrow = (420., 700.);
        let themes = [
            ("", wide, "zh-TW", ThemeMode::Light),
            ("-narrow", narrow, "zh-TW", ThemeMode::Light),
            ("-dark", wide, "en", ThemeMode::Dark),
        ];
        type Part = (&'static str, fn(Screen));
        let mut parts: Vec<Part> = vec![
            ("quiz", quizzes),
            ("words", words),
            ("sync", synchronization),
            ("cloud", cloud),
            ("files", files),
        ];
        parts.retain(|(name, _)| part.is_empty() || *name == part);
        for (part, draw) in parts {
            for (suffix, size, language, mode) in themes {
                let name = format!("{part}{suffix}");
                let fixture = Fixture::sample();
                draw(Screen::new(folder, &name, size, language, mode, fixture));
            }
        }
    }

    fn files(mut s: Screen) {
        s.shot("list");
        s.click("create_file").shot("create").key("escape");
        s.click("menu")
            .shot("sheet")
            .click("menu-about")
            .shot("about")
            .click("licenses")
            .shot("licenses");
        s.act(|window, cx| window.click(("crate", 0usize), cx))
            .shot("license")
            .key("escape")
            .key("escape");
        s.click("menu")
            .click("menu-look")
            .shot("look")
            .key("escape");
        s.click("select_files")
            .click("file:toeic.db")
            .shot("picked");
        s.click("delete_files").shot("delete").key("escape");
        s.command(Command::CancelSelection);
        s.click("file:future.db").shot("too-new");
    }

    /// The books of `STORE_DATA/evb`, which are not in the repository: those of the prototype with
    /// some practice, and a textbook. In English those of `evb-en`, made by
    /// `STORE_DATA/make-evb-en.py`: the same in English, without the textbook.
    fn store_books(data: &Path, language: &str) -> Fixture {
        let fixture = Fixture::new();
        let books = if language == "en" { "evb-en" } else { "evb" };
        for entry in std::fs::read_dir(data.join(books)).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            std::fs::copy(&path, fixture.path(name)).unwrap();
        }
        if language != "en" {
            // "[No name]" in the list of books looks like a mistake.
            fixture.sql("toeic.db", "UPDATE db_info SET descript = 'TOEIC'");
        }
        fixture
    }

    /// The pictures of the Microsoft Store, in the order of doc/easyvocabook/store: 1280 × 720 at
    /// three times the size (4K), one folder for each language.
    pub fn store(folder: &Path, data: &Path) {
        for (language, place) in [("en", "en-US"), ("zh-TW", "zh-TW"), ("zh-CN", "zh-CN")] {
            let folder = folder.join(place);
            std::fs::create_dir_all(&folder).unwrap();
            let mut s = Screen::new(
                &folder,
                "desktop",
                (1280., 720.),
                language,
                ThemeMode::Light,
                store_books(data, language),
            );
            s.cx.simulate_window_scale_factor_change(s.window, 3.);
            s.settle();
            let english = language == "en";
            // The textbook has a thousand words, but only in Chinese.
            let list = if english {
                "file:japanese.db"
            } else {
                "file:lesson.db"
            };
            s.click(list).key("ctrl-2").shot("01-list");
            s.click("file:japanese.db").key("ctrl-2");
            s.click_word(1).key("enter").shot("02-view").key("escape");
            s.key("ctrl-n");
            s.type_into("word", "\u{6025}\u{3050}")
                .type_into("reading", "\u{3044}\u{305d}\u{3050}");
            s.choose("class", 2);
            s.act(|window, cx| window.click(("verb-group", 0usize), cx));
            let hurry = match language {
                "zh-TW" => "\u{8d95}\u{5feb}",
                "zh-CN" => "\u{8d76}\u{5feb}",
                _ => "to hurry",
            };
            s.click("suggest").type_into("meanings", hurry);
            let lesson = if english {
                "Lesson 7"
            } else {
                "\u{7b2c} 7 \u{8ab2}"
            };
            s.type_into("tag", lesson).key("enter");
            s.shot("03-create").key("escape");
            s.command(Command::Find).shot("04-search").key("escape");
            // To open, which is one verb with an object and another one without.
            let open = quiz::Task::Write {
                meaning: if english {
                    "to open"
                } else {
                    "\u{6253}\u{958b}"
                }
                .into(),
                hint: Some(Transitivity::Transitive),
                extra: Some("te_form"),
            };
            s.key("ctrl-1").ask(1, open);
            s.answer(
                Some("\u{3042}\u{3051}\u{308b}"),
                Some("\u{3042}\u{3051}\u{3066}"),
            )
            .shot("05-write");
            s.key("ctrl-g").shot("07-stats").back();
            s.click("file:english.db");
            // Those of a run, a bank and a receipt.
            let options = if english {
                [
                    "an act of running",
                    "a place that keeps money",
                    "the land along a river",
                    "a paper that shows you paid",
                ]
            } else {
                [
                    "\u{8dd1}\u{6b65}",
                    "\u{9280}\u{884c}",
                    "\u{6cb3}\u{5cb8}",
                    "\u{6536}\u{64da}",
                ]
            };
            let options = options.map(String::from).to_vec();
            s.ask(7, quiz::Task::Choose { options });
            // Both meanings of a bank, before they are sent.
            s.key("2").key("3").shot("06-choose");
            s.click("file:trip.db").command(Command::Import);
            s.key("enter").key("down").key("enter");
            s.click("dialog-ok").shot("08-import");
            s.key("escape").key("escape");
            let config = Config {
                method: Method::Sftp,
                sftp: Sftp {
                    host: "nas.local".into(),
                    user: "me".into(),
                    ..Default::default()
                },
                // As on most computers: the panel says nothing about where passwords are.
                secrets: Place::System,
                // Google and OneDrive are listed only with a client, which main() gives.
                test_server: Some("127.0.0.1:9".into()),
                ..Default::default()
            };
            let app = s.app.clone();
            s.act(|_, cx| app.update(cx, |app, _| app.settings.sync = config));
            s.click("file:japanese.db").key("ctrl-2");
            s.click("menu")
                .click("menu-sync")
                .shot("09-sync")
                .key("escape");
            // Another language and dark against the light of the others, so the change is seen.
            // The phones choose light instead.
            let other = if language == "en" {
                "look-language-3"
            } else {
                "look-language-1"
            };
            s.click("menu").click("menu-look").click(other);
            s.click("look-appearance-2").shot("10-look");
        }
    }
}
