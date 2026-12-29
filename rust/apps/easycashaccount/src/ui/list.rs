//! The list of transactions: a table when there is room, rows of two lines otherwise.

use super::{
    app::AppView,
    bar::Items,
    content::{Content, Row},
    rows::{Held, Rows},
    text,
};
use crate::ledger::{Kind, Money, Transaction, stats::Month};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Pixels, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, UniformListScrollHandle, Window,
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, h_flex, menu::ContextMenuExt as _, scroll::ScrollableElement as _,
        tooltip::Tooltip, v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px, relative, uniform_list,
};
use rust_i18n::t;

const ROW_HEIGHT: f32 = 32.;
const DATE_WIDTH: f32 = 98.;
const TYPE_WIDTH: f32 = 90.;
const KIND_WIDTH: f32 = 70.;
const MONEY_WIDTH: f32 = 106.;

/// One page of transactions: the whole database, or the result of a search.
pub struct ListPage {
    pub content: Content,
    pub found: bool,
    pub selected: Option<i64>,
    /// Shows the months instead of the transactions.
    pub by_month: bool,
    table: Held<UniformListScrollHandle>,
    rows: Rows,
    months: UniformListScrollHandle,
}

impl ListPage {
    pub fn new(content: Content, found: bool) -> Self {
        let page = Self {
            content,
            found,
            selected: None,
            by_month: false,
            table: Held::new(UniformListScrollHandle::new()),
            rows: Rows::new(px(64.)),
            months: UniformListScrollHandle::new(),
        };
        page.show_newest();
        page
    }

    fn reset_rows(&self) {
        self.rows.reset(self.content.row_count());
    }

    /// Call after the rows have changed. Scrolls to the newest transaction.
    pub fn show_newest(&self) {
        self.reset_rows();
        self.rows.scroll_to_end();
        self.table.scroll_to_bottom();
    }

    /// Call after the rows have changed. Selects a transaction and scrolls to it.
    pub fn select_changed(&mut self, no: Option<i64>) {
        let top = self.rows.logical_scroll_top();
        self.reset_rows();
        self.rows.scroll_to(top);
        self.select(no);
    }

    pub fn select(&mut self, no: Option<i64>) {
        self.selected = no.filter(|no| self.content.get(*no).is_some());
        if let Some(row) = self.selected.and_then(|no| self.content.row_of(no)) {
            self.table.scroll_to_item(row, ScrollStrategy::Nearest);
            self.rows.scroll_to_reveal_item(row);
        }
    }

    /// The selected transaction, unless the list of months hides it.
    pub fn selected(&self) -> Option<&Transaction> {
        self.content.get(self.selected.filter(|_| !self.by_month)?)
    }

