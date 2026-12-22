//! The pane on the right: the open database.

use super::{
    app::AppView,
    bar::{Bar, Command, Item, Items, command_bar, icon},
    content::Content,
    files::TICK,
    list::{ListPage, money_text, selection_mark},
    stats::StatsPage,
    text,
};
use crate::ledger::{Access, Cancel, Database, Kind, Transaction, db, files::DbFile};
use gpui_kit::{
    AnyElement, ClickEvent, Context, FocusHandle, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    Task, Window,
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        menu::ContextMenuExt as _,
        progress::Progress,
        scroll::ScrollableElement as _,
        tab::{Tab, TabBar},
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};
use rust_i18n::t;
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

pub const WEBSITE: &str = "https://github.com/woofdogtw/easycashaccount/releases";

pub struct Book {
    pub file: DbFile,
    state: State,
    /// Sorted for the current language.
    pub types: Vec<String>,
    /// The whole database at the bottom, then search results and statistics.
    pub pages: Vec<Page>,
    pub types_tab: bool,
    pub selected_type: Option<String>,
    pub focus: FocusHandle,
    type_scroll: ScrollHandle,
    /// Nothing has ever been written, so there may be a database to fetch from a server.
    is_untouched: bool,
}

enum State {
    Loading {
        count: Arc<AtomicUsize>,
        cancel: Cancel,
        /// Refreshes the number on the screen.
        _ticker: Task<()>,
    },
    Failed(String),
    Ready,
    /// Written by a later version of this program.
    TooNew,
}

pub enum Page {
    List(Box<ListPage>),
    Stats(StatsPage),
}

impl Drop for Book {
    fn drop(&mut self) {
        if let State::Loading { cancel, .. } = &self.state {
            cancel.cancel();
        }
    }
}

impl Book {
    pub fn is_ready(&self) -> bool {
        matches!(self.state, State::Ready)
    }

    pub fn list(&self) -> Option<&ListPage> {
        match self.pages.last()? {
            Page::List(page) => Some(page),
            Page::Stats(_) => None,
        }
    }

    pub fn list_mut(&mut self) -> Option<&mut ListPage> {
        match self.pages.last_mut()? {
            Page::List(page) => Some(page),
            Page::Stats(_) => None,
        }
    }

    /// The page that holds the whole database.
    pub fn base(&self) -> Option<&ListPage> {
        match self.pages.first()? {
            Page::List(page) => Some(page),
            Page::Stats(_) => None,
        }
    }

    pub fn base_mut(&mut self) -> Option<&mut ListPage> {
        match self.pages.first_mut()? {
            Page::List(page) => Some(page),
            Page::Stats(_) => None,
        }
    }

    /// The tabs are on the screen.
    pub fn has_tabs(&self) -> bool {
        self.pages.len() <= 1 && matches!(self.state, State::Loading { .. } | State::Ready)
    }

    /// The types are on the screen, not a page that covers them.
    pub fn shows_types(&self) -> bool {
        self.types_tab && self.pages.len() <= 1
    }

    /// Why the database cannot be changed here, if it cannot.
    pub fn locked(&self) -> Option<String> {
        if !self.is_ready() {
            Some(t!("reason.loading").into_owned())
        } else if self.file.info.access() != Access::ReadWrite {
            Some(t!("reason.read_only").into_owned())
        } else if self.pages.len() > 1 {
            Some(t!("reason.found").into_owned())
        } else {
            None
        }
    }

    pub fn usage(&self, type_name: &str) -> usize {
        self.base().map_or(0, |page| {
            let all = page.content.all();
            all.iter()
                .filter(|t| t.entry.type_name == type_name)
                .count()
        })
    }
}

impl AppView {
    pub fn open_file(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let same = |book: &Book| book.file.path == path && !matches!(book.state, State::Failed(_));
        if self.book.as_ref().is_some_and(same) {
            return;
        }
        if let Some(file) = self.files.get(path).cloned() {
            self.load_book(file, window, cx);
        }
    }

    /// Reads the open database again, for example after an import.
    pub fn reload_book(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(file) = self.book.as_ref().map(|b| b.file.clone()) {
            self.load_book(file, window, cx);
        }
    }

