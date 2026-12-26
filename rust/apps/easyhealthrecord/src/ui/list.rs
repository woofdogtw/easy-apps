//! The list of records: a table when there is room, otherwise rows below the names of the values.

use super::{
    app::AppView,
    bar::Items,
    columns::{self, Columns},
    content::{Content, Row},
    rows::{Held, Rows},
    text,
};
use crate::health::{Kind, Record, stats::Month};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, FontWeight, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Pixels, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, UniformListScrollHandle, Window,
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, h_flex, menu::ContextMenuExt as _, scroll::ScrollableElement as _,
        tooltip::Tooltip, v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px, uniform_list,
};
use rust_i18n::t;

const ROW_HEIGHT: f32 = 32.;
/// The space at the sides of the narrow rows, the right one with the scroll bar.
const SIDES: (f32, f32) = (12., 16.);

/// All records of one kind.
pub struct ListPage {
    pub kind: Kind,
    pub content: Content,
    pub selected: Option<i64>,
    /// Shows the months instead of the records.
    pub by_month: bool,
    table: Held<UniformListScrollHandle>,
    rows: Rows,
    months: UniformListScrollHandle,
}

impl ListPage {
    pub fn new(kind: Kind, content: Content) -> Self {
        let page = Self {
            kind,
            content,
            selected: None,
            by_month: false,
            table: Held::new(UniformListScrollHandle::new()),
            rows: Rows::new(px(66.)),
            months: UniformListScrollHandle::new(),
        };
        page.show_newest();
        page
    }

    fn reset_rows(&self) {
        self.rows.reset(self.content.row_count());
    }

    /// Call after the rows have changed. Scrolls to the newest record.
    pub fn show_newest(&self) {
        self.reset_rows();
        self.rows.scroll_to_end();
        self.table.scroll_to_bottom();
    }

    /// Call after the rows have changed. Selects a record and scrolls to it.
    pub fn select_changed(&mut self, id: Option<i64>) {
        let top = self.rows.logical_scroll_top();
        self.reset_rows();
        self.rows.scroll_to(top);
        self.select(id);
    }

    pub fn select(&mut self, id: Option<i64>) {
        self.selected = id.filter(|id| self.content.get(*id).is_some());
        if let Some(row) = self.selected.and_then(|id| self.content.row_of(id)) {
            self.table.scroll_to_item(row, ScrollStrategy::Nearest);
            self.rows.scroll_to_reveal_item(row);
        }
    }

    /// The selected record, unless the list of months hides it.
    pub fn selected(&self) -> Option<&Record> {
        self.content.get(self.selected.filter(|_| !self.by_month)?)
    }

    /// Shows the months, starting at the one that is on the screen now.
    pub fn show_months(&mut self, room: f32) {
        let row = if columns::table(self.kind, room).is_some() {
            first_row(&self.table, self.content.row_count())
        } else {
            self.rows.logical_scroll_top().item_ix
        };
        self.by_month = true;
        self.months
            .scroll_to_item_strict(self.content.month_of(row), ScrollStrategy::Top);
    }

    pub fn go_to_month(&mut self, month: usize) {
        let row = self.content.row_of_month(month);
        self.by_month = false;
        self.table.scroll_to_item_strict(row, ScrollStrategy::Top);
        self.rows.scroll_to(gpui_kit::ListOffset {
            item_ix: row,
            offset_in_item: px(0.),
        });
    }

    pub fn render(&self, room: f32, cx: &mut Context<AppView>) -> AnyElement {
        if self.content.shown().is_empty() {
            return div()
                .p_6()
                .text_color(cx.theme().muted_foreground)
                .child(t!("book.no_match").into_owned())
                .into_any_element();
        }
        if self.by_month {
            return self.render_months(cx);
        }
        let header = match columns::table(self.kind, room) {
            Some(columns) => table_header(self.kind, &columns),
            None => names(self.kind, room),
        };
        let header = header
            .text_color(cx.theme().muted_foreground)
            .border_b_1()
            .border_color(cx.theme().border);
        let wide = columns::table(self.kind, room).is_some();
        let over = self.overlays(wide, cx);
        let body = div().relative().flex_1().min_h_0();
        let body = if let Some(columns) = columns::table(self.kind, room) {
            let render = cx.processor(
                move |app: &mut AppView, range: std::ops::Range<usize>, window, cx| {
                    let row = |i| app.render_row(i, room, Some(&columns), window, cx);
                    range.filter_map(row).collect::<Vec<_>>()
                },
            );
            let rows = uniform_list("records", self.content.row_count(), render);
            body.child(rows.track_scroll(&self.table).size_full())
                .children(over)
                .vertical_scrollbar(&self.table)
        } else {
            let render = cx.processor(move |app: &mut AppView, i: usize, window, cx| {
                app.render_row(i, room, None, window, cx)
                    .unwrap_or_else(|| div().into_any_element())
            });
            body.child(self.rows.render(render, over))
        };
        v_flex()
            .size_full()
            .child(header)
            .child(body)
            .into_any_element()
    }

