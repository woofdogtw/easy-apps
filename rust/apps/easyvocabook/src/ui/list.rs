//! A list of words: a table when there is room, otherwise rows with two lines.

use super::{
    app::AppView,
    bar::Items,
    book::{Book, message},
    card::badge,
    columns::{self, Columns},
    content::{Content, Order, Row, Section},
    font::Native as _,
    rows::{Held, Rows},
    text::{self, Title},
};
use crate::vocab::{
    Language, Word,
    list::{Needle, SortBy},
    practice,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, ElementId, Entity, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, ScrollStrategy,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    UniformListScrollHandle, Window,
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, Sizable as _,
        button::Button,
        h_flex,
        input::{Input, InputEvent, InputState},
        menu::ContextMenuExt as _,
        scroll::ScrollableElement as _,
        tooltip::Tooltip,
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px, uniform_list,
};
use rust_i18n::t;
use std::{collections::HashSet, ops::Range};

pub const SORTS: [SortBy; 4] = [SortBy::Word, SortBy::Class, SortBy::Skill, SortBy::Created];

const ROW_HEIGHT: f32 = 32.;
/// The space at the sides of a cell.
const CELL: f32 = 12.;
const TILE_GAP: f32 = 6.;

/// All words of a book, or some that have been searched for.
pub struct ListPage {
    /// The numbers of the words that have been found. `None` for all.
    pub scope: Option<HashSet<i64>>,
    /// Of the page. Empty for all words.
    pub title: Title,
    pub order: Order,
    pub filter: Entity<InputState>,
    pub content: Content,
    pub selected: Option<i64>,
    /// Shows the groups instead of the words.
    pub by_group: bool,
    table: Held<UniformListScrollHandle>,
    rows: Rows,
    tiles: UniformListScrollHandle,
    _subscription: Subscription,
}

impl ListPage {
    pub fn relabel(&self, window: &mut Window, cx: &mut App) {
        let hint = t!("book.filter").into_owned();
        self.filter
            .update(cx, |input, cx| input.set_placeholder(hint, window, cx));
    }

    pub fn new(
        scope: Option<HashSet<i64>>,
        window: &mut Window,
        cx: &mut Context<AppView>,
    ) -> Self {
        let hint = t!("book.filter").into_owned();
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        // Text that an input method has not finished yet does not count as a change.
        let changed = |app: &mut AppView, _, event: &InputEvent, cx: &mut Context<_>| {
            if matches!(event, InputEvent::Change) {
                app.filter_changed(cx);
            }
        };
        Self {
            scope,
            title: Title::None,
            order: Order::default(),
            _subscription: cx.subscribe(&filter, changed),
            filter,
            content: Content::default(),
            selected: None,
            by_group: false,
            table: Held::new(UniformListScrollHandle::new()),
            rows: Rows::new(px(56.)),
            tiles: UniformListScrollHandle::new(),
        }
    }

    fn needle(&self, cx: &App) -> Needle {
        Needle::new(&self.filter.read(cx).value())
    }

    pub fn is_filtered(&self, cx: &App) -> bool {
        !self.needle(cx).is_empty()
    }

    /// Whether a word is there but hidden by the filter.
    pub fn hides(&self, word: &Word, cx: &App) -> bool {
        !self.needle(cx).matches(word)
    }

    /// Call after the words, the order or the filter have changed. The list stays where it is.
    pub fn arrange(&mut self, words: &[Word], language: Language, cx: &App) {
        let is_in = |w: &&Word| self.scope.as_ref().is_none_or(|s| s.contains(&w.id));
        let words = words.iter().filter(is_in);
        self.content = Content::new(words, language, self.order, &self.needle(cx));
        let top = self.rows.logical_scroll_top();
        self.rows.reset(self.content.row_count());
        self.rows.scroll_to(top);
        let selected = self.selected;
        self.selected = selected.filter(|id| self.content.row_of(*id).is_some());
    }

    pub fn show_top(&self) {
        self.scroll_to(0);
    }

    fn scroll_to(&self, row: usize) {
        self.table.scroll_to_item_strict(row, ScrollStrategy::Top);
        self.rows.scroll_to(gpui_kit::ListOffset {
            item_ix: row,
            offset_in_item: px(0.),
        });
    }

