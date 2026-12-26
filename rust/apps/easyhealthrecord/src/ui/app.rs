//! The main view: the title bar, the two panes, and what each command does.

use super::{
    Back, ChooseRange, Down, Escape, Glucose, New, NextSync, NextTab, Open, Pressure, PreviousSync,
    PreviousTab, Remove, Statistics, Synchronize, Up, Weight,
    assets::logo,
    bar::{Bar, Command, icon},
    book::Book,
    dialogs,
    files::Files,
    list::ListPage,
    text,
};
use crate::{
    health::{Access, Date, Kind},
    settings::{Appearance, Paths, Settings},
    sync::secret::Secrets,
};
use gpui_kit::{
    App, Context, FocusHandle, Focusable, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, Window,
    component::{
        ActiveTheme as _, TitleBar, WindowExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        notification::Notification,
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};
use gpui_kit::{Subscription, component::Theme};
use rust_i18n::t;
use std::ops::RangeInclusive;

/// Below this width only one pane is shown.
const WIDE: f32 = 720.;
pub const FILES_WIDTH: f32 = 250.;

pub struct AppView {
    pub paths: Paths,
    pub settings: Settings,
    pub secrets: Secrets,
    pub files: Files,
    pub book: Option<Book>,
    expanded: Option<Bar>,
    pub wide: bool,
    /// The width of the pane on the right.
    pub room: f32,
    pub focus: FocusHandle,
    /// Follows the colors of the system when the user has chosen that.
    _appearance: Subscription,
}

impl Focusable for AppView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AppView {
    pub fn new(paths: Paths, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut app = Self {
            settings: Settings::load(&paths),
            secrets: Secrets::new("EasyHealthRecord", paths.credentials.clone()),
            paths,
            files: Files::default(),
            book: None,
            expanded: None,
            wide: true,
            room: 0.,
            focus: cx.focus_handle(),
            _appearance: cx.observe_window_appearance(window, |app, window, cx| {
                if app.settings.appearance == Appearance::System {
                    Theme::sync_system_appearance(Some(window), cx);
                }
            }),
        };
        window.focus(&app.focus, cx);
        // Whatever had the focus is gone, for example the button of a menu. Without a focus the
        // keys would do nothing.
        cx.on_focus_lost(window, |app, window, cx| {
            let focus = app.book.as_ref().map_or(&app.focus, |book| &book.focus);
            window.focus(&focus.clone(), cx);
        })
        .detach();
        app.reload_files(None, window, cx);
        app
    }

    pub fn is_expanded(&self, bar: Bar) -> bool {
        self.expanded == Some(bar)
    }

    pub fn expand(&mut self, bar: Option<Bar>, cx: &mut Context<Self>) {
        self.expanded = bar;
        cx.notify();
    }

    /// Nothing keeps a text of its own: they are looked up whenever they are drawn.
    pub fn relabel(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
    }

    pub fn save_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(e) = self.settings.save(&self.paths) {
            let message = t!("error.settings", error = e).into_owned();
            window.push_notification(Notification::error(message), cx);
        }
    }

    /// Changes to the next way of synchronizing that is ready, or the previous one, and tells
    /// which it is: so that one key after the other synchronizes with each.
    fn turn_sync(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) || window.has_active_sheet(cx) {
            return;
        }
        let changed = self.settings.sync.turn(next);
        let sync = &self.settings.sync;
        let message = if !sync.ready().contains(&sync.method) {
            t!("sync.none_ready")
        } else if changed {
            t!("sync.switched", method = sync_name(sync))
        } else {
            t!("sync.only", method = sync_name(sync))
        }
        .into_owned();
        if changed {
            self.save_settings(window, cx);
        }
        window.push_notification(Notification::info(message), cx);
        cx.notify();
    }

    pub fn run(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.expanded = None;
        match command {
            Command::SelectFiles => self.pick_files(true, cx),
            Command::CancelSelection => self.pick_files(false, cx),
            Command::CreateFile => dialogs::file::create(self, window, cx),
            Command::RenameFile => dialogs::file::rename(self, window, cx),
            Command::EditDescript => dialogs::file::descript(self, window, cx),
            Command::SaveAs => dialogs::file::save_as(self, window, cx),
            Command::DeleteFiles => dialogs::file::delete(self, window, cx),
            Command::Backup => dialogs::transfer::backup(self, window, cx),
            Command::Restore => dialogs::transfer::restore(self, window, cx),
            Command::ExportCsv => dialogs::transfer::export_csv(self, window, cx),
            Command::Import => dialogs::import::open(self, window, cx),
            Command::Create => {
                dialogs::record::open(self, dialogs::record::Mode::Create, window, cx)
            }
            Command::CreateAs => {
                dialogs::record::open(self, dialogs::record::Mode::CreateAs, window, cx)
            }
            Command::Modify => {
                dialogs::record::open(self, dialogs::record::Mode::Modify, window, cx)
            }
            Command::Delete => {
                dialogs::record::open(self, dialogs::record::Mode::Delete, window, cx)
            }
            Command::View => dialogs::record::open(self, dialogs::record::Mode::View, window, cx),
            Command::Range => dialogs::range::open(self, window, cx),
            Command::Month => {
                let on = self.list_page().is_some_and(|p| !p.by_month);
                self.show_months(on, cx);
            }
            Command::Stats => self.show_stats(cx),
            Command::Sync => dialogs::sync::open(self, window, cx),
        }
    }

    fn show_stats(&mut self, cx: &mut Context<Self>) {
        if let Some(book) = &mut self.book {
            book.show_stats();
        }
        cx.notify();
    }

    pub fn choose_summary(&mut self, row: usize, cx: &mut Context<Self>) {
        if let Some(stats) = self.book.as_mut().and_then(|b| b.stats.as_mut()) {
            stats.choose(row);
        }
        cx.notify();
    }

    pub fn set_range(&mut self, range: Option<RangeInclusive<Date>>, cx: &mut Context<Self>) {
        if let Some(book) = &mut self.book {
            book.set_range(range);
        }
        cx.notify();
    }

    /// Enter or a double click: modify what is selected, or only show it.
    pub fn open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = self.book.as_ref().filter(|b| b.is_ready()) else {
            return;
        };
        if book.list().and_then(ListPage::selected).is_some() {
            let command = if book.locked().is_some() {
                Command::View
            } else {
                Command::Modify
            };
            self.run(command, window, cx);
        }
    }

    fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = self.book.as_ref().filter(|b| b.locked().is_none()) else {
            return;
        };
        if book.list().and_then(ListPage::selected).is_some() {
            self.run(Command::Delete, window, cx);
        }
    }

    fn can_go_back(&self) -> bool {
        self.book.as_ref().is_some_and(|book| {
            let by_month = book.list().is_some_and(|p| p.by_month);
            book.stats.is_some() || by_month || !self.wide
        })
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_go_back() || window.has_active_dialog(cx) {
            return;
        }
        let Some(book) = &mut self.book else { return };
        if book.stats.take().is_some() {
            // The list is below.
        } else if let Some(page) = book.list_mut().filter(|p| p.by_month) {
            page.by_month = false;
        } else {
            self.close_book(window, cx);
        }
        cx.notify();
    }

    /// Runs a command that has a key, but only where its button could be clicked.
    fn press(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) || window.has_active_sheet(cx) {
            return;
        }
        if self.can_run(command) {
            self.run(command, window, cx);
        }
    }

    /// Shows another kind of records.
    fn show_kind(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) || window.has_active_sheet(cx) {
            return;
        }
        if let Some(book) = self.book.as_mut().filter(|b| b.stats.is_none()) {
            book.kind = kind;
        }
        cx.notify();
    }

    /// Shows the kind beside the current one. It stops at the ends.
    fn turn_tab(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let place = book.kind as usize;
        let place = if next {
            place + 1
        } else {
            place.wrapping_sub(1)
        };
        if let Some(kind) = Kind::ALL.get(place) {
            self.show_kind(*kind, window, cx);
        }
    }

    pub fn title(&self) -> String {
        let Some(book) = &self.book else {
            return t!("title.files").into_owned();
        };
        if let Some(page) = &book.stats {
            return page.title();
        }
        let title = match book.file.info.access() {
            Access::TooNew => return book.file.name.clone(),
            _ => text::descript(&book.file.info.descript),
        };
        if book.file.info.access() == Access::ReadOnly {
            format!("{title} {}", t!("app.read_only"))
        } else {
            title
        }
    }

    fn render_title(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let button = |id: &'static str, name: &str, label: String| {
            Button::new(id)
                .ghost()
                .icon(icon(name))
                .accessibility_label(label.clone())
                .tooltip(label)
        };
        let menu = button("menu", "menu", t!("app.menu").into_owned())
            .on_click(cx.listener(|_, _, window, cx| dialogs::menu::open(window, cx)));
        let back = self.can_go_back().then(|| {
            button("back", "arrow-left", t!("app.back").into_owned())
                .on_click(cx.listener(|app, _, window, cx| app.go_back(window, cx)))
        });
        // Windows takes the title bar as the place to drag the window, and swallows the clicks
        // there. Only `occlude` takes the buttons out of that area.
        TitleBar::new().child(
            h_flex()
                .min_w_0()
                .gap_1()
                .child(logo(16., window).mr_1())
                .child(div().occlude().child(menu))
                .children(back.map(|back| div().occlude().child(back)))
                .child(div().min_w_0().truncate().child(self.title())),
        )
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = window.viewport_size().width.as_f32();
        self.wide = width >= WIDE;
        self.room = if self.wide {
            width - FILES_WIDTH
        } else {
            width
        };
        window.set_window_title(&self.title());
        let title = self.render_title(window, cx);
        let show_files = self.wide || self.book.is_none();
        let files = show_files.then(|| self.render_files(cx));
        let book = (self.wide || self.book.is_some()).then(|| self.render_book(cx));
        let border = cx.theme().border;
        v_flex()
            .size_full()
            .text_sm()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .key_context("EasyHealthRecord")
            .track_focus(&self.focus)
            .on_action(cx.listener(|app, _: &Back, window, cx| app.go_back(window, cx)))
            .on_action(cx.listener(|app, _: &Synchronize, window, cx| {
                app.press(Command::Sync, window, cx);
            }))
            .on_action(cx.listener(|app, _: &NextSync, window, cx| {
                app.turn_sync(true, window, cx);
            }))
            .on_action(cx.listener(|app, _: &PreviousSync, window, cx| {
                app.turn_sync(false, window, cx);
            }))
            .on_action(cx.listener(|app, _: &ChooseRange, window, cx| {
                app.press(Command::Range, window, cx);
            }))
            .on_action(cx.listener(|app, _: &Statistics, window, cx| {
                app.press(Command::Stats, window, cx);
            }))
            .on_action(cx.listener(|app, _: &New, window, cx| {
                app.press(Command::Create, window, cx);
            }))
            .on_action(cx.listener(|app, _: &Weight, window, cx| {
                app.show_kind(Kind::Weight, window, cx);
            }))
            .on_action(cx.listener(|app, _: &Pressure, window, cx| {
                app.show_kind(Kind::Pressure, window, cx);
            }))
            .on_action(cx.listener(|app, _: &Glucose, window, cx| {
                app.show_kind(Kind::Glucose, window, cx);
            }))
            .on_action(cx.listener(|app, _: &PreviousTab, window, cx| {
                app.turn_tab(false, window, cx);
            }))
            .on_action(cx.listener(|app, _: &NextTab, window, cx| app.turn_tab(true, window, cx)))
            .on_action(cx.listener(|app, _: &Up, _, cx| app.move_selection(false, cx)))
            .on_action(cx.listener(|app, _: &Down, _, cx| app.move_selection(true, cx)))
            .on_action(cx.listener(|app, _: &Open, window, cx| app.open_selected(window, cx)))
            .on_action(cx.listener(|app, _: &Remove, window, cx| app.delete_selected(window, cx)))
            .on_action(cx.listener(|app, _: &Escape, _, cx| {
                if app.files.picked.is_some() {
                    app.pick_files(false, cx);
                } else {
                    cx.propagate();
                }
            }))
            .child(title)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_stretch()
                    .when_some(files, |this, files| {
                        this.child(
                            div()
                                .map(|pane| {
                                    if self.wide {
                                        pane.flex_none().w(px(FILES_WIDTH)).border_r_1()
                                    } else {
                                        pane.size_full()
                                    }
                                })
                                .border_color(border)
                                .child(files),
                        )
                    })
                    .children(book.map(|book| div().flex_1().min_w_0().child(book))),
            )
    }
}

/// The way of synchronizing, with the server or the account.
fn sync_name(sync: &crate::sync::Config) -> String {
    use crate::sync::{Method, config::Tls};
    let (name, detail) = match sync.method {
        Method::Ftp if sync.ftp.tls == Tls::Off => ("FTP", &sync.ftp.host),
        Method::Ftp => ("FTPS", &sync.ftp.host),
        Method::Sftp => ("SFTP", &sync.sftp.host),
        Method::Google => ("Google Drive", &sync.google.account.name),
        Method::OneDrive => ("OneDrive", &sync.onedrive.account.name),
        Method::Off => return String::new(),
    };
    if detail.is_empty() {
        return name.to_owned();
    }
    t!("sync.method_at", method = name, detail = detail).into_owned()
}
