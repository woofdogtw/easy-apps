//! The statistics pages: budget, grand total and percentage.

use super::{
    app::AppView,
    list::{kind_color, money_text},
    text,
};
use crate::ledger::{
    Date, Kind, Money,
    stats::{self, Share, Sums},
};
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    component::{
        ActiveTheme as _, h_flex,
        progress::Progress,
        scroll::ScrollableElement as _,
        tab::{Tab, TabBar},
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};
use rust_decimal::prelude::ToPrimitive as _;
use rust_i18n::t;

use super::content::Content;

/// The order of the tabs on the percentage page.
const TABS: [Kind; 3] = [Kind::Expense, Kind::Income, Kind::Budget];

pub struct StatsPage {
    view: View,
    scroll: ScrollHandle,
}

enum View {
    Budget {
        /// The grand total comes first, without a type.
        rows: Vec<(Option<String>, Sums)>,
        /// The end of the display range, if it is not over yet.
        until: Option<Date>,
    },
    Total {
        from: Date,
        to: Date,
        sums: Sums,
    },
    Percent {
        shares: [Vec<Share>; 3],
        tab: usize,
    },
}

/// Puts the types in the order of the current language, for example by strokes in Chinese.
fn sort_types(rows: &mut [(Option<String>, Sums)]) {
    let mut names: Vec<_> = rows.iter().filter_map(|(name, _)| name.clone()).collect();
    text::sort(&mut names);
    rows.sort_by_key(|(name, _)| name.as_ref().map(|n| names.iter().position(|x| x == n)));
}

impl StatsPage {
    /// Call when the language has changed.
    pub fn sort(&mut self) {
        if let View::Budget { rows, .. } = &mut self.view {
            sort_types(&mut rows[1..]);
        }
    }