    /// Drawn over the rows: the header of the month at the top, which stays there while the rows
    /// scroll under it, and beside a held scrollbar thumb, the month it has reached.
    fn overlays(&self, wide: bool, cx: &mut Context<AppView>) -> Vec<AnyElement> {
        let Some(last) = self.content.row_count().checked_sub(1) else {
            return Vec::new();
        };
        let top = if wide {
            top_of(&self.table, last + 1).floor() as usize
        } else {
            self.rows.logical_scroll_top().item_ix
        };
        let index = self.content.month_of(top.min(last));
        let Some(month) = self.content.months().get(index) else {
            return Vec::new();
        };
        let label = text::month(month.year_month);
        let bubble = if wide {
            self.table.bubble(label, cx)
        } else {
            self.rows.bubble(label, cx)
        };
        let header = month_header("month-pinned", month, cx);
        let pinned = div().absolute().top_0().left_0().w_full().child(header);
        [Some(pinned.into_any_element()), bubble]
            .into_iter()
            .flatten()
            .collect()
    }

    fn render_months(&self, cx: &mut Context<AppView>) -> AnyElement {
        let render = cx.processor(|app: &mut AppView, range: std::ops::Range<usize>, _, cx| {
            let Some(page) = app.list_page() else {
                return Vec::new();
            };
            let months = page.content.months().get(range.clone());
            range
                .zip(months.unwrap_or_default())
                .map(|(i, month)| month_row(i, month, cx))
                .collect::<Vec<_>>()
        });
        div()
            .size_full()
            .child(
                uniform_list("months", self.content.months().len(), render)
                    .track_scroll(&self.months)
                    .size_full(),
            )
            .vertical_scrollbar(&self.months)
            .into_any_element()
    }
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
        room: f32,
        columns: Option<&Columns>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let page = self.list_page()?;
        let record = match page.content.row(row)? {
            Row::Month(month) => return Some(month_header(("month-header", row), month, cx)),
            Row::Item(record) => record,
        };
        let id = record.id;
        let selected = page.selected == Some(id);
        let app = cx.entity();
        let content = match columns {
            Some(columns) => table_row(page, record, columns, window),
            None => narrow_row(page, record, room, cx),
        };
        let theme = cx.theme();
        let row = content
            .id(("record", id as u64))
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
                app.select_record(id, window, cx);
                if event.click_count() == 2 {
                    app.open_selected(window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |app, _, window, cx| app.select_record(id, window, cx)),
            )
            .context_menu(move |menu, _, cx| {
                let items = app.read(cx).selection_items();
                Items::menu_for(&items, menu, app.downgrade())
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
fn table_cells(
    columns: &Columns,
    time: AnyElement,
    values: Vec<AnyElement>,
    meal: AnyElement,
    comment: AnyElement,
) -> gpui_kit::Div {
    let cell = |width: f32| div().flex_none().w(px(width));
    let numbers = columns.values.iter().zip(values);
    h_flex()
        .w_full()
        .flex_none()
        .child(cell(columns.time).pl_3().truncate().child(time))
        .children(numbers.map(|(width, value)| cell(*width).pr_1().text_right().child(value)))
        .children(
            columns
                .meal
                .map(|width| cell(width).pl_3().truncate().child(meal)),
        )
        .child(cell(columns.comment).pl_3().truncate().child(comment))
}

fn table_header(kind: Kind, columns: &Columns) -> gpui_kit::Div {
    let name = |key: &str| {
        if columns.two_lines {
            let lines = text::text("short", key);
            let lines = lines.split('|').map(str::to_owned).collect::<Vec<_>>();
            v_flex().children(lines).into_any_element()
        } else {
            text::text("field", key).into_any_element()
        }
    };
    let field = |key: &str| text::text("field", key).into_any_element();
    let values = kind.fields().iter().map(|f| name(f.name)).collect();
    table_cells(
        columns,
        field("time"),
        values,
        field("meal"),
        field("comment"),
    )
    .items_end()
    .py_1()
    .line_height(px(17.))
}

fn table_row(
    page: &ListPage,
    record: &Record,
    columns: &Columns,
    window: &mut Window,
) -> gpui_kit::Div {
    let e = &record.entry;
    let value = |(i, v)| page.content.text(i, v).into_any_element();
    let values = e.values.iter().copied().enumerate().map(value).collect();
    let comment = text::single_line(&e.comment);
    table_cells(
        columns,
        text::moment(e.time).into_any_element(),
        values,
        text::meal(e.meal).into_any_element(),
        long_text(record.id, comment, px(columns.comment - 12.), window),
    )
    .h(px(ROW_HEIGHT))
}

/// The place of each value, the same for the names and for every row.
fn grid(kind: Kind, room: f32, cells: Vec<String>) -> gpui_kit::Div {
    let width = columns::cell(kind, room - SIDES.0 - SIDES.1);
    let cell = |text| div().flex_none().w(px(width)).truncate().child(text);
    h_flex().flex_wrap().children(cells.into_iter().map(cell))
}

/// The names of the values above the narrow rows.
fn names(kind: Kind, room: f32) -> gpui_kit::Div {
    let mut names: Vec<_> = kind
        .fields()
        .iter()
        .map(|f| text::text("field", f.name))
        .collect();
    if kind == Kind::Glucose {
        names.push(text::text("field", "meal"));
    }
    div()
        .flex_none()
        .w_full()
        .pl(px(SIDES.0))
        .pr(px(SIDES.1))
        .py(px(6.))
        .child(grid(kind, room, names))
}

fn narrow_row(page: &ListPage, record: &Record, room: f32, cx: &App) -> gpui_kit::Div {
    let e = &record.entry;
    let value = |(i, v)| page.content.text(i, v);
    let mut values: Vec<_> = e.values.iter().copied().enumerate().map(value).collect();
    if page.kind == Kind::Glucose {
        values.push(text::meal(e.meal));
    }
    let comment = text::single_line(&e.comment);
    let head = h_flex()
        .items_start()
        .gap_3()
        .text_color(cx.theme().muted_foreground)
        .child(div().flex_none().child(text::moment(e.time)))
        .when(!comment.is_empty(), |this| {
            let comment = div().line_clamp(2).text_ellipsis().child(comment);
            this.child(comment.flex_1().min_w_0())
        });
    v_flex()
        .w_full()
        .pl(px(SIDES.0))
        .pr(px(SIDES.1))
        .py(px(6.))
        .child(head)
        .child(grid(page.kind, room, values).text_base())
}

/// Text that shows all of itself in a tooltip when it does not fit.
fn long_text(id: i64, text: String, width: Pixels, window: &mut Window) -> AnyElement {
    let text = SharedString::from(text);
    let style = window.text_style();
    let size = style.font_size.to_pixels(window.rem_size());
    let run = style.to_run(text.len());
    let line = window
        .text_system()
        .shape_line(text.clone(), size, &[run], None);
    let fits = line.width <= width;
    div()
        .id(("comment", id as u64))
        .truncate()
        .child(text.clone())
        .when(!fits, |this| {
            this.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        })
        .into_any_element()
}

fn month_header(id: impl Into<ElementId>, month: &Month, cx: &mut Context<AppView>) -> AnyElement {
    let hover = cx.theme().secondary_hover;
    h_flex()
        .id(id)
        .test_support()
        .w_full()
        .h(px(ROW_HEIGHT))
        .px_3()
        .bg(cx.theme().muted)
        .cursor_pointer()
        .hover(move |this| this.bg(hover))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text::month(month.year_month))
        .on_click(cx.listener(|app, _, _, cx| app.show_months(true, cx)))
        .into_any_element()
}

fn month_row(i: usize, month: &Month, cx: &mut Context<AppView>) -> AnyElement {
    let hover = cx.theme().list_hover;
    v_flex()
        .id(("month", i))
        .test_support()
        .w_full()
        .h(px(56.))
        .px_3()
        .justify_center()
        .border_b_1()
        .border_color(cx.theme().border)
        .cursor_pointer()
        .hover(move |this| this.bg(hover))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(text::month(month.year_month)),
        )
        .child(
            div()
                .text_color(cx.theme().muted_foreground)
                .child(t!("book.count", count = month.range.len()).into_owned()),
        )
        .on_click(cx.listener(move |app, _, _, cx| app.go_to_month(i, cx)))
        .into_any_element()
}
