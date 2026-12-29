//! Pictures of the user interface for looking at, not for comparing. Nothing is drawn unless
//! `SCREENSHOTS` names a folder:
//!
//! `SCREENSHOTS=/tmp/shots cargo test --release --test screenshots`
//!
//! With `STORE_DATA` too, the pictures of the Microsoft Store instead: see `shots::store`.

#[cfg(target_os = "linux")]
mod common;

fn main() {
    // Only the databases of the Store pictures, for those of the Android version.
    #[cfg(target_os = "linux")]
    if let Some(folder) = std::env::var_os("STORE_EXPORT") {
        return shots::export(folder.as_ref());
    }
    #[cfg(target_os = "linux")]
    if let Some(folder) = std::env::var_os("SCREENSHOTS") {
        match std::env::var_os("STORE_DATA") {
            Some(_) => shots::store(folder.as_ref()),
            None => shots::run(folder.as_ref()),
        }
    }
}

#[cfg(target_os = "linux")]
mod shots {
    use super::common::{Fixture, cloud::Cloud, record};
    use easyhealthrecord::{
        health::{Date, Entry, Kind, Meal, Moment, Number, Record, Records, db},
        settings::Appearance,
        sync::{
            Config, Method,
            config::{Ftp, Sftp},
            secret::Place,
        },
        ui::{self, AppView, Command},
    };
    use gpui_kit::{
        AnyWindowHandle, App, AppContext as _, Bounds, Entity, HeadlessAppContext, ScrollDelta,
        Task, Window, WindowBounds, WindowOptions,
        component::{Theme, ThemeMode},
        platform::{current_headless_renderer, current_platform},
        point, px, size,
        test::{TestEventExt as _, TestWindowExt as _},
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
            self.act(|window, cx| window.click(id, cx))
        }

        fn command(&mut self, command: Command) -> &mut Self {
            let app = self.app.clone();
            self.act(|window, cx| app.update(cx, |app, cx| app.run(command, window, cx)))
        }