    /// Shows the months, starting at the one that is on the screen now.
    pub fn show_months(&mut self, wide: bool) {
        let row = if wide {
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

    pub fn render(&self, wide: bool, cx: &mut Context<AppView>) -> AnyElement {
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
        let border = cx.theme().border;
        let over = self.overlays(wide, cx);
        let body = if wide {
            let count = self.content.row_count();
            let rows = uniform_list(
                "transactions",
                count,
                cx.processor(
                    |app: &mut AppView, range: std::ops::Range<usize>, window, cx| {
                        range
                            .filter_map(|i| app.render_row(i, true, window, cx))
                            .collect::<Vec<_>>()
                    },
                ),
            )
            .track_scroll(&self.table)
            .size_full();
            let body = div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(rows)
                .children(over)
                .vertical_scrollbar(&self.table);
            v_flex()
                .size_full()
                .child(table_header(cx).border_b_1().border_color(border))
                .child(body)
        } else {
            let render = cx.processor(|app: &mut AppView, i: usize, window, cx| {
                app.render_row(i, false, window, cx)
                    .unwrap_or_else(|| div().into_any_element())
            });
            v_flex().size_full().child(self.rows.render(render, over))
        };
        body.into_any_element()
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
        let header = month_header("month-pinned", month, wide, cx);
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
    fn render_row(
        &mut self,
        row: usize,
        wide: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let page = self.list_page()?;
        let t = match page.content.row(row)? {
            Row::Month(month) => {
                return Some(month_header(("month-header", row), month, wide, cx));
            }
            Row::Item(t) => t,
        };
        let no = t.no;
        let selected = page.selected == Some(no);
        let app = cx.entity();
        let content = if wide {
            table_row(t, window, cx)
        } else {
            two_lines(t)
        };
        let theme = cx.theme();
        let row = content
            .id(("transaction", no as u64))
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
                app.select_transaction(no, window, cx);
                if event.click_count() == 2 {
                    app.open_selected(window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |app, _, window, cx| app.select_transaction(no, window, cx)),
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

fn table_header(cx: &App) -> gpui_kit::Div {
    let column = |key: &str| text::text("column", key);
    table_cells(
        column("date").into_any_element(),
        column("type").into_any_element(),
        column("kind").into_any_element(),
        column("money").into_any_element(),
        column("descript").into_any_element(),
        column("location").into_any_element(),
    )
    .text_color(cx.theme().muted_foreground)
}

fn table_cells(
    date: AnyElement,
    type_name: AnyElement,
    kind: AnyElement,
    money: AnyElement,
    descript: AnyElement,
    location: AnyElement,
) -> gpui_kit::Div {
    let cell = |child| div().px_2().truncate().child(child);
    let fixed = |width, child| cell(child).flex_none().w(px(width));
    let share = |part, child| cell(child).min_w_0().w(relative(part));
    h_flex()
        .w_full()
        .flex_none()
        .h(px(ROW_HEIGHT))
        .child(fixed(DATE_WIDTH, date))
        .child(fixed(TYPE_WIDTH, type_name))
        .child(fixed(KIND_WIDTH, kind))
        .child(fixed(MONEY_WIDTH, money).text_right())
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .child(share(0.58, descript))
                .child(share(0.42, location)),
        )
}

fn table_row(t: &Transaction, window: &mut Window, cx: &App) -> gpui_kit::Div {
    let e = &t.entry;
    // The room for the last two columns, without the file list and the paddings.
    let fixed = DATE_WIDTH + TYPE_WIDTH + KIND_WIDTH + MONEY_WIDTH;
    let room = window.viewport_size().width - px(super::app::FILES_WIDTH + fixed);
    let mut long = |name: &'static str, text: &str, width: Pixels| {
        long_text(name, t.no, text::single_line(text), width - px(16.), window)
    };
    let type_name = long("type", &e.type_name, px(TYPE_WIDTH));
    let descript = long("descript", &e.descript, room * 0.58);
    let location = long("location", &e.location, room * 0.42);
    table_cells(
        text::date(e.date).into_any_element(),
        type_name,
        kind_text(e.kind, cx),
        money_text(e.money, cx),
        descript,
        location,
    )
}

/// Text that shows all of itself in a tooltip when it does not fit.
fn long_text(
    name: &'static str,
    no: i64,
    text: String,
    width: Pixels,
    window: &mut Window,
) -> AnyElement {
    let text = SharedString::from(text);
    let style = window.text_style();
    let size = style.font_size.to_pixels(window.rem_size());
    let run = style.to_run(text.len());
    let line = window
        .text_system()
        .shape_line(text.clone(), size, &[run], None);
    let fits = line.width <= width;
    div()
        .id((name, no as u64))
        .truncate()
        .child(text.clone())
        .when(!fits, |this| {
            this.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        })
        .into_any_element()
}

/// Two lines in three columns, as the old Android version: the date over the type, the kind over
/// the amount, the description over the location. All in the color of the text, to be easy to read.
fn two_lines(t: &Transaction) -> gpui_kit::Div {
    let e = &t.entry;
    let small = |child: AnyElement| div().truncate().child(child);
    let large = |child: AnyElement| div().truncate().text_lg().child(child);
    let left = v_flex()
        .flex_none()
        .w(relative(0.3))
        .min_w_0()
        .child(small(text::date(e.date).into_any_element()))
        .child(large(text::single_line(&e.type_name).into_any_element()));
    let middle = v_flex()
        .flex_none()
        .w(relative(0.24))
        .min_w_0()
        .child(small(text::kind(e.kind).into_any_element()))
        .child(large(text::amount(e.money).into_any_element()));
    let location = text::single_line(&e.location);
    let descript = text::single_line(&e.descript);
    // A space keeps the location on the second line when there is no description.
    let descript = if descript.is_empty() {
        "\u{a0}".into()
    } else {
        descript
    };
    let right = v_flex()
        .flex_1()
        .min_w_0()
        .child(div().truncate().child(descript))
        .when(!location.is_empty(), |this| {
            this.child(small(format!("[ {location} ]").into_any_element()))
        });
    h_flex()
        .w_full()
        .items_start()
        .gap_2()
        .pl_2()
        .pr_4()
        .py(px(7.))
        .child(left)
        .child(middle)
        .child(right)
}

pub fn kind_color(kind: Kind, cx: &App) -> Option<Hsla> {
    match kind {
        Kind::Income => Some(cx.theme().green),
        Kind::Budget => Some(cx.theme().blue),
        Kind::Expense => None,
    }
}

fn kind_text(kind: Kind, cx: &App) -> AnyElement {
    div()
        .when_some(kind_color(kind, cx), |this, color| this.text_color(color))
        .child(text::kind(kind))
        .into_any_element()
}

pub fn money_text(value: Money, cx: &App) -> AnyElement {
    div()
        .when(value.is_sign_negative() && !value.is_zero(), |this| {
            this.text_color(cx.theme().red)
        })
        .child(text::amount(value))
        .into_any_element()
}

fn month_sums(month: &Month) -> String {
    [Kind::Income, Kind::Expense]
        .map(|k| format!("{} {}", text::kind(k), text::amount(month.sums.get(k))))
        .join("\u{3000}")
}

fn month_header(
    id: impl Into<ElementId>,
    month: &Month,
    wide: bool,
    cx: &mut Context<AppView>,
) -> AnyElement {
    let hover = cx.theme().secondary_hover;
    h_flex()
        .id(id)
        .test_support()
        .w_full()
        .h(px(if wide { ROW_HEIGHT } else { 38. }))
        .px_2()
        .gap_3()
        .justify_between()
        .bg(cx.theme().muted)
        .cursor_pointer()
        .hover(move |this| this.bg(hover))
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .child(text::month(month.year_month)),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(cx.theme().muted_foreground)
                .child(month_sums(month)),
        )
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
                .truncate()
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "{}\u{3000}{}",
                    t!("book.count", count = month.range.len()),
                    month_sums(month)
                )),
        )
        .on_click(cx.listener(move |app, _, _, cx| app.go_to_month(i, cx)))
        .into_any_element()
}
