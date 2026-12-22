//! Search conditions.

use super::{
    Form, Work, date_field, date_input, date_of, error_text, frame, input, range::first_of_month,
    text_input,
};
use crate::{
    ledger::{
        Date, Kind,
        money::{self, Money},
        search::{self, Conditions},
    },
    ui::{app::AppView, content::Content, list::ListPage, text},
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window,
    component::{
        IndexPath,
        button::ButtonVariant,
        checkbox::Checkbox,
        date_picker::DatePickerState,
        h_flex,
        input::{Input, InputEvent, InputState},
        radio::{Radio, RadioGroup},
        select::{Select, SelectState},
        v_flex,
    },
    div, px,
};
use rust_i18n::t;
use std::ops::RangeInclusive;

const KINDS: [Kind; 3] = [Kind::Income, Kind::Expense, Kind::Budget];

/// The conditions in the order in which they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Date,
    Type,
    Kind,
    Money,
    Descript,
    Location,
}

const PARTS: [Part; 6] = [
    Part::Date,
    Part::Type,
    Part::Kind,
    Part::Money,
    Part::Descript,
    Part::Location,
];

struct FindForm {
    work: Work,
    any: bool,
    /// Which conditions are used.
    used: [bool; PARTS.len()],
    dates: [Entity<DatePickerState>; 2],
    type_name: Entity<InputState>,
    kind: Entity<SelectState<Vec<SharedString>>>,
    money: [Entity<InputState>; 2],
    descript: Entity<InputState>,
    location: Entity<InputState>,
    /// The reason is only shown after the first attempt.
    error: Option<String>,
}

pub fn open(_: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let work = Work::new(cx);
    super::show(window, cx, |window, cx| FindForm::new(work, window, cx));
}

impl FindForm {
    fn new(work: Work, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let today = Date::today();
        let mut text = || text_input("", String::new(), window, cx);
        let (type_name, descript, location) = (text(), text(), text());
        let money = [text(), text()];
        let dates = [first_of_month(today), today].map(|date| date_input(date, window, cx));
        let names = KINDS.map(|k| text::kind(k).into()).to_vec();
        let expense = Some(IndexPath::new(1));
        let kind = cx.new(|cx| SelectState::new(names, expense, window, cx));
        // Filling in a field means that its condition is wanted.
        for (part, state) in [
            (Part::Type, &type_name),
            (Part::Money, &money[0]),
            (Part::Money, &money[1]),
            (Part::Descript, &descript),
            (Part::Location, &location),
        ] {
            cx.subscribe(state, move |form: &mut Self, state, event, cx| {
                if matches!(event, InputEvent::Change) && !state.read(cx).value().is_empty() {
                    form.use_part(part, true, cx);
                }
            })
            .detach();
        }
        Self {
            work,
            any: false,
            used: [false; PARTS.len()],
            dates,
            type_name,
            kind,
            money,
            descript,
            location,
            error: None,
        }
    }

    fn use_part(&mut self, part: Part, on: bool, cx: &mut Context<Self>) {
        self.used[part as usize] = on;
        self.error = None;
        cx.notify();
    }

    fn conditions(&self, cx: &App) -> Result<Conditions, String> {
        let error = |key: &str| text::text("error", key);
        let mut conditions = Conditions {
            any: self.any,
            ..Conditions::default()
        };
        let text = |state: &Entity<InputState>| -> Result<_, String> {
            match state.read(cx).value().trim() {
                "" => Err(t!("find.no_text").into_owned()),
                value => Ok(Some(value.to_owned())),
            }
        };
        let amount = |state: &Entity<InputState>| -> Result<Money, String> {
            money::parse(&state.read(cx).value()).map_err(text::money_error)
        };
        for part in PARTS.into_iter().filter(|p| self.used[*p as usize]) {
            match part {
                Part::Date => {
                    let date = |i: usize| date_of(&self.dates[i], cx).ok_or(error("no_date"));
                    conditions.date = Some(ordered(date(0)?, date(1)?));
                }
                Part::Type => conditions.type_name = text(&self.type_name)?,
                Part::Kind => {
                    let index = self.kind.read(cx).selected_index(cx);
                    conditions.kind = index.and_then(|i| KINDS.get(i.row).copied());
                }
                Part::Money => {
                    let range = ordered(amount(&self.money[0])?, amount(&self.money[1])?);
                    conditions.money = Some(range);
                }
                Part::Descript => conditions.descript = text(&self.descript)?,
                Part::Location => conditions.location = text(&self.location)?,
            }
        }
        if self.used.contains(&true) {
            Ok(conditions)
        } else {
            Err(t!("find.no_condition").into_owned())
        }
    }

