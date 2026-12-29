//! The pane on the right: the open book. It has two tabs, and more pages can cover them.

use super::{
    app::AppView,
    bar::{Bar, Command, Item, Items, command_bar, icon},
    files::TICK,
    list::ListPage,
    practice::QuizPage,
    stats::StatsPage,
    text::{self, Title},
};
use crate::vocab::{
    Access, Answer, Cancel, Database, Language, Word, db, files::DbFile, list::SortBy, quiz::Kinds,
};
use gpui_kit::{
    AnyElement, App, Context, Div, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, KeyContext, ParentElement as _, Styled as _, Task, Window,
    component::{
        ActiveTheme as _, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        progress::Progress,
        tab::{Tab as TabItem, TabBar},
        v_flex,
    },
    div, px,
};
use rust_i18n::t;
use std::{
    collections::HashSet,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

pub const WEBSITE: &str = "https://github.com/woofdogtw/easyvocabook/releases";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Practice,
    Words,
}

impl Tab {
    pub const ALL: [Self; 2] = [Self::Practice, Self::Words];

    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Practice => ("practice", "graduation-cap"),
            Self::Words => ("words", "book-open-text"),
        }
    }
}

/// A page that covers the tabs.
pub enum Page {
    /// Words that have been searched for.
    Found(ListPage),
    Quiz(QuizPage),
    Stats(StatsPage),
}

