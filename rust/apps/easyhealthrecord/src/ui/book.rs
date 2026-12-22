//! The pane on the right: the open database.

use super::{
    app::AppView,
    bar::{Bar, Command, Item, Items, command_bar, icon},
    content::Content,
    files::TICK,
    list::ListPage,
    stats::StatsPage,
    text,
};
use crate::health::{Access, ByKind, Cancel, Database, Date, Kind, Record, db, files::DbFile};
use gpui_kit::{
    AnyElement, Context, FocusHandle, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Task, Window,
    component::{
        ActiveTheme as _, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        progress::Progress,
        tab::{Tab, TabBar},
        v_flex,
    },
    div, px,
};
use rust_i18n::t;
use std::{
    ops::RangeInclusive,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

pub const WEBSITE: &str = "https://github.com/woofdogtw/easyhealthrecord/releases";

pub struct Book {
    pub file: DbFile,
    state: State,
    /// All records, one page for each kind. Empty until the file has been read.
    lists: ByKind<ListPage>,
    /// The page on the screen.
    pub kind: Kind,
    /// The statistics cover the list.
    pub stats: Option<StatsPage>,
    pub focus: FocusHandle,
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

    /// The list on the screen, unless the statistics cover it.
    pub fn list(&self) -> Option<&ListPage> {
        let visible = self.is_ready() && self.stats.is_none();
        visible.then(|| &self.lists[self.kind])
    }

    pub fn list_mut(&mut self) -> Option<&mut ListPage> {
        let visible = self.is_ready() && self.stats.is_none();
        visible.then(|| &mut self.lists[self.kind])
    }

    /// The records of one kind, whatever is on the screen.
    pub fn page(&self, kind: Kind) -> &ListPage {
        &self.lists[kind]
    }

    pub fn page_mut(&mut self, kind: Kind) -> &mut ListPage {
        &mut self.lists[kind]
    }

    pub fn show_stats(&mut self) {
        self.stats = self
            .list()
            .and_then(|page| StatsPage::new(page.kind, &page.content));
    }

    /// The range applies to all kinds.
    pub fn set_range(&mut self, range: Option<RangeInclusive<Date>>) {
        for page in &mut self.lists.0 {
            page.content.set_range(range.clone());
            page.selected = None;
            page.by_month = false;
            page.show_newest();
        }
    }

    /// Why the database cannot be changed here, if it cannot.
    pub fn locked(&self) -> Option<String> {
        if !self.is_ready() {
            Some(t!("reason.loading").into_owned())
        } else if self.file.info.access() != Access::ReadWrite {
            Some(t!("reason.read_only").into_owned())
        } else {
            None
        }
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
            lists: ByKind(Kind::ALL.map(|kind| ListPage::new(kind, Content::default()))),
            kind: Kind::Weight,
            stats: None,
            focus: cx.focus_handle(),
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
            let records = database.all(&stop, |n| count.store(n, Ordering::Relaxed))?;
            let is_untouched = database.info().last_modify == 0;
            Ok((records.0.map(Content::new), is_untouched))
        });
        cx.spawn_in(window, async move |app, cx| {
            let result: crate::health::Result<_> = work.await;
            let _ = app.update_in(cx, |app, _, cx| {
                // Another file may have been opened in the meantime.
                let Some(book) = app.book.as_mut().filter(|_| !cancel.is_cancelled()) else {
                    return;
                };
                match result {
                    Ok((contents, is_untouched)) => {
                        book.is_untouched = is_untouched;
                        for (page, content) in book.lists.0.iter_mut().zip(contents) {
                            *page = ListPage::new(page.kind, content);
                        }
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

    pub fn select_record(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(book) = &mut self.book {
            window.focus(&book.focus, cx);
            if let Some(page) = book.list_mut() {
                page.selected = Some(id);
            }
        }
        cx.notify();
    }

    pub fn move_selection(&mut self, down: bool, cx: &mut Context<Self>) {
        let Some(book) = self.book.as_mut().filter(|b| b.is_ready()) else {
            return;
        };
        if let Some(page) = book.list_mut().filter(|p| !p.by_month) {
            page.select(page.content.neighbor(page.selected, down));
        }
        cx.notify();
    }

    pub fn show_months(&mut self, on: bool, cx: &mut Context<Self>) {
        let room = self.room;
        if let Some(page) = self.list_page_mut() {
            if on {
                page.show_months(room);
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

    /// The commands for the selected record.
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

    fn book_items(&self, book: &Book) -> Items {
        let locked = book.locked();
        let loading = (!book.is_ready()).then(|| t!("reason.loading").into_owned());
        let content = &book.lists[book.kind].content;
        let empty = |is_empty: bool| {
            let reason = || is_empty.then(|| t!("reason.empty").into_owned());
            loading.clone().or_else(reason)
        };
        let none = |page: &ListPage| page.content.all().is_empty();
        let main = vec![
            Item::new(Command::Create, locked.clone()),
            Item::new(Command::Month, empty(content.shown().is_empty())),
            Item::new(Command::Range, empty(book.lists.0.iter().all(none))),
            Item::new(Command::Sync, loading.clone()),
        ];
        let mut more = vec![
            Item::new(Command::Import, locked),
            Item::new(Command::SaveAs, loading.clone()),
            Item::new(Command::ExportCsv, empty(content.all().is_empty())),
            Item::new(Command::Stats, empty(content.shown().is_empty())),
        ];
        more.extend(self.selection_items());
        Items { main, more }
    }

    /// Whether a key may start this command.
    pub fn can_run(&self, command: Command) -> bool {
        let Some(book) = self.book.as_ref().filter(|b| b.list().is_some()) else {
            return false;
        };
        let items = self.book_items(book);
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
        if let Some(page) = &book.stats {
            return page.render(cx);
        }
        let body =
            match &book.state {
                State::Loading { count, .. } => v_flex()
                    .child(Progress::new("book-loading").loading(true).h(px(3.)))
                    .child(div().p_3().text_color(cx.theme().muted_foreground).child(
                        t!("book.loading", count = count.load(Ordering::Relaxed)).to_string(),
                    ))
                    .into_any_element(),
                _ => match book.list() {
                    Some(page) if page.content.all().is_empty() => render_hints(book, cx),
                    Some(page) => page.render(self.room, cx),
                    None => div().into_any_element(),
                },
            };
        let lead = book.list().filter(|_| self.wide);
        let lead = lead.and_then(|page| render_lead(page, cx));
        let items = self.book_items(book);
        let expanded = self.is_expanded(Bar::Book);
        v_flex()
            .size_full()
            .child(render_tabs(book, cx))
            .children(render_notes(book, cx))
            .child(div().flex_1().min_h_0().child(body))
            .child(command_bar(Bar::Book, lead, items, expanded, cx))
            .into_any_element()
    }

    /// Applies a change that has been written to the database to what is on the screen.
    pub fn changed(&mut self, path: &Path, cx: &mut Context<Self>, change: impl FnOnce(&mut Book)) {
        if let Some(book) = self.book.as_mut().filter(|b| b.file.path == path) {
            book.is_untouched = false;
            change(book);
            cx.notify();
        }
    }

    pub fn selected_record(&self) -> Option<Record> {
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
    let tab = |kind: Kind| {
        Tab::new()
            .label(text::kind(kind))
            .prefix(icon(kind_icon(kind)).small())
    };
    TabBar::new("tabs")
        .underline()
        .w_full()
        .px_2()
        .children(Kind::ALL.map(tab))
        .selected_index(book.kind as usize)
        .on_click(cx.listener(|app, index: &usize, _, cx| {
            if let (Some(book), Some(kind)) = (&mut app.book, Kind::ALL.get(*index)) {
                book.kind = *kind;
            }
            cx.notify();
        }))
}

fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Weight => "weight",
        Kind::Pressure => "heart-pulse",
        Kind::Glucose => "droplet",
    }
}

/// The strips above the list: read-only files, and the display range.
fn render_notes(book: &Book, cx: &Context<AppView>) -> Vec<AnyElement> {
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
    if book.file.info.access() == Access::ReadOnly {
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
    if let Some(range) = range {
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
    if book.locked().is_some() {
        return message(None, t!("reason.empty").into_owned(), cx).into_any_element();
    }
    let hint = |group| text::text(group, book.kind.name());
    // The records that are already there could get lost by fetching another database.
    let (text, sync) = if book.is_untouched {
        let label = t!("book.sync").into_owned();
        let sync = button("hint-sync", label, Command::Sync);
        (t!("book.hint"), Some(sync))
    } else {
        (t!("book.hint_changed"), None)
    };
    let title = h_flex()
        .justify_center()
        .child(icon(kind_icon(book.kind)).size_8());
    v_flex()
        .size_full()
        .justify_center()
        .gap_3()
        .child(title)
        .child(
            message(Some(hint("no_records")), text.into_owned(), cx)
                .h_auto()
                .p_0(),
        )
        .child(
            h_flex()
                .justify_center()
                .gap_2()
                .child(button("hint-first", hint("add_first"), Command::Create).primary())
                .children(sync),
        )
        .into_any_element()
}

/// The number of records and the latest values, on the left of the command bar.
fn render_lead(page: &ListPage, cx: &Context<AppView>) -> Option<AnyElement> {
    let shown = page.content.shown();
    let last = &shown.last()?.entry;
    let mut latest = text::brief(page.kind, &last.values);
    if page.kind == Kind::Glucose {
        latest = format!("{latest} ({})", text::meal(last.meal));
    }
    let latest = h_flex()
        .gap_1()
        .child(t!("stats.latest").into_owned())
        .child(div().text_color(cx.theme().foreground).child(latest));
    let lead = h_flex()
        .flex_1()
        .flex_wrap()
        .gap_x(px(14.))
        .px_2()
        .text_color(cx.theme().muted_foreground)
        .child(t!("book.count", count = text::count(shown.len())).into_owned())
        .child(latest);
    Some(lead.into_any_element())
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
