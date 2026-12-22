//! The statistics page: the extremes and the average of every value, and a chart of one of them.

use super::{
    app::AppView,
    chart::{Line, chart},
    content::Content,
    list::selection_mark,
    text,
};
use crate::health::{
    Date, Kind, number,
    stats::{self, Subject, Summary},
};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    base::TestSupportExt as _,
    component::{ActiveTheme as _, h_flex, scroll::ScrollableElement as _, v_flex},
    div,
    prelude::FluentBuilder as _,
    px, relative,
};
use rust_i18n::t;
use std::ops::RangeInclusive;

pub struct StatsPage {
    kind: Kind,
    range: RangeInclusive<Date>,
    count: usize,
    rows: Vec<Summary>,
    /// The row that the chart shows.
    chosen: usize,
    scroll: ScrollHandle,
}

impl StatsPage {
    /// `None` when there is nothing to show.
    pub fn new(kind: Kind, content: &Content) -> Option<Self> {
        let shown = content.shown();
        let all = shown.first()?.entry.time.date()..=shown.last()?.entry.time.date();
        Some(Self {
            kind,
            range: content.range().cloned().unwrap_or(all),
            count: shown.len(),
            rows: stats::summaries(kind, shown),
            chosen: 0,
            scroll: ScrollHandle::new(),
        })
    }

    pub fn title(&self) -> String {
        text::text("stats_title", self.kind.name())
    }

    pub fn choose(&mut self, row: usize) {
        self.chosen = row.min(self.rows.len().saturating_sub(1));
    }

    /// The rows in the chart. Both values of the blood pressure belong together.
    fn charted(&self) -> Vec<usize> {
        let is_main = |row: &Summary| match row.subject {
            Subject::Field(field) => self.kind == Kind::Pressure && field.required,
            Subject::Meal(_) => false,
        };
        if self.rows.get(self.chosen).is_some_and(is_main) {
            let main = self.rows.iter().enumerate().filter(|(_, row)| is_main(row));
            main.map(|(i, _)| i).collect()
        } else {
            vec![self.chosen]
        }
    }

    pub fn render(&self, cx: &Context<AppView>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let (from, to) = (
            text::date(*self.range.start()),
            text::date(*self.range.end()),
        );
        let label = |key, date| format!("{} {date}", text::text("stats", key));
        let header = h_flex()
            .flex_wrap()
            .gap_x_4()
            .px_3()
            .py_2()
            .text_color(muted)
            .child(label("from", from))
            .child(label("to", to))
            .child(t!("book.count", count = self.count).into_owned());
        let charted = self.charted();
        let table = v_flex()
            .child(table_header(cx))
            .children((0..self.rows.len()).map(|i| self.row(i, charted.contains(&i), cx)));
        let body = v_flex().child(header).child(table);
        let body = match self.rows.is_empty() {
            true => body,
            false => body.child(self.render_chart(&charted, cx)),
        };
        div()
            .size_full()
            .child(
                div()
                    .id("stats")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(body),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn row(&self, i: usize, charted: bool, cx: &Context<AppView>) -> AnyElement {
        let row = &self.rows[i];
        let decimals = number::decimals(row.points.iter().map(|p| p.1));
        let value = |value| number::fixed(value, decimals);
        let hover = cx.theme().list_hover;
        cells(
            name(row.subject),
            [
                value(row.min),
                value(row.latest),
                value(row.max),
                row.average.to_string(),
            ],
        )
        .id(("summary", i))
        .test_support()
        .relative()
        .border_b_1()
        .border_color(cx.theme().border)
        .cursor_pointer()
        .map(|this| match charted {
            true => this
                .bg(cx.theme().list_active)
                .aria_selected(true)
                .child(selection_mark(cx)),
            false => this.hover(move |this| this.bg(hover)),
        })
        .on_click(cx.listener(move |app, _, _, cx| app.choose_summary(i, cx)))
        .into_any_element()
    }

    fn render_chart(&self, charted: &[usize], cx: &Context<AppView>) -> AnyElement {
        let colors = [cx.theme().blue, cx.theme().green];
        let rows = charted.iter().map(|i| &self.rows[*i]);
        let lines: Vec<_> = rows
            .zip(colors)
            .map(|(row, color)| Line {
                name: name(row.subject),
                color,
                points: row.points.clone(),
            })
            .collect();
        let names: Vec<_> = lines.iter().map(|line| line.name.clone()).collect();
        v_flex()
            .p_3()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .child(names.join(&t!("stats.and"))),
            )
            .child(chart(&lines, cx))
            .into_any_element()
    }
}

fn name(subject: Subject) -> String {
    match subject {
        Subject::Field(field) => text::text("field", field.name),
        Subject::Meal(meal) => text::meal(meal),
    }
}

fn cells(name: String, values: [String; 4]) -> gpui_kit::Div {
    h_flex()
        .w_full()
        .px_3()
        .py(px(6.))
        .child(div().w(relative(0.28)).flex_none().truncate().child(name))
        .children(values.map(|v| div().flex_1().min_w_0().text_right().child(v)))
}

fn table_header(cx: &Context<AppView>) -> gpui_kit::Div {
    let label = |key| text::text("stats", key);
    cells(
        String::new(),
        ["min", "latest", "max", "average"].map(label),
    )
    .text_color(cx.theme().muted_foreground)
    .border_b_1()
    .border_color(cx.theme().border)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::{Entry, Meal, Moment, Record};

    #[test]
    fn both_values_of_the_blood_pressure_share_a_chart() {
        let record = |id, kind: Kind| Record {
            id,
            entry: Entry {
                time: Moment::new(Date(20260101), 8, 0),
                values: vec![9.into(); kind.fields().len()],
                meal: Meal::Normal,
                comment: String::new(),
            },
        };
        let page = |kind| StatsPage::new(kind, &Content::new(vec![record(1, kind)])).unwrap();
        let mut pressure = page(Kind::Pressure);
        assert_eq!(pressure.charted(), [0, 1]);
        pressure.choose(1);
        assert_eq!(pressure.charted(), [0, 1]);
        pressure.choose(2);
        assert_eq!(pressure.charted(), [2]);
        assert_eq!(page(Kind::Weight).charted(), [0]);
        assert_eq!(page(Kind::Glucose).charted(), [0]);
        assert!(StatsPage::new(Kind::Weight, &Content::default()).is_none());
    }
}
