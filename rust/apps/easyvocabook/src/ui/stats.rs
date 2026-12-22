//! The statistics page: how well the words of each class are known, and those that are known least.

use super::{app::AppView, book::Book, font::Native as _, list::selection_mark, text};
use crate::vocab::{
    Date, Language, Word,
    list::Group,
    stats::{self, Summary},
};
use gpui_kit::{
    AnyElement, ClickEvent, Context, Div, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    base::TestSupportExt as _,
    component::{ActiveTheme as _, h_flex, scroll::ScrollableElement as _, v_flex},
    div,
    prelude::FluentBuilder as _,
    px, relative,
};
use rust_i18n::t;
use std::collections::HashSet;

pub struct StatsPage {
    /// The numbers of the words to count. `None` for all.
    pub scope: Option<HashSet<i64>>,
    /// All words first, then those of each class.
    rows: Vec<(String, Summary)>,
    pub weakest: Vec<(i64, f64)>,
    pub selected: Option<i64>,
    scroll: ScrollHandle,
}

impl StatsPage {
    pub fn new(scope: Option<HashSet<i64>>) -> Self {
        Self {
            scope,
            rows: Vec::new(),
            weakest: Vec::new(),
            selected: None,
            scroll: ScrollHandle::new(),
        }
    }

    /// Call after words or answers have changed.
    pub fn update(&mut self, words: &[Word], language: Language) {
        let is_in = |w: &&Word| self.scope.as_ref().is_none_or(|s| s.contains(&w.id));
        let words: Vec<_> = words.iter().filter(is_in).collect();
        let (all, classes) = stats::summarize(words.iter().copied(), language, Date::today());
        self.rows = vec![(t!("stats.all").into_owned(), all)];
        self.rows.extend(
            classes
                .into_iter()
                .map(|(class, summary)| (text::group(&Group::Class(class), language), summary)),
        );
        let weakest = stats::weakest(words).into_iter();
        self.weakest = weakest.map(|(w, skill)| (w.id, skill)).collect();
        let selected = self.selected;
        self.selected = selected.filter(|id| self.weakest.iter().any(|(w, _)| w == id));
    }

    pub fn render(&self, book: &Book, cx: &Context<AppView>) -> AnyElement {
        let rows = self.rows.iter().enumerate();
        let rows = rows.map(|(i, (name, summary))| summary_row(i, name.clone(), summary, cx));
        let table = v_flex().child(header(cx)).children(rows);
        let weakest = (!self.weakest.is_empty()).then(|| {
            let title = div()
                .px_3()
                .pt_5()
                .pb_2()
                .text_lg()
                .font_weight(FontWeight::MEDIUM)
                .child(t!("stats.weakest").into_owned());
            let words = self.weakest.iter();
            let words = words.filter_map(|(id, skill)| Some((book.word(*id)?, *skill)));
            let words = words.map(|(word, skill)| self.weak_row(word, skill, book, cx));
            v_flex().child(title).children(words)
        });
        div()
            .size_full()
            .child(
                div()
                    .id("stats")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(v_flex().pb_3().child(table).children(weakest)),
            )
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn weak_row(&self, word: &Word, skill: f64, book: &Book, cx: &Context<AppView>) -> AnyElement {
        let id = word.id;
        let selected = self.selected == Some(id);
        let hover = cx.theme().list_hover;
        h_flex()
            .id(("weak", id as u64))
            .test_support()
            .relative()
            .w_full()
            .px_3()
            .py(px(6.))
            .gap_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .cursor_pointer()
            .map(|this| match selected {
                true => this
                    .bg(cx.theme().list_active)
                    .aria_selected(true)
                    .child(selection_mark(cx)),
                false => this.hover(move |this| this.bg(hover)),
            })
            .child(
                div()
                    .w(relative(0.32))
                    .flex_none()
                    .truncate()
                    .native(book.language(), cx)
                    .child(word.entry.word.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(text::meanings(&word.entry.meanings)),
            )
            .child(div().flex_none().child(text::percent(Some(skill))))
            .on_click(cx.listener(move |app, event: &ClickEvent, window, cx| {
                app.select_word(id, window, cx);
                if event.click_count() == 2 {
                    app.open_selected(window, cx);
                }
            }))
            .into_any_element()
    }
}

fn cells(name: String, values: [String; 4], bar: Option<Div>) -> Div {
    let value = |v: String| div().w(relative(0.13)).flex_none().text_right().child(v);
    h_flex()
        .w_full()
        .px_3()
        .py(px(6.))
        .child(div().flex_1().min_w_0().truncate().child(name))
        .children(values.map(value))
        .child(div().w(relative(0.24)).flex_none().pl_4().children(bar))
}

fn header(cx: &Context<AppView>) -> Div {
    let names = [
        t!("stats.words"),
        t!("stats.practiced"),
        t!("stats.due"),
        t!("field.skill"),
    ];
    let class = t!("field.kind").into_owned();
    cells(class, names.map(|n| n.into_owned()), None)
        .text_color(cx.theme().muted_foreground)
        .border_b_1()
        .border_color(cx.theme().border)
}

fn summary_row(i: usize, name: String, summary: &Summary, cx: &Context<AppView>) -> AnyElement {
    let skill = summary.skill();
    let bar = div()
        .h(px(8.))
        .w_full()
        .rounded(px(4.))
        .overflow_hidden()
        .bg(cx.theme().secondary)
        .child(
            div()
                .h_full()
                .w(relative(skill.unwrap_or_default() as f32))
                .bg(cx.theme().blue),
        );
    let values = [
        text::count(summary.words),
        text::count(summary.practiced),
        text::count(summary.due),
        text::percent(skill),
    ];
    cells(name, values, Some(bar))
        .id(("summary", i))
        .test_support()
        .when(i == 0, |this| this.font_weight(FontWeight::SEMIBOLD))
        .border_b_1()
        .border_color(cx.theme().border)
        .into_any_element()
}