        fn key(&mut self, key: &str) -> &mut Self {
            self.act(|window, cx| window.press(key, cx))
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
        s.click("file:dad.db").key("ctrl-y").shot("not-set-up");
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
        let copy = remote.path().join("dad.db");
        std::fs::copy(s.fixture.path("home.db"), &copy).unwrap();
        db::stamp(&copy, 1_900_000_000).unwrap();
        db::stamp(&s.fixture.path("dad.db"), 1_800_000_000).unwrap();
        s.key("ctrl-y").wait().shot("conflict");
        s.key("escape").wait().shot("stopped").key("escape");
        rusqlite::Connection::open(&copy)
            .unwrap()
            .execute_batch("UPDATE db_info SET version = 3")
            .unwrap();
        s.key("ctrl-y").wait().shot("newer-format");
        s.key("escape").wait().key("escape");
        s.click("menu").click("menu-sync").shot("options-saved");
        s.act(|window, cx| {
            let down = ScrollDelta::Pixels(point(px(0.), px(-600.)));
            window.scroll("sync-apply", down, cx);
        });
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
        s.click("file:dad.db").click("menu").click("menu-sync");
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

    pub fn run(folder: &Path) {
        std::fs::create_dir_all(folder).unwrap();
        let wide = (1000., 680.);
        let screen = |name, size, language, mode, fixture| {
            Screen::new(folder, name, size, language, mode, fixture)
        };
        let mut s = screen("wide", wide, "zh-TW", ThemeMode::Light, Fixture::sample());
        s.shot("files").click("file:home.db").shot("list");
        let row = ("record", record(Kind::Weight, 115).id as u64);
        s.act(|window, cx| window.click(row, cx)).shot("selected");
        s.click("book-more").shot("menu").key("escape");
        s.click("files-more").shot("files-menu").key("escape");
        s.key("enter").shot("modify").key("escape");
        s.key("delete").shot("delete").key("escape");
        s.command(Command::Range).shot("range").key("escape");
        s.command(Command::Month).shot("months");
        s.command(Command::Month);
        for (key, name) in [
            ("ctrl-1", "weight"),
            ("ctrl-2", "pressure"),
            ("ctrl-3", "glucose"),
        ] {
            s.key(key).shot(name);
            s.key("ctrl-n")
                .shot(&format!("create-{name}"))
                .key("escape");
            s.key("ctrl-g").shot(&format!("stats-{name}")).back();
        }
        s.key("ctrl-2").key("ctrl-n");
        s.act(|window, cx| window.input("80", cx)).click("value-1");
        s.act(|window, cx| window.input("120", cx)).shot("swapped");
        s.key("escape").key("ctrl-g");
        s.act(|window, cx| {
            let chart = window.find("chart").bounds();
            window.pointer_move(chart.center(), None, cx);
        });
        s.shot("hover").back();
        s.click("menu").shot("sheet");
        s.click("menu-about")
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
        for (name, size, language, mode) in [
            ("sync", wide, "zh-TW", ThemeMode::Light),
            ("sync-dark", (420., 700.), "en", ThemeMode::Dark),
        ] {
            synchronization(screen(name, size, language, mode, Fixture::sample()));
        }
        for (name, size, language, mode) in [
            ("cloud", wide, "zh-TW", ThemeMode::Light),
            ("cloud-dark", (420., 700.), "en", ThemeMode::Dark),
        ] {
            cloud(screen(name, size, language, mode, Fixture::sample()));
        }
        let mut s = screen("wide2", wide, "zh-TW", ThemeMode::Light, Fixture::sample());
        s.click("file:old.db").shot("read-only");
        s.click("file:future.db").shot("too-new");
        s.click("file:empty.db").shot("empty");
        s.command(Command::Import);
        for key in ["enter", "down", "enter"] {
            s.act(|window, cx| window.press(key, cx));
        }
        s.shot("import").click("dialog-ok").shot("import-confirm");
        for _ in 0..2 {
            s.act(|window, cx| window.press("escape", cx));
        }
        s.click("select_files").click("file:home.db").shot("picked");
        s.click("delete_files").shot("delete-files");
        let mut s = screen("dark", wide, "en", ThemeMode::Dark, Fixture::sample());
        s.click("file:home.db")
            .shot("list")
            .click("create")
            .shot("create");
        s.key("escape").key("ctrl-g").shot("stats");
        let mut s = screen(
            "large",
            (1600., 800.),
            "en",
            ThemeMode::Light,
            Fixture::sample(),
        );
        s.click("file:home.db").shot("list");
        let small = (420., 700.);
        let mut s = screen(
            "narrow",
            small,
            "zh-TW",
            ThemeMode::Light,
            Fixture::sample(),
        );
        s.shot("files").click("file:home.db").shot("list");
        s.click("create").shot("create").key("escape");
        s.command(Command::Stats).shot("stats").back();
        s.key("ctrl-2")
            .shot("pressure")
            .key("ctrl-3")
            .shot("glucose");
        let mut s = screen("none", wide, "zh-TW", ThemeMode::Light, Fixture::new());
        s.shot("files");
    }

    /// The texts of the made-up people, in the language of the picture.
    struct People {
        me: &'static str,
        dad: &'static str,
        mom: &'static str,
        notes: [&'static str; 4],
    }

    fn people(language: &str) -> People {
        match language {
            "zh-TW" => People {
                me: "\u{6211}\u{7684}\u{5065}\u{5eb7}\u{7d00}\u{9304}",
                dad: "\u{7238}\u{7238}",
                mom: "\u{5abd}\u{5abd}",
                notes: [
                    "\u{805a}\u{9910}\u{5f8c}",
                    "\u{8dd1}\u{6b65} 5 \u{516c}\u{91cc}\u{5f8c}",
                    "\u{7761}\u{4e0d}\u{597d}",
                    "\u{611f}\u{5192}",
                ],
            },
            "zh-CN" => People {
                me: "\u{6211}\u{7684}\u{5065}\u{5eb7}\u{8bb0}\u{5f55}",
                dad: "\u{7238}\u{7238}",
                mom: "\u{5988}\u{5988}",
                notes: [
                    "\u{805a}\u{9910}\u{540e}",
                    "\u{8dd1}\u{6b65} 5 \u{516c}\u{91cc}\u{540e}",
                    "\u{6ca1}\u{7761}\u{597d}",
                    "\u{611f}\u{5192}",
                ],
            },
            _ => People {
                me: "My health",
                dad: "Dad",
                mom: "Mom",
                notes: [
                    "After a dinner party",
                    "After a 5 km run",
                    "Slept badly",
                    "A cold",
                ],
            },
        }
    }

    /// A made-up year of someone who loses weight slowly, every three days from January 2026.
    /// `base` moves all the numbers, for other people.
    fn year(count: usize, base: i64, notes: &[&str; 4]) -> Records {
        let mut records = Records::default();
        for i in 0..count {
            let (month, day) = (i as i32 / 10, i as i32 % 10 * 3 + 1);
            let date = Date::new(2026, month + 1, day).unwrap();
            // Up and down a little, without a pattern: -5 to 5.
            let wave = ((i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as i64 % 11 - 5;
            let progress = i as i64 * 100 / count as i64;
            let one = |n: i64| Number::new(n, 1);
            let note = match i % 17 {
                3 => notes[0],
                9 => notes[1],
                _ => "",
            };
            let weight = 742 + base * 10 - progress * 56 / 100 + wave;
            let height = 170 + base;
            let mut add = |kind: Kind, hour, values: Vec<Number>, meal, comment: &str| {
                records[kind].push(Record {
                    id: 1_767_225_600 + i as i64,
                    entry: Entry {
                        time: Moment::new(date, hour, 10 + (i % 4 * 12) as i8),
                        values,
                        meal,
                        comment: comment.into(),
                    },
                })
            };
            let fat = 262 - progress * 4 / 10 + wave / 2;
            add(
                Kind::Weight,
                7,
                vec![
                    one(weight),
                    one(fat),
                    one(100 - progress * 2 / 10),
                    one(weight * 10000 / (height * height)),
                    one(880 - progress * 6 / 10 + wave),
                    one(29),
                    one(318 + progress * 2 / 10),
                    one(521 + progress * 3 / 10),
                    (1590 - progress / 2 + wave).into(),
                    (42 - progress / 25).into(),
                ],
                Meal::Normal,
                note,
            );
            let note = match i % 23 {
                5 => notes[2],
                14 => notes[3],
                _ => "",
            };
            add(
                Kind::Pressure,
                if i % 3 == 2 { 21 } else { 7 },
                vec![
                    (128 + base - progress / 10 + wave).into(),
                    (84 + base - progress / 12 + wave / 2).into(),
                    (72 - progress / 20 + wave).into(),
                ],
                Meal::Normal,
                note,
            );
            let (hour, meal, glucose) = match i % 3 {
                0 => (7, Meal::Before, 102 + base - progress / 20 + wave),
                1 => (13, Meal::After, 136 + base - progress / 10 + wave * 2),
                _ => (19, Meal::After, 128 + base - progress / 10 + wave * 2),
            };
            add(Kind::Glucose, hour, vec![glucose.into()], meal, "");
        }
        records
    }

    fn family(language: &str) -> Fixture {
        let fixture = Fixture::new();
        let people = people(language);
        // To the end of December 2026. The names put mine first in the list.
        fixture.create("health.db", people.me, &year(118, 0, &people.notes));
        fixture.create("papa.db", people.dad, &year(60, 6, &people.notes));
        fixture.create("mama.db", people.mom, &year(45, -8, &people.notes));
        fixture
    }

    /// The databases of [`store`] in `folder`, one folder for each language.
    pub fn export(folder: &Path) {
        for (language, place) in [("en", "en-US"), ("zh-TW", "zh-TW"), ("zh-CN", "zh-CN")] {
            let fixture = family(language);
            let folder = folder.join(place);
            std::fs::create_dir_all(&folder).unwrap();
            for entry in std::fs::read_dir(&fixture.paths.databases).unwrap() {
                let path = entry.unwrap().path();
                std::fs::copy(&path, folder.join(path.file_name().unwrap())).unwrap();
            }
        }
    }

    /// The pictures of the Microsoft Store, in the order of doc/easyhealthrecord/store: 1280 x 720
    /// at three times the size (4K), one folder for each language.
    pub fn store(folder: &Path) {
        for (language, place) in [("en", "en-US"), ("zh-TW", "zh-TW"), ("zh-CN", "zh-CN")] {
            let folder = folder.join(place);
            std::fs::create_dir_all(&folder).unwrap();
            let screen = |size, mode| {
                let mut s = Screen::new(&folder, "desktop", size, language, mode, family(language));
                s.cx.simulate_window_scale_factor_change(s.window, 3.);
                s.settle();
                s
            };
            let mut s = screen((1280., 720.), ThemeMode::Light);
            s.click("file:health.db").shot("01-list");
            s.command(Command::Month).shot("02-months");
            s.command(Command::Month);
            s.key("ctrl-2").shot("03-pressure");
            s.key("ctrl-3").shot("04-glucose");
            s.key("ctrl-1").key("ctrl-g").shot("05-stats").back();
            s.click("select_files");
            for file in ["file:mama.db", "file:papa.db"] {
                s.click(file);
            }
            // Escape closes the menu and leaves the selection too.
            s.click("files-more").shot("06-backup").key("escape");
            s.click("file:health.db");
            s.command(Command::Range).shot("07-range").key("escape");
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
            s.click("menu")
                .click("menu-sync")
                .shot("08-sync")
                .key("escape");
            // Another language and dark against the light of the others, so the change is seen.
            // The phones choose light instead.
            let other = if language == "en" {
                "look-language-3"
            } else {
                "look-language-1"
            };
            s.click("menu").click("menu-look").click(other);
            s.click("look-appearance-2").shot("09-look");
            // The Store wants 768 pixels on the short side: 1440 here.
            let mut s = screen((480., 800.), ThemeMode::Light);
            s.click("file:health.db").shot("10-narrow");
        }
    }
}