    pub fn select(&mut self, id: Option<i64>) {
        let row = id.and_then(|id| self.content.row_of(id));
        self.selected = id.filter(|_| row.is_some());
        if let Some(row) = row {
            self.table.scroll_to_item(row, ScrollStrategy::Nearest);
            self.rows.scroll_to_reveal_item(row);
        }
    }

    /// The selected word, unless the index hides it.
    pub fn selected(&self) -> Option<i64> {
        self.selected.filter(|_| !self.by_group)
    }

    /// Shows the groups, starting at the one that is on the screen now.
    pub fn show_index(&mut self, room: f32) {
        let row = if columns::table(room).is_some() {
            first_row(&self.table, self.content.row_count())
        } else {
            self.rows.logical_scroll_top().item_ix
        };
        self.by_group = true;
        let line = self.content.group_of(row) / self.tiles_per_line(room);
        self.tiles.scroll_to_item_strict(line, ScrollStrategy::Top);
    }

    pub fn go_to_group(&mut self, group: usize) {
        self.by_group = false;
        self.scroll_to(self.content.row_of_group(group));
    }

    fn tiles_per_line(&self, room: f32) -> usize {
        let width = match self.order.by {
            SortBy::Word => 92.,
            _ => 160.,
        };
        let lines = (room - 2. * CELL + TILE_GAP) / (width + TILE_GAP);
        (lines as usize).max(1)
    }

