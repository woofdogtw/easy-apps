//! The main view: the title bar, the two panes, and what each command does.

use super::{
    Back, Choose, Down, Escape, Filter, Find, New, NextSync, NextTab, Open, PracticeTab,
    PreviousSync, PreviousTab, Remove, Statistics, Submit, Synchronize, Up, WordsTab,
    assets::logo,
    bar::{Bar, Command, icon},
    book::{Book, Page, Tab},
    dialogs,
    files::Files,
    practice::QuizPage,
    stats::StatsPage,
    text::{self, Title},
};
use crate::{
    settings::{Appearance, Paths, Settings},
    sync::secret::Secrets,
    vocab::Access,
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
use std::collections::HashSet;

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
            secrets: Secrets::new("EasyVocaBook", paths.credentials.clone()),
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
        cx.on_focus_lost(window, |app, window, cx| app.focus_page(window, cx))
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

    /// Brings what was made in the old language into the new one. Most texts are looked up
    /// whenever they are drawn.
    pub fn relabel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(book) = &self.book {
            book.relabel(window, cx);
        }
        self.refresh(window, cx);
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
            Command::Create => dialogs::word::create(self, window, cx),
            Command::CreateAs => dialogs::word::create_as(self, window, cx),
            Command::Modify => dialogs::word::modify(self, window, cx),
            Command::Delete => dialogs::remove::word(self, window, cx),
            Command::View => self.open_selected(window, cx),
            Command::Find => dialogs::search::open(self, window, cx),
            Command::Index => {
                let on = self.list_page().is_some_and(|p| !p.by_group);
                self.show_index(on, cx);
            }
            // Only a menu with the ways to sort.
            Command::Sort => {}
            Command::Skip => self.next_question(window, cx),
            Command::Kinds => dialogs::kinds::open(self, window, cx),
            Command::Practice => {
                let page = self.list_page();
                let scope = page.and_then(|p| Some((p.scope.clone()?, p.title.clone())));
                if let Some((scope, title)) = scope {
                    self.practice(scope, title, window, cx);
                }
            }
            Command::PracticeWeakest => {
                let page = self.book.as_ref().and_then(Book::stats);
                let weakest = page.map(|p| p.weakest.iter().map(|(id, _)| *id).collect());
                if let Some(scope) = weakest {
                    self.practice(scope, Title::Weakest, window, cx);
                }
            }
            Command::Stats => {
                let scope = self.book.as_ref().and_then(|b| b.scope().cloned());
                self.push_page(Page::Stats(StatsPage::new(scope)), window, cx);
            }
            Command::ClearPractice => dialogs::remove::practice(self, window, cx),
            Command::Sync => dialogs::sync::open(self, window, cx),
        }
    }

    /// Asks questions about these words on a page of their own.
    fn practice(
        &mut self,
        scope: HashSet<i64>,
        title: Title,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = Title::Practice(Box::new(title));
        let page = QuizPage::new(Some(scope), title, window, cx);
        self.push_page(Page::Quiz(page), window, cx);
    }

    /// Enter or a double click: everything about the word.
    pub fn open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = &self.book else { return };
        let (selected, words) = if let Some(page) = book.list() {
            (page.selected(), page.content.ids().to_vec())
        } else if let Some(page) = book.stats() {
            let ids = page.weakest.iter().map(|(id, _)| *id);
            (page.selected, ids.collect())
        } else {
            return;
        };
        if let Some(id) = selected {
            dialogs::view::open(self, id, words, window, cx);
        }
    }

    fn delete_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // In the filter this key belongs to the text.
        let page = self.list_page().filter(|p| p.selected().is_some());
        if page.is_some_and(|p| !p.filter.focus_handle(cx).is_focused(window)) {
            self.run(Command::Delete, window, cx);
        }
    }

    fn can_go_back(&self) -> bool {
        self.book.as_ref().is_some_and(|book| {
            let by_group = book.list().is_some_and(|p| p.by_group);
            by_group || book.has_pages() || !self.wide
        })
    }

    fn go_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_go_back() || is_covered(window, cx) {
            return;
        }
        let page = self.book.as_mut().and_then(Book::list_mut);
        if let Some(page) = page.filter(|p| p.by_group) {
            page.by_group = false;
            return cx.notify();
        }
        let result = match self.pop_page(window, cx) {
            Some(Page::Quiz(page)) => page.result(),
            Some(_) => None,
            None => {
                let result = self.book.as_ref().and_then(|b| b.quiz()?.result());
                self.close_book(window, cx);
                result
            }
        };
        if let Some(result) = result {
            dialogs::notify_success(result, window, cx);
        }
    }

    /// Runs a command that has a key, but only where its button could be clicked.
    fn press(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        if !is_covered(window, cx) && self.can_run(command) {
            self.run(command, window, cx);
        }
    }

    /// Shows the tab, unless something covers them.
    fn press_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if !is_covered(window, cx) {
            self.show_tab(tab, window, cx);
        }
    }

    /// Moves the cursor to the filter, and back into the list.
    fn focus_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.list_page().filter(|_| !is_covered(window, cx));
        if let Some(filter) = page.map(|p| p.filter.clone()) {
            filter.update(cx, |filter, cx| filter.focus(window, cx));
        }
    }

    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.picked.is_some() {
            self.pick_files(false, cx);
        } else if self.list_page().is_some_and(|p| p.is_filtered(cx)) {
            self.clear_filter(window, cx);
        } else {
            cx.propagate();
        }
    }

    pub fn title(&self) -> String {
        let Some(book) = &self.book else {
            return t!("title.files").into_owned();
        };
        if book.file.info.access() == Access::TooNew {
            return book.file.name.clone();
        }
        let page = book.list().map(|p| p.title.text());
        let page = page.or(book.quiz().map(|p| p.title.text()));
        match page.filter(|title| !title.is_empty()) {
            Some(title) => title,
            None if book.stats().is_some() => t!("title.stats").into_owned(),
            None => text::descript(&book.file.info.descript),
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
            .key_context("EasyVocaBook")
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
            .on_action(cx.listener(|app, _: &Statistics, window, cx| {
                app.press(Command::Stats, window, cx);
            }))
            .on_action(cx.listener(|app, _: &New, window, cx| {
                app.press(Command::Create, window, cx);
            }))
            .on_action(cx.listener(|app, _: &Find, window, cx| {
                app.press(Command::Find, window, cx);
            }))
            .on_action(cx.listener(|app, _: &PracticeTab, window, cx| {
                app.press_tab(Tab::Practice, window, cx);
            }))
            .on_action(cx.listener(|app, _: &PreviousTab, window, cx| {
                app.press_tab(Tab::Practice, window, cx);
            }))
            .on_action(cx.listener(|app, _: &WordsTab, window, cx| {
                app.press_tab(Tab::Words, window, cx);
            }))
            .on_action(cx.listener(|app, _: &NextTab, window, cx| {
                app.press_tab(Tab::Words, window, cx);
            }))
            .on_action(cx.listener(|app, _: &Filter, window, cx| app.focus_filter(window, cx)))
            .on_action(cx.listener(|app, _: &Up, _, cx| app.move_selection(false, cx)))
            .on_action(cx.listener(|app, _: &Down, _, cx| app.move_selection(true, cx)))
            .on_action(cx.listener(|app, _: &Open, window, cx| app.open_selected(window, cx)))
            .on_action(cx.listener(|app, _: &Remove, window, cx| app.delete_selected(window, cx)))
            .on_action(cx.listener(|app, _: &Submit, window, cx| app.submit(window, cx)))
            .on_action(cx.listener(|app, option: &Choose, _, cx| app.choose_option(option.0, cx)))
            .on_action(cx.listener(|app, _: &Escape, window, cx| app.escape(window, cx)))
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

/// Whether a dialog or a sheet is in front of the pages.
fn is_covered(window: &mut Window, cx: &mut Context<AppView>) -> bool {
    window.has_active_dialog(cx) || window.has_active_sheet(cx)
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