    fn new(view: View) -> Self {
        Self {
            view,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn budget(content: &Content) -> Self {
        let types = stats::by_type(content.shown());
        let mut rows = vec![(None, *content.sums())];
        rows.extend(types.into_iter().map(|(name, sums)| (Some(name), sums)));
        sort_types(&mut rows[1..]);
        let end = content.range().map(|r| *r.end());
        Self::new(View::Budget {
            rows,
            until: end.filter(|end| *end >= Date::today()),
        })
    }

    /// `None` when there is nothing to show.
    pub fn total(content: &Content) -> Option<Self> {
        let shown = content.shown();
        Some(Self::new(View::Total {
            from: shown.first()?.entry.date,
            to: shown.last()?.entry.date,
            sums: *content.sums(),
        }))
    }

    pub fn percent(content: &Content) -> Self {
        Self::new(View::Percent {
            shares: TABS.map(|kind| stats::shares(content.shown(), kind)),
            tab: 0,
        })
    }

    pub fn title(&self) -> String {
        match self.view {
            View::Budget { .. } => t!("title.budget"),
            View::Total { .. } => t!("title.total"),
            View::Percent { .. } => t!("title.percent"),
        }
        .into_owned()
    }

    pub fn set_tab(&mut self, index: usize) {
        if let View::Percent { tab, .. } = &mut self.view {
            *tab = index.min(TABS.len() - 1);
        }
    }

    /// Shows the tab beside the current one, if there is one.
    pub fn turn_tab(&mut self, next: bool) {
        if let View::Percent { tab, .. } = self.view {
            self.set_tab(if next { tab + 1 } else { tab.saturating_sub(1) });
        }
    }

    pub fn render(&self, wide: bool, cx: &Context<AppView>) -> AnyElement {
        let mut tabs = None;
        let body = match &self.view {
            View::Budget { rows, until } => render_budget(rows, *until, wide, cx),
            View::Total { from, to, sums } => render_total(*from, *to, sums, cx),
            View::Percent { shares, tab } => {
                tabs = Some(render_tabs(*tab, cx));
                render_shares(&shares[*tab], TABS[*tab], cx)
            }
        };
        v_flex()
            .size_full()
            .children(tabs)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("stats")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(body),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .into_any_element()
    }
}

fn render_tabs(tab: usize, cx: &Context<AppView>) -> AnyElement {
    TabBar::new("percent-tabs")
        .underline()
        .w_full()
        .px_2()
        .children(TABS.map(|kind| Tab::new().label(text::kind(kind))))
        .selected_index(tab)
        .on_click(cx.listener(|app, index: &usize, _, cx| app.set_stats_tab(*index, cx)))
        .into_any_element()
}

/// How a column gets its value, which may be missing.
type Getter = Box<dyn Fn(&Sums) -> Option<Money>>;

/// One column per sum when there is room, otherwise one line per sum.
fn render_budget(
    rows: &[(Option<String>, Sums)],
    until: Option<Date>,
    wide: bool,
    cx: &Context<AppView>,
) -> AnyElement {
    let today = Date::today();
    let mut columns: Vec<(String, Getter)> = Vec::new();
    for kind in [Kind::Income, Kind::Expense, Kind::Budget] {
        columns.push((text::kind(kind), Box::new(move |s| Some(s.get(kind)))));
    }
    let label = t!("stats.remain").into_owned();
    columns.push((label, Box::new(|s| Some(s.remain()))));
    if let Some(end) = until {
        let label = t!("stats.daily").into_owned();
        let daily = move |s: &Sums| stats::daily_remain(s.remain(), today, end);
        columns.push((label, Box::new(daily)));
    }
    let theme = cx.theme();
    let name = |name: &Option<String>| match name {
        Some(name) => text::single_line(name),
        None => t!("stats.total").into_owned(),
    };
    let value = |sums: &Sums, get: &dyn Fn(&Sums) -> Option<Money>| {
        get(sums).map_or_else(|| "-".into_any_element(), |v| money_text(v, cx))
    };
    let row = || {
        h_flex()
            .w_full()
            .px_3()
            .py_2()
            .gap_2()
            .border_b_1()
            .border_color(theme.border)
    };
    if wide {
        let cell = || div().flex_1().min_w_0().text_right();
        let first = || div().w(px(130.)).flex_none().truncate();
        let header = row()
            .text_color(theme.muted_foreground)
            .child(first().child(t!("column.type").into_owned()))
            .children(columns.iter().map(|(label, _)| cell().child(label.clone())));
        let lines = rows.iter().map(|(type_name, sums)| {
            row()
                .when(type_name.is_none(), |this| {
                    this.bg(theme.muted).font_weight(FontWeight::SEMIBOLD)
                })
                .child(first().child(name(type_name)))
                .children(
                    columns
                        .iter()
                        .map(|(_, get)| cell().child(value(sums, get))),
                )
        });
        return v_flex().child(header).children(lines).into_any_element();
    }
    let blocks = rows.iter().map(|(type_name, sums)| {
        let lines = columns.iter().map(|(label, get)| {
            h_flex()
                .justify_between()
                .child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child(label.clone()),
                )
                .child(value(sums, get))
        });
        v_flex()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(theme.border)
            .when(type_name.is_none(), |this| this.bg(theme.muted))
            .child(div().text_base().child(name(type_name)))
            .children(lines)
    });
    v_flex().children(blocks).into_any_element()
}

fn render_total(from: Date, to: Date, sums: &Sums, cx: &Context<AppView>) -> AnyElement {
    let line = |label: String, value: AnyElement| {
        h_flex()
            .justify_between()
            .py_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().text_color(cx.theme().muted_foreground).child(label))
            .child(value)
    };
    let kinds = [Kind::Income, Kind::Expense, Kind::Budget]
        .map(|k| line(text::kind(k), money_text(sums.get(k), cx)));
    let label = |key| text::text("stats", key);
    v_flex()
        .p_4()
        .max_w(px(420.))
        .child(line(label("from"), text::date(from).into_any_element()))
        .child(line(label("to"), text::date(to).into_any_element()))
        .children(kinds)
        .child(
            line(label("total"), money_text(sums.remain(), cx)).font_weight(FontWeight::SEMIBOLD),
        )
        .into_any_element()
}

fn render_shares(shares: &[Share], kind: Kind, cx: &Context<AppView>) -> AnyElement {
    let theme = cx.theme();
    let color = kind_color(kind, cx).unwrap_or(theme.progress_bar);
    let rows = shares.iter().enumerate().map(|(i, share)| {
        // Negative amounts and shares over 100% are possible, but a bar cannot show them.
        let bar = share.percent.to_f32().unwrap_or_default().clamp(0., 100.);
        v_flex()
            .px_3()
            .py_2()
            .gap_1()
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(text::single_line(&share.type_name)),
                    )
                    .child(money_text(share.money, cx))
                    .child(
                        div()
                            .w(px(70.))
                            .text_right()
                            .child(format!("{}%", share.percent)),
                    ),
            )
            .child(Progress::new(("share", i)).value(bar).color(color))
    });
    v_flex().children(rows).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tabs_stop_at_the_ends() {
        let mut page = StatsPage::percent(&Content::new(Vec::new()));
        let mut turn = |next| {
            page.turn_tab(next);
            match page.view {
                View::Percent { tab, .. } => tab,
                _ => unreachable!(),
            }
        };
        assert_eq!(
            [false, true, true, true, false].map(&mut turn),
            [0, 1, 2, 2, 1]
        );
    }
}