    fn render_part(&self, part: Part, cx: &Context<Self>) -> AnyElement {
        let used = self.used[part as usize];
        let range = |from: AnyElement, to: AnyElement| {
            h_flex()
                .gap_2()
                .child(div().flex_1().min_w_0().child(from))
                .child("-")
                .child(div().flex_1().min_w_0().child(to))
                .into_any_element()
        };
        let (key, control) = match part {
            Part::Date => {
                let [from, to] = &self.dates;
                let field = |state| date_field(state, !used).into_any_element();
                let control = range(field(from), field(to));
                ("date", control)
            }
            Part::Type => (
                "type",
                self.text_field("find-type", "type", &self.type_name),
            ),
            Part::Kind => {
                let select = Select::new(&self.kind).disabled(!used);
                ("kind", select.into_any_element())
            }
            Part::Money => {
                let [from, to] = &self.money;
                let field = |id, state| {
                    let label = text::text("column", "money");
                    Input::new(state)
                        .id(id)
                        .aria_label(label)
                        .into_any_element()
                };
                (
                    "money",
                    range(field("money-from", from), field("money-to", to)),
                )
            }
            Part::Descript => {
                let control = self.text_field("find-descript", "descript", &self.descript);
                ("descript", control)
            }
            Part::Location => {
                let control = self.text_field("find-location", "location", &self.location);
                ("location", control)
            }
        };
        let label = text::text("column", key);
        h_flex()
            .w_full()
            .gap_2()
            .child(
                div().flex_none().w(px(96.)).child(
                    Checkbox::new(key)
                        .label(label)
                        .checked(used)
                        .on_click(cx.listener(move |form, on: &bool, _, cx| {
                            form.use_part(part, *on, cx);
                        })),
                ),
            )
            .child(div().flex_1().min_w_0().child(control))
            .into_any_element()
    }

    fn text_field(&self, id: &'static str, key: &str, state: &Entity<InputState>) -> AnyElement {
        input(id, text::text("column", key), state, &self.work).into_any_element()
    }
}

/// The two ends may be entered in any order.
fn ordered<T: Ord>(a: T, b: T) -> RangeInclusive<T> {
    if a <= b { a..=b } else { b..=a }
}

impl Form for FindForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("find.title").into_owned()
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        Some((t!("find.title").into_owned(), ButtonVariant::Primary))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let conditions = match self.conditions(cx) {
            Ok(conditions) => conditions,
            Err(error) => {
                self.error = Some(error);
                return cx.notify();
            }
        };
        let _ = self.work.app.update(cx, |app, cx| {
            // All transactions are searched, not only those in the display range.
            let Some(page) = app.list_page() else { return };
            let found = search::search(page.content.all(), &conditions);
            app.show_found(ListPage::new(Content::new(found), true), cx);
        });
        self.work.close(window, cx);
    }
}

impl Render for FindForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = RadioGroup::vertical("find-mode")
            .child(Radio::new("find-all").label(t!("find.all").into_owned()))
            .child(Radio::new("find-any").label(t!("find.any").into_owned()))
            .selected_index(Some(usize::from(self.any)))
            .on_click(cx.listener(|form, index: &usize, _, cx| {
                form.any = *index == 1;
                cx.notify();
            }));
        let parts = PARTS.map(|part| self.render_part(part, cx));
        let mut fields = vec![
            mode.into_any_element(),
            v_flex().gap_2().children(parts).into_any_element(),
        ];
        fields.extend(self.error.clone().map(|e| error_text(e, cx)));
        frame(self, fields, cx)
    }
}
