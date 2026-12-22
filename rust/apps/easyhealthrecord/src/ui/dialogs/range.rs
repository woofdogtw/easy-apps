//! The display range.

use super::{Form, Work, date_field, date_input, date_of, error_text, field, frame, shortcut};
use crate::{
    health::{Date, Record},
    ui::app::AppView,
};
use gpui_kit::{
    App, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window,
    component::{button::Button, date_picker::DatePickerState, h_flex},
    div,
};
use rust_i18n::t;

struct RangeForm {
    work: Work,
    from: Entity<DatePickerState>,
    to: Entity<DatePickerState>,
}

pub fn first_of_month(date: Date) -> Date {
    Date(date.0 - date.day() + 1)
}

fn last_of_month(date: Date) -> Date {
    date.civil().map_or(date, |d| d.last_of_month().into())
}

/// The first of a number of days that end with `last`.
fn days_until(last: Date, days: i64) -> Date {
    let first = last.civil().and_then(|d| {
        let before = jiff::Span::new().try_days(days - 1).ok()?;
        d.checked_sub(before).ok()
    });
    first.map_or(last, Date::from)
}

pub fn open(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(page) = app.list_page() else { return };
    let today = Date::today();
    let (from, to) = match page.content.range() {
        Some(range) => (*range.start(), *range.end()),
        None => {
            let shown = page.content.all();
            let day = |r: Option<&Record>| r.map_or(today, |r| r.entry.time.date());
            (day(shown.first()), day(shown.last()))
        }
    };
    let work = Work::new(cx);
    super::show(window, cx, |window, cx| {
        let (from, to) = (date_input(from, window, cx), date_input(to, window, cx));
        for state in [&from, &to] {
            cx.observe(state, |_, _, cx| cx.notify()).detach();
        }
        RangeForm { work, from, to }
    });
}

impl RangeForm {
    fn range(&self, cx: &App) -> Option<(Date, Date)> {
        Some((date_of(&self.from, cx)?, date_of(&self.to, cx)?))
    }

    fn set(&self, from: Date, to: Date, window: &mut Window, cx: &mut Context<Self>) {
        for (state, date) in [(&self.from, from), (&self.to, to)] {
            if let Some(date) = date.civil() {
                state.update(cx, |state, cx| state.set_date(date, window, cx));
            }
        }
    }
}

impl Form for RangeForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("range.title").into_owned()
    }

    fn ready(&self, cx: &App) -> bool {
        self.range(cx).is_some_and(|(from, to)| from <= to)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((from, to)) = self.range(cx) {
            let _ = self.work.app.update(cx, |app, cx| {
                app.set_range(Some(from..=to), cx);
            });
            self.work.close(window, cx);
        }
    }
}

impl Render for RangeForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let today = Date::today();
        let year = today.year() * 10000;
        let button = |id, label: String, from, to| -> Button {
            shortcut(id, label).on_click(cx.listener(move |form, _, window, cx| {
                form.set(from, to, window, cx);
            }))
        };
        let shortcuts = h_flex()
            .gap_2()
            .flex_wrap()
            .child(button(
                "last-30",
                t!("range.last_30").into_owned(),
                days_until(today, 30),
                today,
            ))
            .child(button(
                "last-90",
                t!("range.last_90").into_owned(),
                days_until(today, 90),
                today,
            ))
            .child(button(
                "this-month",
                t!("range.this_month").into_owned(),
                first_of_month(today),
                last_of_month(today),
            ))
            .child(button(
                "this-year",
                t!("range.this_year").into_owned(),
                Date(year + 101),
                Date(year + 1231),
            ));
        let half = |element| div().flex_1().min_w_0().child(element);
        let from = date_field(&self.from, false);
        let to = date_field(&self.to, false);
        let dates = h_flex()
            .w_full()
            .gap_3()
            .child(half(field(t!("stats.from").into_owned(), from, None, cx)))
            .child(half(field(t!("stats.to").into_owned(), to, None, cx)));
        let mut fields = vec![shortcuts.into_any_element(), dates.into_any_element()];
        if self.range(cx).is_some_and(|(from, to)| from > to) {
            fields.push(error_text(t!("range.reversed").into_owned(), cx));
        }
        frame(self, fields, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(first_of_month(Date(20240229)), Date(20240201));
        assert_eq!(last_of_month(Date(20240201)), Date(20240229));
        assert_eq!(days_until(Date(20260101), 1), Date(20260101));
        assert_eq!(days_until(Date(20260301), 30), Date(20260131));
    }
}