pub struct Book {
    pub file: DbFile,
    state: State,
    /// Sorted by number. Empty until the file has been read.
    pub words: Vec<Word>,
    pub tab: Tab,
    list: ListPage,
    quiz: QuizPage,
    /// The last one is on the screen.
    pages: Vec<Page>,
    pub focus: FocusHandle,
    /// How often something has been searched for.
    pub searches: usize,
    /// Nothing has ever been written, so there may be a book to fetch from a server.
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

impl State {
    fn stop(&self) {
        if let Self::Loading { cancel, .. } = self {
            cancel.cancel();
        }
    }
}

impl Drop for Book {
    fn drop(&mut self) {
        self.state.stop();
    }
}

/// What is on the screen.
enum Top<'a> {
    List(&'a mut ListPage),
    Quiz(&'a mut QuizPage),
    Stats(&'a mut StatsPage),
}

impl Book {
    fn new(file: DbFile, window: &mut Window, cx: &mut Context<AppView>) -> Self {
        Self {
            file,
            state: State::TooNew,
            words: Vec::new(),
            tab: Tab::Practice,
            list: ListPage::new(None, window, cx),
            quiz: QuizPage::new(None, Title::None, window, cx),
            pages: Vec::new(),
            focus: cx.focus_handle(),
            searches: 0,
            is_untouched: false,
        }
    }

    pub fn is_ready(&self) -> bool {
        matches!(self.state, State::Ready)
    }

    pub fn is_untouched(&self) -> bool {
        self.is_untouched
    }

    pub fn language(&self) -> Language {
        self.file.info.language
    }

    pub fn word(&self, id: i64) -> Option<&Word> {
        let place = self.words.binary_search_by_key(&id, |w| w.id).ok()?;
        self.words.get(place)
    }

    pub fn has_pages(&self) -> bool {
        !self.pages.is_empty()
    }

    /// The words and the page on the screen.
    fn parts(&mut self) -> (&[Word], Top<'_>) {
        let top = match self.pages.last_mut() {
            Some(Page::Found(page)) => Top::List(page),
            Some(Page::Quiz(page)) => Top::Quiz(page),
            Some(Page::Stats(page)) => Top::Stats(page),
            None if self.tab == Tab::Practice => Top::Quiz(&mut self.quiz),
            None => Top::List(&mut self.list),
        };
        (&self.words, top)
    }

    /// The list on the screen, if there is one.
    pub fn list(&self) -> Option<&ListPage> {
        match self.pages.last() {
            _ if !self.is_ready() => None,
            Some(Page::Found(page)) => Some(page),
            None if self.tab == Tab::Words => Some(&self.list),
            _ => None,
        }
    }

    pub fn list_mut(&mut self) -> Option<&mut ListPage> {
        let is_ready = self.is_ready();
        match self.parts().1 {
            Top::List(page) if is_ready => Some(page),
            _ => None,
        }
    }

    /// The practice on the screen, if there is one.
    pub fn quiz(&self) -> Option<&QuizPage> {
        match self.pages.last() {
            _ if !self.is_ready() => None,
            Some(Page::Quiz(page)) => Some(page),
            None if self.tab == Tab::Practice => Some(&self.quiz),
            _ => None,
        }
    }

    pub fn quiz_mut(&mut self) -> Option<&mut QuizPage> {
        self.words_and_quiz().1
    }

    pub fn words_and_quiz(&mut self) -> (&[Word], Option<&mut QuizPage>) {
        let is_ready = self.is_ready();
        let (words, top) = self.parts();
        match top {
            Top::Quiz(page) if is_ready => (words, Some(page)),
            _ => (words, None),
        }
    }

    pub fn quizzes_mut(&mut self) -> impl Iterator<Item = &mut QuizPage> {
        let pages = self.pages.iter_mut().filter_map(|page| match page {
            Page::Quiz(page) => Some(page),
            _ => None,
        });
        pages.chain([&mut self.quiz])
    }

    pub fn stats(&self) -> Option<&StatsPage> {
        match self.pages.last() {
            Some(Page::Stats(page)) => Some(page),
            _ => None,
        }
    }

    /// The numbers of the words that the page on the screen is about. `None` for all.
    pub fn scope(&self) -> Option<&HashSet<i64>> {
        let list = self.list().map(|p| &p.scope);
        list.or(self.quiz().map(|p| &p.scope))?.as_ref()
    }

    /// The words of `scope`.
    pub fn in_scope(&self) -> impl Iterator<Item = &Word> {
        let scope = self.scope();
        let is_in = move |w: &&Word| scope.is_none_or(|s| s.contains(&w.id));
        self.words.iter().filter(is_in)
    }

    /// Gives the inputs the hints of the current language.
    pub fn relabel(&self, window: &mut Window, cx: &mut App) {
        let found = self.pages.iter().filter_map(|page| match page {
            Page::Found(page) => Some(page),
            _ => None,
        });
        for page in std::iter::once(&self.list).chain(found) {
            page.relabel(window, cx);
        }
    }

    /// Brings the page on the screen up to date.
    fn refresh(&mut self, kinds: Kinds, window: &mut Window, cx: &mut App) {
        if !self.is_ready() {
            return;
        }
        let language = self.language();
        let (words, top) = self.parts();
        match top {
            Top::List(page) => page.arrange(words, language, cx),
            Top::Quiz(page) => page.update(words, language, kinds, window, cx),
            Top::Stats(page) => page.update(words, language),
        }
    }

    /// Adds a word, or replaces the one with the same number.
    pub fn put(&mut self, word: Word) {
        let id = word.id;
        match self.words.binary_search_by_key(&id, |w| w.id) {
            Ok(place) => self.words[place] = word,
            Err(place) => self.words.insert(place, word),
        }
        self.quizzes_mut().for_each(|p| p.forget(Some(id)));
    }

    pub fn remove(&mut self, id: i64) {
        self.words.retain(|w| w.id != id);
        for page in &mut self.pages {
            let scope = match page {
                Page::Found(page) => &mut page.scope,
                Page::Quiz(page) => &mut page.scope,
                Page::Stats(page) => &mut page.scope,
            };
            if let Some(scope) = scope {
                scope.remove(&id);
            }
        }
    }

    pub fn add_answers(&mut self, id: i64, answers: Vec<Answer>) {
        self.is_untouched = false;
        let place = self.words.binary_search_by_key(&id, |w| w.id);
        let Some(word) = place.ok().and_then(|i| self.words.get_mut(i)) else {
            return;
        };
        // The file may have been read again since.
        let last = word.log.last().map(|a| a.time);
        word.log
            .extend(answers.into_iter().filter(|a| Some(a.time) > last));
    }

    pub fn clear_logs(&mut self) {
        self.words.iter_mut().for_each(|w| w.log.clear());
    }

    /// Why nothing can be done with the book now.
    fn busy(&self) -> Option<String> {
        (!self.is_ready()).then(|| t!("reason.loading").into_owned())
    }

    fn key_context(&self) -> &'static str {
        match (self.list(), self.quiz()) {
            (Some(_), _) => "Words",
            (_, Some(page)) if page.has_options() => "Quiz Options",
            (_, Some(_)) => "Quiz",
            _ => "Book",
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
            let book = Book::new(file, window, cx);
            window.focus(&book.focus, cx);
            self.book = Some(book);
            self.load_book(true, window, cx);
        }
    }

    /// Reads the open book again, for example after an import. Its tabs stay as they are.
    pub fn reload_book(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.load_book(false, window, cx);
    }

    /// Another file has taken the place of this one, for example the one of a server.
    pub fn file_replaced(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(book) = self.book.as_mut().filter(|b| b.file.path == path) {
            // Even the version can be another one.
            if let Ok(Some(info)) = db::probe(path) {
                book.file.info = info;
            }
            self.load_book(false, window, cx);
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

    pub fn close_book(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.book = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// `is_new` selects the tab to start with.
    fn load_book(&mut self, is_new: bool, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(book) = &mut self.book else { return };
        book.state.stop();
        book.pages.clear();
        book.words.clear();
        book.quizzes_mut().for_each(|p| p.forget(None));
        if book.file.info.access() == Access::TooNew {
            book.state = State::TooNew;
            return;
        }
        let count = Arc::new(AtomicUsize::new(0));
        let cancel = Cancel::default();
        let ticker = cx.spawn(async move |app, cx| {
            while app.update(cx, |_, cx| cx.notify()).is_ok() {
                cx.background_executor().timer(TICK).await;
            }
        });
        book.state = State::Loading {
            count: count.clone(),
            cancel: cancel.clone(),
            _ticker: ticker,
        };
        let path = book.file.path.clone();
        let stop = cancel.clone();
        let work = cx.background_executor().spawn(async move {
            let database = Database::open(&path)?;
            let words = database.words(&stop, |n| count.store(n, Ordering::Relaxed))?;
            Ok((words, database.info().last_modify == 0))
        });
        cx.spawn_in(window, async move |app, cx| {
            let result: crate::vocab::Result<_> = work.await;
            let _ = app.update_in(cx, |app, window, cx| {
                // Another file may have been opened in the meantime.
                if cancel.is_cancelled() {
                    return;
                }
                let Some(book) = &mut app.book else { return };
                match result {
                    Ok((words, is_untouched)) => {
                        if is_new && words.is_empty() {
                            book.tab = Tab::Words;
                        }
                        book.words = words;
                        book.is_untouched = is_untouched;
                        book.state = State::Ready;
                    }
                    Err(e) => book.state = State::Failed(text::error(&e)),
                }
                app.refresh(window, cx);
            });
        })
        .detach();
    }

    /// Call after words have changed, or when another page is on the screen.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kinds = self.settings.questions;
        if let Some(book) = &mut self.book {
            book.refresh(kinds, window, cx);
        }
        self.focus_page(window, cx);
        cx.notify();
    }

    /// Lets the keys reach what is on the screen. Dialogs give the focus back when they close.
    pub fn focus_page(&self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) || window.has_active_sheet(cx) {
            return;
        }
        let Some(book) = &self.book else {
            return window.focus(&self.focus, cx);
        };
        // The cursor stays in the filter while the list changes.
        let filter = book.list().map(|p| p.filter.focus_handle(cx));
        if filter.is_some_and(|f| f.is_focused(window)) {
            return;
        }
        if !book.quiz().is_some_and(|page| page.focus(window, cx)) {
            window.focus(&book.focus, cx);
        }
    }

    pub fn list_page(&self) -> Option<&ListPage> {
        self.book.as_ref()?.list()
    }

    pub fn show_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        let book = self.book.as_mut().filter(|b| b.pages.is_empty());
        if let Some(book) = book.filter(|b| b.is_ready() && b.tab != tab) {
            book.tab = tab;
            book.list.by_group = false;
            self.refresh(window, cx);
        }
    }

    /// Covers what is on the screen with another page.
    pub fn push_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(book) = &mut self.book {
            book.pages.push(page);
        }
        self.refresh(window, cx);
    }

    /// Takes the page away. `None` if there is none above the tabs.
    pub fn pop_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Page> {
        let page = self.book.as_mut()?.pages.pop()?;
        self.refresh(window, cx);
        Some(page)
    }

    pub fn select_word(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(book) = &mut self.book {
            window.focus(&book.focus, cx);
            match book.parts().1 {
                Top::List(page) => page.selected = Some(id),
                Top::Stats(page) => page.selected = Some(id),
                Top::Quiz(_) => {}
            }
        }
        cx.notify();
    }

    /// Selects a word and brings it onto the screen, even when the filter hides it.
    pub fn reveal_word(&mut self, id: i64, window: &mut Window, cx: &mut Context<Self>) {
        let hides = |book: &Book| {
            let (page, word) = (book.list()?, book.word(id)?);
            Some(page.hides(word, cx))
        };
        if self.book.as_ref().and_then(hides) == Some(true) {
            self.clear_filter(window, cx);
        }
        match self.book.as_mut().map(|b| b.parts().1) {
            Some(Top::List(page)) => {
                page.by_group = false;
                page.select(Some(id));
            }
            Some(Top::Stats(page)) => page.selected = Some(id),
            _ => {}
        }
        cx.notify();
    }

    /// Lists the words that have been found.
    pub fn show_found(
        &mut self,
        scope: HashSet<i64>,
        title: Title,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut page = ListPage::new(Some(scope), window, cx);
        page.title = title;
        self.push_page(Page::Found(page), window, cx);
    }

    pub fn move_selection(&mut self, down: bool, cx: &mut Context<Self>) {
        let page = self.book.as_mut().and_then(Book::list_mut);
        if let Some(page) = page.filter(|p| !p.by_group) {
            page.select(page.content.neighbor(page.selected, down));
        }
        cx.notify();
    }

    /// Puts the words of the list into order again.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        if let Some(book) = &mut self.book {
            let language = book.language();
            if let (words, Top::List(page)) = book.parts() {
                page.arrange(words, language, cx);
            }
        }
        cx.notify();
    }

    pub fn sort(&mut self, by: SortBy, cx: &mut Context<Self>) {
        if let Some(page) = self.book.as_mut().and_then(Book::list_mut) {
            page.order.select(by);
        }
        self.arrange(cx);
        if let Some(page) = self.book.as_mut().and_then(Book::list_mut) {
            match page.selected {
                Some(id) => page.select(Some(id)),
                None => page.show_top(),
            }
        }
    }

    pub fn filter_changed(&mut self, cx: &mut Context<Self>) {
        self.arrange(cx);
        if let Some(page) = self.book.as_mut().and_then(Book::list_mut) {
            page.selected = None;
            page.show_top();
        }
    }

    pub fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(filter) = self.list_page().map(|p| p.filter.clone()) else {
            return;
        };
        filter.update(cx, |filter, cx| filter.set_value("", window, cx));
        self.filter_changed(cx);
    }

    pub fn show_index(&mut self, on: bool, cx: &mut Context<Self>) {
        let room = self.room;
        if let Some(page) = self.book.as_mut().and_then(Book::list_mut) {
            if on {
                page.show_index(room);
            } else {
                page.by_group = false;
            }
        }
        cx.notify();
    }

    pub fn go_to_group(&mut self, group: usize, cx: &mut Context<Self>) {
        if let Some(page) = self.book.as_mut().and_then(Book::list_mut) {
            page.go_to_group(group);
        }
        cx.notify();
    }

    /// The commands for the selected word.
    pub fn selection_items(&self) -> Vec<Item> {
        let Some(page) = self.list_page().filter(|p| p.selected().is_some()) else {
            return Vec::new();
        };
        let mut commands = vec![
            Command::View,
            Command::CreateAs,
            Command::Delete,
            Command::Modify,
        ];
        if page.scope.is_some() {
            // A new word would not be on this page.
            commands.retain(|c| *c != Command::CreateAs);
        }
        commands.into_iter().map(|c| Item::new(c, None)).collect()
    }

    fn book_items(&self, book: &Book) -> Items {
        let busy = book.busy();
        let reason = |applies: bool, key: &str| {
            let reason = || applies.then(|| text::text("reason", key));
            busy.clone().or_else(reason)
        };
        let is_empty = book.in_scope().next().is_none();
        let empty = || reason(is_empty, "empty");
        let practiced = book.words.iter().any(|w| !w.log.is_empty());
        let clear = Item::new(Command::ClearPractice, reason(!practiced, "no_practice"));
        if let Some(page) = book.stats() {
            let has_weak = !page.weakest.is_empty();
            let weak = has_weak.then(|| Item::new(Command::PracticeWeakest, None));
            return Items {
                main: weak.into_iter().collect(),
                more: vec![clear],
            };
        }
        let is_page = book.has_pages();
        if book.tab == Tab::Practice && !is_page || book.quiz().is_some() {
            let has_question = book.quiz().is_some_and(QuizPage::has_question);
            let skip = Item::new(Command::Skip, reason(!has_question, "no_question"));
            let kinds = Item::new(Command::Kinds, busy.clone());
            // The four places of the bar, as the CommandBar of WinRT.
            let stats = Item::new(Command::Stats, empty());
            let (mut main, mut more) = (vec![skip, kinds, stats], Vec::new());
            if !is_page {
                main.push(Item::new(Command::Sync, busy.clone()));
                more = vec![clear];
            }
            return Items { main, more };
        }
        let shows_nothing = book.list().is_some_and(|p| p.content.ids().is_empty());
        let index = Item::new(Command::Index, reason(shows_nothing, "empty"));
        let find = Item::new(Command::Find, empty());
        let mut more = vec![Item::new(Command::Sort, reason(shows_nothing, "empty"))];
        let main = if is_page {
            vec![index, find, Item::new(Command::Practice, empty())]
        } else {
            more.extend([
                Item::new(Command::Import, busy.clone()),
                Item::new(Command::SaveAs, busy.clone()),
                Item::new(Command::ExportCsv, empty()),
            ]);
            let create = Item::new(Command::Create, busy.clone());
            vec![create, index, find, Item::new(Command::Sync, busy.clone())]
        };
        more.extend(self.selection_items());
        Items { main, more }
    }

    /// Whether a key may start this command.
    pub fn can_run(&self, command: Command) -> bool {
        let Some(book) = self.book.as_ref().filter(|b| b.is_ready()) else {
            return false;
        };
        if command == Command::Stats {
            return book.quiz().is_some() && book.in_scope().next().is_some();
        }
        let items = self.book_items(book);
        let mut all = items.main.iter().chain(&items.more);
        all.any(|i| i.command == command && i.reason.is_none())
    }

    pub fn render_book(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(book) = &self.book else {
            return message(None, t!("files.choose").into_owned(), cx).into_any_element();
        };
        let context = KeyContext::parse(book.key_context()).unwrap_or_default();
        // Every state needs the focus, or the keys would not reach the program.
        div()
            .size_full()
            .key_context(context)
            .track_focus(&book.focus)
            .child(self.render_opened(book, cx))
            .into_any_element()
    }

    fn render_opened(&self, book: &Book, cx: &mut Context<Self>) -> AnyElement {
        let body = match &book.state {
            State::TooNew => return render_too_new(book, cx),
            State::Failed(error) => {
                let retry = Button::new("retry").label(t!("book.retry").into_owned());
                return message(Some(t!("book.failed").into_owned()), error.clone(), cx)
                    .child(retry.on_click(cx.listener(|app, _, window, cx| {
                        app.reload_book(window, cx);
                    })))
                    .into_any_element();
            }
            State::Loading { count, .. } => render_loading(count.load(Ordering::Relaxed), cx),
            State::Ready => match (book.list(), book.quiz(), book.stats()) {
                (Some(page), ..) if page.scope.is_none() && book.words.is_empty() => {
                    render_hints(book, cx)
                }
                (Some(page), ..) => page.render(book, self.room, cx),
                (_, Some(page), _) => page.render(book, self.room, cx),
                (.., Some(page)) => page.render(book, cx),
                _ => div().into_any_element(),
            },
        };
        let lead = self.wide.then_some(book).and_then(|book| {
            let list = book.list().and_then(|p| p.render_lead(cx));
            list.or_else(|| book.quiz()?.render_lead(cx))
        });
        let items = self.book_items(book);
        let expanded = self.is_expanded(Bar::Book);
        let tabs = (!book.has_pages()).then(|| render_tabs(book, cx));
        v_flex()
            .size_full()
            .children(tabs)
            .child(div().flex_1().min_h_0().child(body))
            .child(command_bar(Bar::Book, lead, items, expanded, cx))
            .into_any_element()
    }

    /// Applies a change that has been written to the file to what is on the screen.
    pub fn changed(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Book),
    ) {
        if let Some(book) = self.book.as_mut().filter(|b| b.file.path == path) {
            book.is_untouched = false;
            change(book);
            self.refresh(window, cx);
        }
    }
}