    pub fn render(&self, book: &Book, room: f32, cx: &mut Context<AppView>) -> AnyElement {
        let body = if self.content.ids().is_empty() {
            self.render_nothing(cx)
        } else if self.by_group {
            self.render_index(book.language(), room, cx)
        } else {
            self.render_words(book.language(), room, cx)
        };
        v_flex()
            .size_full()
            .child(self.render_filter(cx))
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    fn render_filter(&self, cx: &Context<AppView>) -> impl IntoElement + use<> {
        let muted = cx.theme().muted_foreground;
        let input = Input::new(&self.filter)
            .id("filter")
            .small()
            .aria_label(t!("book.filter").into_owned())
            .prefix(super::bar::icon("list-filter").small().text_color(muted))
            .cleanable(true);
        let found = self.scope.as_ref().map(|scope| {
            let count = text::count(scope.len());
            let found = t!("book.found", count = count).into_owned();
            div().flex_1().min_w_0().truncate().child(found)
        });
        h_flex()
            .flex_none()
            .w_full()
            .px(px(10.))
            .py(px(7.))
            .gap_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .when(found.is_some(), |this| this.bg(cx.theme().list_active))
            .children(found)
            .child(
                div()
                    .id("filter-box")
                    .flex_1()
                    .min_w_0()
                    .tooltip(|window, cx| {
                        Tooltip::new(t!("book.filter_tip").into_owned()).build(window, cx)
                    })
                    .child(input),
            )
    }

    fn render_nothing(&self, cx: &Context<AppView>) -> AnyElement {
        if !self.is_filtered(cx) {
            return message(None, t!("book.no_match").into_owned(), cx).into_any_element();
        }
        let needle = self.filter.read(cx).value();
        let text = t!("book.no_filter_match", text = needle.trim()).into_owned();
        let clear = Button::new("clear-filter")
            .label(t!("book.clear_filter").into_owned())
            .on_click(cx.listener(|app, _, window, cx| {
                app.clear_filter(window, cx);
            }));
        message(None, text, cx).child(clear).into_any_element()
    }

    fn render_words(&self, language: Language, room: f32, cx: &mut Context<AppView>) -> AnyElement {
        let columns = columns::table(room);
        let over = self.overlays(columns.is_some(), language, cx);
        let Some(columns) = columns else {
            let render = cx.processor(move |app: &mut AppView, i: usize, window, cx| {
                app.render_row(i, None, window, cx)
                    .unwrap_or_else(|| div().into_any_element())
            });
            return self.rows.render(render, over);
        };
        let render = cx.processor(move |app: &mut AppView, range: Range<usize>, window, cx| {
            let row = |i| app.render_row(i, Some(columns), window, cx);
            range.filter_map(row).collect::<Vec<_>>()
        });
        let rows = uniform_list("words", self.content.row_count(), render);
        let body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(rows.track_scroll(&self.table).size_full())
            .children(over)
            .vertical_scrollbar(&self.table);
        v_flex()
            .size_full()
            .child(self.render_header(columns, cx))
            .child(body)
            .into_any_element()
    }

    fn render_header(&self, columns: Columns, cx: &Context<AppView>) -> impl IntoElement + use<> {
        let plain = |label: String| div().px(px(CELL)).child(label).into_any_element();
        let sorted = |by: SortBy, label: String, at_end: bool| {
            let hover = cx.theme().secondary_hover;
            let current = Some(self.order).filter(|o| o.by == by);
            let arrow = current.map(|o| super::bar::icon(o.arrow()).size_3());
            h_flex()
                .id(("sort", by as usize))
                .test_support()
                .size_full()
                .px(px(CELL))
                .gap_1()
                .when(at_end, |this| this.justify_end())
                .when(current.is_some(), |this| {
                    this.text_color(cx.theme().foreground)
                })
                .cursor_pointer()
                .hover(move |this| this.bg(hover))
                .child(label)
                .children(arrow)
                .on_click(cx.listener(move |app, _, _, cx| app.sort(by, cx)))
                .into_any_element()
        };
        cells(
            columns,
            [
                sorted(SortBy::Word, t!("field.word").into_owned(), false),
                plain(t!("field.reading").into_owned()),
                sorted(SortBy::Class, t!("field.kind").into_owned(), false),
                plain(t!("field.meaning").into_owned()),
                plain(t!("field.companion").into_owned()),
                sorted(SortBy::Skill, t!("field.skill").into_owned(), true),
            ],
        )
        .h(px(ROW_HEIGHT))
        .text_color(cx.theme().muted_foreground)
        .border_b_1()
        .border_color(cx.theme().border)
    }

    /// Drawn over the rows: the header of the group at the top, which stays there while the rows
    /// scroll under it, and beside a held scrollbar thumb, the group it has reached.
    fn overlays(
        &self,
        wide: bool,
        language: Language,
        cx: &mut Context<AppView>,
    ) -> Vec<AnyElement> {
        let Some(last) = self.content.row_count().checked_sub(1) else {
            return Vec::new();
        };
        let top = if wide {
            top_of(&self.table, last + 1).floor() as usize
        } else {
            self.rows.logical_scroll_top().item_ix
        };
        let group = self.content.group_of(top.min(last));
        let Some(section) = self.content.groups().get(group) else {
            return Vec::new();
        };
        let label = div()
            .native(language, cx)
            .child(text::group(&section.group, language));
        let bubble = if wide {
            self.table.bubble(label, cx)
        } else {
            self.rows.bubble(label, cx)
        };
        let header = group_header("group-pinned", section, language, cx);
        let pinned = div().absolute().top_0().left_0().w_full().child(header);
        [Some(pinned.into_any_element()), bubble]
            .into_iter()
            .flatten()
            .collect()
    }

    fn render_index(&self, language: Language, room: f32, cx: &mut Context<AppView>) -> AnyElement {
        let per_line = self.tiles_per_line(room);
        let lines = self.content.groups().len().div_ceil(per_line);
        let render = cx.processor(move |app: &mut AppView, range: Range<usize>, _, cx| {
            let Some(page) = app.list_page() else {
                return Vec::new();
            };
            let groups = page.content.groups();
            let line = |line: usize| {
                let first = line * per_line;
                let tile = |i: usize| match groups.get(i) {
                    Some(group) => tile(i, group, language, cx),
                    None => div().flex_1().into_any_element(),
                };
                h_flex()
                    .w_full()
                    .h(px(62.))
                    .px(px(CELL))
                    .gap(px(TILE_GAP))
                    .children((first..first + per_line).map(tile))
            };
            range.map(line).collect::<Vec<_>>()
        });
        div()
            .size_full()
            .pt(px(6.))
            .child(
                uniform_list("groups", lines, render)
                    .track_scroll(&self.tiles)
                    .size_full(),
            )
            .vertical_scrollbar(&self.tiles)
            .into_any_element()
    }

    /// The number of words, on the left of the command bar.
    pub fn render_lead(&self, cx: &Context<AppView>) -> Option<AnyElement> {
        let shown = self.content.ids().len();
        if shown == 0 || self.by_group {
            return None;
        }
        let mut count = text::count(self.content.total);
        if self.is_filtered(cx) {
            count = format!("{} / {count}", text::count(shown));
        }
        let practiced = text::count(self.content.practiced);
        let lines = [
            t!("book.count", count = count).into_owned(),
            t!("book.practiced", count = practiced).into_owned(),
        ];
        Some(lead(lines, cx))
    }
}

/// Texts on the left of a command bar.
pub fn lead(texts: [String; 2], cx: &App) -> AnyElement {
    h_flex()
        .flex_1()
        .flex_wrap()
        .gap_x(px(14.))
        .px_2()
        .text_color(cx.theme().muted_foreground)
        .children(texts)
        .into_any_element()
}

/// The first row of a table that is at least half visible.
fn first_row(table: &UniformListScrollHandle, count: usize) -> usize {
    top_of(table, count).round() as usize
}

/// Which row is at the top of a table, with the part of it that has scrolled away.
fn top_of(table: &UniformListScrollHandle, count: usize) -> f32 {
    let state = table.0.borrow();
    let Some(size) = state.last_item_size.filter(|_| count > 0) else {
        return 0.;
    };
    let row_height = size.contents.height / count as f32;
    (-state.base_handle.offset().y / row_height).max(0.)
}

impl AppView {
    /// `columns` are those of the table, if there is one.
    fn render_row(
        &self,
        row: usize,
        columns: Option<Columns>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let book = self.book.as_ref()?;
        let (page, language) = (book.list()?, book.language());
        let id = match page.content.row(row)? {
            Row::Header(group) => {
                let section = &page.content.groups()[group];
                return Some(group_header(("group-header", group), section, language, cx));
            }
            Row::Word(id) => id,
        };
        let word = book.word(id)?;
        let selected = page.selected == Some(id);
        let app = cx.entity();
        let content = match columns {
            Some(columns) => table_row(word, language, columns, window, cx),
            None => narrow_row(word, language, page.order.by, cx),
        };
        let theme = cx.theme();
        let row = content
            .id(("word", id as u64))
            .test_support()
            .relative()
            .border_b_1()
            .border_color(theme.border)
            .map(|this| {
                if selected {
                    this.bg(theme.list_active).child(selection_mark(cx))
                } else {
                    let hover = theme.list_hover;
                    this.hover(move |this| this.bg(hover))
                }
            })
            .when(selected, |this| this.aria_selected(true))
            .on_click(cx.listener(move |app, event: &ClickEvent, window, cx| {
                app.select_word(id, window, cx);
                if event.click_count() == 2 {
                    app.open_selected(window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |app, _, window, cx| app.select_word(id, window, cx)),
            )
            .context_menu(move |menu, window, cx| {
                let items = app.read(cx).selection_items();
                Items::menu_for(&items, menu, &app.downgrade(), window, cx)
            });
        Some(row.into_any_element())
    }
}

/// The line at the left edge of a selected row. The row has to be `relative`.
pub fn selection_mark(cx: &App) -> gpui_kit::Div {
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .w(px(3.))
        .bg(cx.theme().list_active_border)
}

/// The cells of one row of the table.
fn cells(columns: Columns, contents: [AnyElement; 6]) -> Div {
    let widths = [
        columns.word,
        columns.reading,
        columns.class,
        columns.meaning,
        columns.companion,
        columns.skill,
    ];
    let cells = widths.into_iter().zip(contents);
    let cells = cells.map(|(width, content)| div().flex_none().w(px(width)).child(content));
    h_flex().w_full().flex_none().children(cells)
}

/// The form that is learned together with the word.
fn companion(word: &Word, language: Language) -> &str {
    let form = language.companion(&word.entry.class);
    let form = form.and_then(|label| word.entry.form(label));
    form.map_or("", |f| match f.value.is_empty() {
        true => &f.reading,
        false => &f.value,
    })
}

fn table_row(
    word: &Word,
    language: Language,
    columns: Columns,
    window: &mut Window,
    cx: &App,
) -> Div {
    let e = &word.entry;
    let mut native = |name, text: &str, width| {
        let cell = div().px(px(CELL)).native(language, cx);
        let text = long_text((name, word.id as u64), text.to_owned(), width, window);
        cell.child(text).into_any_element()
    };
    let room = |width| width - 2. * CELL;
    let first = native("cell-word", &e.word, room(columns.word));
    let reading = native("cell-reading", &e.reading, room(columns.reading));
    let companion = companion(word, language);
    let companion = native("cell-companion", companion, room(columns.companion));
    let meaning = text::meanings(&e.meanings);
    let id = ("cell-meaning", word.id as u64);
    let meaning = long_text(id, meaning, room(columns.meaning), window);
    let skill = text::percent(practice::skill(&word.log));
    cells(
        columns,
        [
            first,
            reading,
            div()
                .pl(px(CELL))
                .child(badge(text::badge(word, language), cx))
                .into_any_element(),
            div().px(px(CELL)).child(meaning).into_any_element(),
            companion,
            div()
                .px(px(CELL))
                .text_right()
                .child(skill)
                .into_any_element(),
        ],
    )
    .h(px(ROW_HEIGHT))
}

fn narrow_row(word: &Word, language: Language, by: SortBy, cx: &App) -> Div {
    let e = &word.entry;
    let muted = cx.theme().muted_foreground;
    let line = |left: Div, right: AnyElement| {
        h_flex()
            .gap_3()
            .child(left.flex_1().min_w_0().truncate())
            .child(div().flex_none().max_w(px(150.)).truncate().child(right))
    };
    let first = h_flex()
        .gap_2()
        .items_end()
        .native(language, cx)
        .child(div().text_base().min_w_0().truncate().child(e.word.clone()))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(muted)
                .child(e.reading.clone()),
        );
    let note = match by {
        SortBy::Skill => div().child(text::percent(practice::skill(&word.log))),
        _ => div()
            .native(language, cx)
            .child(companion(word, language).to_owned()),
    };
    v_flex()
        .w_full()
        .pl(px(CELL))
        .pr(px(16.))
        .py(px(6.))
        .child(line(
            first,
            badge(text::badge(word, language), cx).into_any_element(),
        ))
        .child(line(
            div().child(text::meanings(&e.meanings)),
            note.text_color(muted).into_any_element(),
        ))
}

/// Text that shows all of itself in a tooltip when it does not fit.
fn long_text(
    id: (&'static str, u64),
    text: impl Into<SharedString>,
    width: f32,
    window: &mut Window,
) -> AnyElement {
    let text = text.into();
    let style = window.text_style();
    let size = style.font_size.to_pixels(window.rem_size());
    let run = style.to_run(text.len());
    let line = window
        .text_system()
        .shape_line(text.clone(), size, &[run], None);
    let fits = line.width <= px(width);
    div()
        .id(id)
        .truncate()
        .child(text.clone())
        .when(!fits, |this| {
            this.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        })
        .into_any_element()
}

fn group_header(
    id: impl Into<ElementId>,
    section: &Section,
    language: Language,
    cx: &mut Context<AppView>,
) -> AnyElement {
    let hover = cx.theme().secondary_hover;
    h_flex()
        .id(id)
        .test_support()
        .w_full()
        .h(px(ROW_HEIGHT))
        .px(px(CELL))
        .bg(cx.theme().muted)
        .cursor_pointer()
        .hover(move |this| this.bg(hover))
        .font_weight(FontWeight::SEMIBOLD)
        .native(language, cx)
        .child(text::group(&section.group, language))
        .on_click(cx.listener(|app, _, _, cx| app.show_index(true, cx)))
        .into_any_element()
}

fn tile(i: usize, section: &Section, language: Language, cx: &Context<AppView>) -> AnyElement {
    let hover = cx.theme().list_hover;
    let count = text::count(section.count);
    v_flex()
        .id(("group", i))
        .test_support()
        .flex_1()
        .min_w_0()
        .h(px(56.))
        .px_3()
        .justify_center()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .cursor_pointer()
        .hover(move |this| this.bg(hover))
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .native(language, cx)
                .child(text::group(&section.group, language)),
        )
        .child(
            div()
                .text_color(cx.theme().muted_foreground)
                .child(t!("book.count", count = count).into_owned()),
        )
        .on_click(cx.listener(move |app, _, _, cx| app.go_to_group(i, cx)))
        .into_any_element()
}
