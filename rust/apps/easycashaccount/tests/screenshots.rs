//! Pictures of the user interface for looking at, not for comparing. Nothing is drawn unless
//! `SCREENSHOTS` names a folder:
//!
//! `SCREENSHOTS=/tmp/shots cargo test --release --test screenshots`
//!
//! With `STORE_DATA` naming the folder of `2013-kyoto.db` and of `fonts/`, the fonts of Windows, it
//! draws the pictures of the Microsoft Store instead.

#[cfg(target_os = "linux")]
mod common;

fn main() {
    // Only the databases of the Store pictures, for those of the Android version.
    #[cfg(target_os = "linux")]
    if let (Some(folder), Some(data)) = (
        std::env::var_os("STORE_EXPORT"),
        std::env::var_os("STORE_DATA"),
    ) {
        return shots::export(folder.as_ref(), data.as_ref());
    }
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
    use super::common::{Fixture, cloud::Cloud, transactions};
    use easycashaccount::{
        ledger::{Cancel, Date, Entry, Kind, Money, Transaction, db},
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
        std::fs::copy(s.fixture.path("home.db"), &copy).unwrap();
        db::stamp(&copy, 1_900_000_000).unwrap();
        db::stamp(&s.fixture.path("trip.db"), 1_800_000_000).unwrap();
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

    pub fn run(folder: &Path) {
        std::fs::create_dir_all(folder).unwrap();
        let wide = (1000., 680.);
        let screen = |name, size, language, mode, fixture| {
            Screen::new(folder, name, size, language, mode, fixture)
        };
        let mut s = screen("wide", wide, "zh-TW", ThemeMode::Light, Fixture::sample());
        s.shot("files").click("file:home.db").shot("list");
        let row = ("transaction", transactions(120)[115].no as u64);
        s.act(|window, cx| window.click(row, cx)).shot("selected");
        s.click("book-more").shot("menu");
        s.act(|window, cx| window.press("escape", cx));
        s.act(|window, cx| window.press("enter", cx)).shot("modify");
        s.act(|window, cx| window.press("escape", cx));
        s.act(|window, cx| window.press("delete", cx))
            .shot("delete");
        s.act(|window, cx| window.press("escape", cx));
        s.act(|window, cx| window.press("ctrl-f", cx)).shot("find");
        s.act(|window, cx| window.press("escape", cx));
        s.command(Command::Range).shot("range");
        s.act(|window, cx| window.press("escape", cx));
        s.command(Command::Month).shot("months");
        s.command(Command::Month);
        s.command(Command::CreateType).shot("create-type");
        s.act(|window, cx| window.press("escape", cx));
        s.command(Command::Budget).shot("budget").back();
        s.command(Command::Total).shot("total").back();
        s.command(Command::Percent).shot("percent").back();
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
        let small = (420., 700.);
        let mut s = screen(
            "narrow",
            small,
            "zh-TW",
            ThemeMode::Light,
            Fixture::sample(),
        );
        s.shot("files").click("file:home.db").shot("list");
        s.click("create").shot("create");
        s.act(|window, cx| window.press("escape", cx));
        s.command(Command::Budget).shot("budget").back();
        let mut s = screen("none", wide, "zh-TW", ThemeMode::Light, Fixture::new());
        s.shot("files");
    }

    /// The ledgers of the old screenshots: one with the trip from `data`, the others empty.
    fn ledgers(data: &Path) -> Fixture {
        let fixture = Fixture::new();
        let kyoto = fixture.path("2013-kyoto.db");
        std::fs::copy(data.join("2013-kyoto.db"), &kyoto).unwrap();
        // Miles borrowed from a friend: nothing to show in a shop.
        let cancel = Cancel::default();
        let mut kyoto = db::Database::open(&kyoto).unwrap();
        let all = kyoto.transactions(&cancel, |_| ()).unwrap();
        if let Some(miles) = all.iter().find(|t| t.entry.descript == "\u{501f}Miles") {
            kyoto.delete(miles.no, &cancel).unwrap();
        }
        for (name, descript) in [
            ("2013.db", "2013\u{5e74}\u{73fe}\u{91d1}\u{5e33}\u{672c}"),
            (
                "2013-nagoya.db",
                "2013\u{65e5}\u{672c}\u{540d}\u{53e4}\u{5c4b}\u{884c}",
            ),
            ("2014.db", "2014\u{73fe}\u{91d1}\u{5e33}\u{672c}"),
            (
                "2015-san-francisco.db",
                "2015\u{7f8e}\u{570b}\u{820a}\u{91d1}\u{5c71}",
            ),
            ("2016.db", "2016\u{73fe}\u{91d1}\u{5e33}\u{672c}"),
            ("car.db", "\u{6c7d}\u{8eca}"),
        ] {
            fixture.create(name, descript, &[], &[]);
        }
        fixture.create(
            "2015.db",
            "2015\u{73fe}\u{91d1}\u{5e33}\u{672c}",
            &YEAR_TYPES,
            &year(),
        );
        fixture
    }

    const YEAR_TYPES: [&str; 6] = [
        "\u{4f19}\u{98df}",
        "\u{4ea4}\u{901a}",
        "\u{85aa}\u{6c34}",
        "\u{623f}\u{79df}",
        "\u{65e5}\u{7528}\u{54c1}",
        "\u{5a1b}\u{6a02}",
    ];

    /// A made-up year of everyday money, for the list of months: nothing else of it is seen.
    fn year() -> Vec<Transaction> {
        let mut items = Vec::new();
        for month in 1..=12 {
            let mut add = |day, type_name: &str, kind, money: i64, descript: &str| {
                items.push(Transaction {
                    no: 1_420_070_400 + items.len() as i64,
                    entry: Entry {
                        date: Date::new(2015, month, day).unwrap(),
                        type_name: type_name.into(),
                        kind,
                        money: Money::from(money),
                        descript: descript.into(),
                        location: String::new(),
                    },
                })
            };
            add(
                1,
                "\u{623f}\u{79df}",
                Kind::Expense,
                12_000,
                "\u{623f}\u{79df}",
            );
            add(
                5,
                "\u{85aa}\u{6c34}",
                Kind::Income,
                48_000,
                "\u{85aa}\u{6c34}",
            );
            let m = month as i64;
            // Each month a little different, as a real one would be.
            for (i, day) in [2, 6, 9, 13, 16, 20, 23, 27].into_iter().enumerate() {
                if i < 4 + (month as usize * 3) % 5 {
                    add(
                        day,
                        "\u{4f19}\u{98df}",
                        Kind::Expense,
                        80 + (m * 37 + day as i64 * 11) % 90,
                        "\u{5348}\u{9910}",
                    );
                    add(
                        day,
                        "\u{4ea4}\u{901a}",
                        Kind::Expense,
                        20 + (m + day as i64) % 3 * 10,
                        "\u{6377}\u{904b}",
                    );
                }
            }
            add(
                12,
                "\u{65e5}\u{7528}\u{54c1}",
                Kind::Expense,
                250 + m * 73 % 400,
                "\u{885b}\u{751f}\u{7d19}\u{3001}\u{6d17}\u{8863}\u{7cbe}",
            );
            add(
                18,
                "\u{5a1b}\u{6a02}",
                Kind::Expense,
                280 + m * 151 % 900,
                "\u{96fb}\u{5f71}",
            );
            match month {
                2 => add(
                    10,
                    "\u{85aa}\u{6c34}",
                    Kind::Income,
                    96_000,
                    "\u{5e74}\u{7d42}\u{734e}\u{91d1}",
                ),
                7 => add(
                    15,
                    "\u{5a1b}\u{6a02}",
                    Kind::Expense,
                    32_500,
                    "\u{6c96}\u{7e69}\u{65c5}\u{884c}",
                ),
                9 => add(
                    27,
                    "\u{4f19}\u{98df}",
                    Kind::Expense,
                    1_280,
                    "\u{4e2d}\u{79cb}\u{70e4}\u{8089}",
                ),
                _ => {}
            }
        }
        items
    }

    /// The databases of [`store`] in `folder`.
    pub fn export(folder: &Path, data: &Path) {
        let fixture = ledgers(data);
        std::fs::create_dir_all(folder).unwrap();
        for entry in std::fs::read_dir(&fixture.paths.databases).unwrap() {
            let path = entry.unwrap().path();
            std::fs::copy(&path, folder.join(path.file_name().unwrap())).unwrap();
        }
    }

    /// The pictures of the Microsoft Store, in the order of doc/easycashaccount/store: 1280 x 720
    /// at three times the size (4K), one folder for each language.
    pub fn store(folder: &Path, data: &Path) {
        for (language, place) in [("en", "en-US"), ("zh-TW", "zh-TW"), ("zh-CN", "zh-CN")] {
            let folder = folder.join(place);
            std::fs::create_dir_all(&folder).unwrap();
            let screen = |size, mode| {
                let mut s = Screen::new(&folder, "desktop", size, language, mode, ledgers(data));
                s.cx.simulate_window_scale_factor_change(s.window, 3.);
                s.settle();
                s
            };
            let mut s = screen((1280., 720.), ThemeMode::Light);
            s.click("file:2013-kyoto.db").shot("01-list");
            s.click("select_files");
            for file in ["file:2013.db", "file:2014.db", "file:2015.db"] {
                s.click(file);
            }
            // Escape closes the menu and leaves the selection too.
            s.click("files-more").shot("03-backup").key("escape");
            s.click("file:2013-kyoto.db");
            s.key("ctrl-right").shot("04-types").key("ctrl-left");
            s.command(Command::Budget).shot("05-budget").back();
            s.command(Command::Percent).shot("06-percent").back();
            s.key("ctrl-f").shot("07-find").key("escape");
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
            let mut s = screen((1280., 720.), ThemeMode::Light);
            s.click("file:2015.db")
                .command(Command::Month)
                .shot("02-months");
            // The Store wants 768 pixels on the short side: 1440 here.
            let mut s = screen((480., 800.), ThemeMode::Light);
            s.click("file:2013-kyoto.db").shot("10-narrow");
        }
    }
}