pub fn message(title: Option<String>, text: String, cx: &App) -> Div {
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

fn render_loading(count: usize, cx: &App) -> AnyElement {
    let text = t!("book.loading", count = text::count(count)).into_owned();
    v_flex()
        .child(Progress::new("book-loading").loading(true).h(px(3.)))
        .child(
            div()
                .p_3()
                .text_color(cx.theme().muted_foreground)
                .child(text),
        )
        .into_any_element()
}

fn render_tabs(book: &Book, cx: &Context<AppView>) -> impl IntoElement + use<> {
    // A tab with its own icon would not show its label.
    let tab = |tab: Tab| {
        let (key, name) = tab.names();
        TabItem::new()
            .label(text::text("tab", key))
            .prefix(icon(name).small())
    };
    let tabs = TabBar::new("tabs")
        .underline()
        .w_full()
        .px_2()
        .children(Tab::ALL.map(tab))
        .selected_index(book.tab as usize)
        .on_click(cx.listener(|app, index: &usize, window, cx| {
            if let Some(tab) = Tab::ALL.get(*index) {
                app.show_tab(*tab, window, cx);
            }
        }));
    div().w_full().key_context("Buttons").child(tabs)
}

fn render_hints(book: &Book, cx: &Context<AppView>) -> AnyElement {
    let button = |id: &'static str, label: String, command: Command| {
        Button::new(id)
            .label(label)
            .icon(command.icon())
            .on_click(cx.listener(move |app, _, window, cx| app.run(command, window, cx)))
    };
    // The words that have been there could get lost by fetching another book.
    let (text, sync) = if book.is_untouched {
        let label = t!("book.sync").into_owned();
        let sync = button("hint-sync", label, Command::Sync);
        (t!("book.hint"), Some(sync))
    } else {
        (t!("book.hint_changed"), None)
    };
    let first = t!("book.add_first").into_owned();
    let import = Command::Import.label().to_string();
    let picture = h_flex()
        .justify_center()
        .child(icon("book-open-text").size_8());
    v_flex()
        .size_full()
        .key_context("Buttons")
        .justify_center()
        .gap_3()
        .child(picture)
        .child(
            message(
                Some(t!("book.no_words").into_owned()),
                text.into_owned(),
                cx,
            )
            .h_auto()
            .p_0()
            .px_4(),
        )
        .child(
            h_flex()
                .flex_wrap()
                .justify_center()
                .gap_2()
                .child(button("hint-first", first, Command::Create).primary())
                .child(button("hint-import", import, Command::Import))
                .children(sync),
        )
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