    /// Another file has taken the place of this one, for example the one of a server.
    pub fn file_replaced(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(book) = self.book.as_ref().filter(|b| b.file.path == path) {
            let mut file = book.file.clone();
            // Even the version can be another one.
            if let Ok(Some(info)) = db::probe(path) {
                file.info = info;
            }
            self.load_book(file, window, cx);
        }
        self.reload_files(None, window, cx);
    }

    /// The description or the name has changed.
    pub fn refresh_book_file(&mut self, file: DbFile) {
        if let Some(book) = &mut self.book {
            book.is_untouched &= file.info.last_modify == 0;
            book.file = file;
        }
    }

    fn load_book(&mut self, file: DbFile, window: &mut Window, cx: &mut Context<Self>) {
        let mut book = Book {
            state: State::TooNew,
            types: Vec::new(),
            pages: Vec::new(),
            types_tab: false,
            selected_type: None,
            focus: cx.focus_handle(),
            type_scroll: ScrollHandle::new(),
            is_untouched: false,
            file,
        };
        if book.file.info.access() != Access::TooNew {
            let count = Arc::new(AtomicUsize::new(0));
            let cancel = Cancel::default();
            let ticker = cx.spawn(async move |app, cx| {
                while app.update(cx, |_, cx| cx.notify()).is_ok() {
                    cx.background_executor().timer(TICK).await;
                }
            });
            self.read_book(&book.file, count.clone(), cancel.clone(), window, cx);
            book.state = State::Loading {
                count,
                cancel,
                _ticker: ticker,
            };
        }
        window.focus(&book.focus, cx);
        self.book = Some(book);
        cx.notify();
    }

