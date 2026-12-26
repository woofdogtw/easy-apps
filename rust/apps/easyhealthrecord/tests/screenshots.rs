//! Pictures of the user interface for looking at, not for comparing. Nothing is drawn unless
//! `SCREENSHOTS` names a folder:
//!
//! `SCREENSHOTS=/tmp/shots cargo test --release --test screenshots`

#[cfg(target_os = "linux")]
mod common;

fn main() {
    #[cfg(target_os = "linux")]
    if let Some(folder) = std::env::var_os("SCREENSHOTS") {
        shots::run(folder.as_ref());
    }
}

#[cfg(target_os = "linux")]
mod shots {
    use super::common::{Fixture, cloud::Cloud, record};
    use easyhealthrecord::{
        health::{Kind, db},
        settings::Appearance,
        sync::{Config, Method, config::Ftp, secret::Place},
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
}