    pub fn close_book(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.book = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn read_book(
        &mut self,
        file: &DbFile,
        count: Arc<AtomicUsize>,
        cancel: Cancel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = file.path.clone();
        let stop = cancel.clone();
        let work = cx.background_executor().spawn(async move {
            let database = Database::open(&path)?;
            let mut types = database.types()?;
            text::sort(&mut types);
            let list = database.transactions(&stop, |n| count.store(n, Ordering::Relaxed))?;
            let is_untouched = database.info().last_modify == 0;
            Ok((types, Content::new(list), is_untouched))
        });
        cx.spawn_in(window, async move |app, cx| {
            let result: crate::ledger::Result<_> = work.await;
            let _ = app.update_in(cx, |app, _, cx| {
                // Another file may have been opened in the meantime.
                let Some(book) = app.book.as_mut().filter(|_| !cancel.is_cancelled()) else {
                    return;
                };
                match result {
                    Ok((types, content, is_untouched)) => {
                        book.is_untouched = is_untouched;
                        book.types = types;
                        book.pages = vec![Page::List(Box::new(ListPage::new(content, false)))];
                        book.state = State::Ready;
                    }
                    Err(e) => book.state = State::Failed(text::error(&e)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn list_page(&self) -> Option<&ListPage> {
        self.book.as_ref()?.list()
    }

    pub fn list_page_mut(&mut self) -> Option<&mut ListPage> {
        self.book.as_mut()?.list_mut()
    }

    pub fn select_transaction(&mut self, no: i64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(book) = &mut self.book {
            window.focus(&book.focus, cx);
            if let Some(page) = book.list_mut() {
                page.selected = Some(no);
            }
        }
        cx.notify();
    }

    pub fn move_selection(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(book) = self.book.as_mut().filter(|b| b.is_ready()) else {
            return;
        };
        if book.shows_types() {
            let place = |name: &String| book.types.iter().position(|t| t == name);
            let last = book.types.len().saturating_sub(1);
            let i = match (book.selected_type.as_ref().and_then(place), down) {
                (Some(i), true) => (i + 1).min(last),
                (Some(i), false) => i.saturating_sub(1),
                (None, _) => 0,
            };
            book.selected_type = book.types.get(i).cloned();
            book.type_scroll.scroll_to_item(i);
        } else if let Some(page) = book.list_mut().filter(|p| !p.by_month) {
            page.select(page.content.neighbor(page.selected, down));
        }
        cx.notify();
    }

    pub fn show_months(&mut self, on: bool, cx: &mut Context<Self>) {
        let wide = self.wide;
        if let Some(page) = self.list_page_mut() {
            if on {
                page.show_months(wide);
            } else {
                page.by_month = false;
            }
        }
        cx.notify();
    }

    pub fn go_to_month(&mut self, month: usize, cx: &mut Context<Self>) {
        if let Some(page) = self.list_page_mut() {
            page.go_to_month(month);
        }
        cx.notify();
    }

    /// The commands for the selected transaction.
    pub fn selection_items(&self) -> Vec<Item> {
        let Some(book) = &self.book else {
            return Vec::new();
        };
        if book.list().and_then(|p| p.selected()).is_none() {
            return Vec::new();
        }
        let locked = book.locked();
        if locked.is_some() {
            return vec![Item::new(Command::View, None)];
        }
        [Command::CreateAs, Command::Delete, Command::Modify]
            .map(|c| Item::new(c, None))
            .into()
    }

    fn type_items(&self) -> Vec<Item> {
        let Some(book) = self.book.as_ref().filter(|b| b.selected_type.is_some()) else {
            return Vec::new();
        };
        [Command::DeleteType, Command::ModifyType]
            .map(|c| Item::new(c, book.locked()))
            .into()
    }

    fn book_items(&self, book: &Book) -> Items {
        let locked = book.locked();
        if book.shows_types() {
            let mut main = vec![Item::new(Command::CreateType, locked)];
            main.extend(self.type_items());
            return Items {
                main,
                more: Vec::new(),
            };
        }
        self.transaction_items(book)
    }

    fn transaction_items(&self, book: &Book) -> Items {
        let locked = book.locked();
        let loading = (!book.is_ready()).then(|| t!("reason.loading").into_owned());
        let empty = |all: bool| {
            loading.clone().or_else(|| {
                let content = &book.list()?.content;
                let list = if all { content.all() } else { content.shown() };
                list.is_empty().then(|| t!("reason.empty").into_owned())
            })
        };
        let found = book.pages.len() > 1;
        let mut main = Vec::new();
        if !found {
            main.push(Item::new(Command::Create, locked.clone()));
        }
        main.push(Item::new(Command::Month, empty(false)));
        main.push(Item::new(Command::Find, empty(true)));
        if !found {
            main.push(Item::new(Command::Sync, loading.clone()));
        }
        let mut more = vec![Item::new(Command::Range, empty(true))];
        if !found {
            more.push(Item::new(Command::Import, locked));
        }
        more.extend([
            Item::new(Command::SaveAs, loading.clone()),
            Item::new(Command::ExportCsv, empty(true)),
            Item::new(Command::Budget, empty(false)),
            Item::new(Command::Total, empty(false)),
            Item::new(Command::Percent, empty(false)),
        ]);
        more.extend(self.selection_items());
        Items { main, more }
    }

    /// Whether a key may start this command. The types are in front of the transactions, but do
    /// not hide that there are some.
    pub fn can_run(&self, command: Command) -> bool {
        let Some(book) = self.book.as_ref().filter(|b| b.is_ready()) else {
            return false;
        };
        if command == Command::CreateType {
            return book.shows_types() && book.locked().is_none();
        }
        if matches!(book.pages.last(), Some(Page::Stats(_))) {
            return false;
        }
        let items = self.transaction_items(book);
        let mut all = items.main.iter().chain(&items.more);
        all.any(|i| i.command == command && i.reason.is_none())
    }

    pub fn render_book(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(book) = &self.book else {
            return message(None, t!("files.choose").into_owned(), cx).into_any_element();
        };
        // Every state needs the focus, or the keys would not reach the program.
        div()
            .size_full()
            .key_context("Book")
            .track_focus(&book.focus)
            .child(self.render_opened(book, cx))
            .into_any_element()
    }

    fn render_opened(&self, book: &Book, cx: &mut Context<Self>) -> AnyElement {
        match &book.state {
            State::TooNew => return render_too_new(book, cx),
            State::Failed(error) => {
                let retry = Button::new("retry").label(t!("book.retry").into_owned());
                return message(Some(t!("book.failed").into_owned()), error.clone(), cx)
                    .child(retry.on_click(cx.listener(|app, _, window, cx| {
                        app.reload_book(window, cx);
                    })))
                    .into_any_element();
            }
            _ => {}
        }
        if let Some(Page::Stats(page)) = book.pages.last() {
            return page.render(self.wide, cx);
        }
        let base = book.pages.len() <= 1;
        let body =
            match &book.state {
                State::Loading { count, .. } => v_flex()
                    .child(Progress::new("book-loading").loading(true).h(px(3.)))
                    .child(div().p_3().text_color(cx.theme().muted_foreground).child(
                        t!("book.loading", count = count.load(Ordering::Relaxed)).to_string(),
                    ))
                    .into_any_element(),
                _ if base && book.types_tab => self.render_types(book, cx),
                _ => match book.list() {
                    Some(page) if base && page.content.all().is_empty() => render_hints(book, cx),
                    Some(page) => page.render(self.wide, cx),
                    None => div().into_any_element(),
                },
            };
        let on_types = base && book.types_tab;
        let lead = (self.wide && !on_types && book.is_ready())
            .then(|| book.list().map(|page| render_sums(page, cx)))
            .flatten();
        let items = self.book_items(book);
        let expanded = self.is_expanded(Bar::Book);
        v_flex()
            .size_full()
            .when(base, |this| this.child(render_tabs(book, cx)))
            .children(render_notes(book, on_types, cx))
            .child(div().flex_1().min_h_0().child(body))
            .child(command_bar(Bar::Book, lead, items, expanded, cx))
            .into_any_element()
    }

    fn render_types(&self, book: &Book, cx: &Context<Self>) -> AnyElement {
        if book.types.is_empty() {
            return message(None, t!("book.no_types").into_owned(), cx).into_any_element();
        }
        let mut counts = HashMap::<&str, usize>::new();
        for t in book.base().map_or(&[][..], |p| p.content.all()) {
            *counts.entry(&t.entry.type_name).or_default() += 1;
        }
        let theme = cx.theme();
        let rows = book.types.iter().enumerate().map(|(i, name)| {
            let selected = book.selected_type.as_ref() == Some(name);
            let count = counts.get(&**name).copied().unwrap_or_default();
            let hover = theme.list_hover;
            let app = cx.entity();
            let (click, press) = (name.clone(), name.clone());
            h_flex()
                .id(("type", i))
                .test_support()
                .w_full()
                .px_3()
                .py_2()
                .gap_3()
                .justify_between()
                .border_b_1()
                .border_color(theme.border)
                .relative()
                .map(|this| {
                    if selected {
                        this.bg(theme.list_active)
                            .aria_selected(true)
                            .child(selection_mark(cx))
                    } else {
                        this.hover(move |this| this.bg(hover))
                    }
                })
                .child(div().min_w_0().truncate().child(text::single_line(name)))
                .child(
                    div()
                        .flex_none()
                        .text_color(theme.muted_foreground)
                        .child(t!("book.count", count = count).into_owned()),
                )
                .on_click(cx.listener(move |app, event: &ClickEvent, window, cx| {
                    app.select_type(&click, window, cx);
                    if event.click_count() == 2 {
                        app.open_selected(window, cx);
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |app, _, window, cx| app.select_type(&press, window, cx)),
                )
                .context_menu(move |menu, _, cx| {
                    let items = app.read(cx).type_items();
                    Items::menu_for(&items, menu, app.downgrade())
                })
        });
        div()
            .size_full()
            .child(
                div()
                    .id("types")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&book.type_scroll)
                    .children(rows),
            )
            .vertical_scrollbar(&book.type_scroll)
            .into_any_element()
    }

    fn select_type(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(book) = &mut self.book {
            book.selected_type = Some(name.into());
            window.focus(&book.focus, cx);
        }
        cx.notify();
    }

    /// Applies a change that has been written to the database to what is on the screen.
    pub fn changed(&mut self, path: &Path, cx: &mut Context<Self>, change: impl FnOnce(&mut Book)) {
        if let Some(book) = self.book.as_mut().filter(|b| b.file.path == path) {
            book.is_untouched = false;
            change(book);
            cx.notify();
        }
    }

    pub fn selected_transaction(&self) -> Option<Transaction> {
        self.list_page()?.selected().cloned()
    }
}

fn message(title: Option<String>, text: String, cx: &Context<AppView>) -> gpui_kit::Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_3()
        .p_4()
        .children(title.map(|t| div().text_base().child(t)))
        .child(
            div()
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(text),
        )
}

fn render_tabs(book: &Book, cx: &Context<AppView>) -> impl IntoElement + use<> {
    // A tab with its own icon would not show its label.
    let tab = |key: &str, name: &str| {
        Tab::new()
            .label(text::text("title", key))
            .prefix(icon(name).small())
    };
    TabBar::new("tabs")
        .underline()
        .w_full()
        .px_2()
        .child(tab("transactions", "list"))
        .child(tab("types", "tags"))
        .selected_index(usize::from(book.types_tab))
        .on_click(cx.listener(|app, index: &usize, _, cx| {
            if let Some(book) = &mut app.book {
                book.types_tab = *index == 1;
            }
            cx.notify();
        }))
}

/// The strips above the list: read-only files, and the display range.
fn render_notes(book: &Book, on_types: bool, cx: &Context<AppView>) -> Vec<AnyElement> {
    let mut notes = Vec::new();
    let strip = || {
        h_flex()
            .flex_none()
            .min_h(px(36.))
            .px_3()
            .gap_2()
            .justify_between()
            .bg(cx.theme().list_active)
    };
    if book.pages.len() <= 1 && book.file.info.access() == Access::ReadOnly {
        let button = Button::new("upgrade")
            .small()
            .label(t!("book.upgrade").into_owned())
            .loading(!book.is_ready())
            .on_click(cx.listener(|app, _, window, cx| app.run(Command::SaveAs, window, cx)));
        let note = strip()
            .child(div().min_w_0().child(t!("book.read_only").into_owned()))
            .child(button);
        notes.push(note.into_any_element());
    }
    let range = book.list().and_then(|p| p.content.range());
    if let Some(range) = range.filter(|_| !on_types) {
        let (from, to) = (text::date(*range.start()), text::date(*range.end()));
        let button = Button::new("clear-range")
            .small()
            .label(t!("button.clear").into_owned())
            .on_click(cx.listener(|app, _, _, cx| app.set_range(None, cx)));
        let note = strip()
            .child(
                div()
                    .min_w_0()
                    .child(t!("book.range", from = from, to = to).into_owned()),
            )
            .child(button);
        notes.push(note.into_any_element());
    }
    notes
}

fn render_hints(book: &Book, cx: &Context<AppView>) -> AnyElement {
    let button = |id: &'static str, label: String, command: Command| {
        Button::new(id)
            .label(label)
            .icon(command.icon())
            .on_click(cx.listener(move |app, _, window, cx| app.run(command, window, cx)))
    };
    let page = message(None, t!("book.hint").into_owned(), cx);
    if book.locked().is_some() {
        return message(None, t!("reason.empty").into_owned(), cx).into_any_element();
    }
    let label = |key| text::text("book", key);
    let add = if book.types.is_empty() {
        button("hint-types", label("add_types"), Command::CreateType)
    } else {
        button("hint-first", label("add_first"), Command::Create)
    };
    // What is already there could get lost by fetching another database.
    let sync = book
        .is_untouched
        .then(|| button("hint-sync", label("sync"), Command::Sync));
    let buttons = h_flex().gap_2().child(add.primary()).children(sync);
    page.child(buttons).into_any_element()
}

/// The totals on the left of the command bar.
fn render_sums(page: &ListPage, cx: &Context<AppView>) -> AnyElement {
    let sums = page.content.sums();
    let part = |label: String, value| {
        h_flex()
            .gap_1()
            .child(label)
            .child(div().text_color(cx.theme().foreground).child(value))
    };
    let kinds = [Kind::Income, Kind::Expense, Kind::Budget]
        .map(|k| part(text::kind(k), money_text(sums.get(k), cx)));
    let total = t!("stats.total").into_owned();
    h_flex()
        .flex_1()
        .flex_wrap()
        .gap_x(px(14.))
        .px_2()
        .text_color(cx.theme().muted_foreground)
        .child(t!("book.count", count = page.content.shown().len()).into_owned())
        .children(kinds)
        .child(part(total, money_text(sums.remain(), cx)))
        .into_any_element()
}

fn render_too_new(book: &Book, cx: &Context<AppView>) -> AnyElement {
    let version = |label: String, value: i64| {
        h_flex()
            .w(px(280.))
            .justify_between()
            .child(label)
            .child(value.to_string())
    };
    let download = Button::new("download")
        .primary()
        .label(t!("update.download").into_owned())
        .on_click(|_, _, cx| cx.open_url(WEBSITE));
    let (title, text) = (t!("update.title"), t!("update.text"));
    message(Some(title.into_owned()), text.into_owned(), cx)
        .child(version(
            t!("update.file").into_owned(),
            book.file.info.version,
        ))
        .child(version(t!("update.program").into_owned(), db::VERSION))
        .child(download)
        .into_any_element()
}
