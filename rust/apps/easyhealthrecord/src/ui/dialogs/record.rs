//! Creating, modifying, deleting and viewing a record.

use super::{
    Form, Work, date_field, date_input, date_of, details, error_text, field, frame, input, note,
    notify_success, start, text_input,
};
use crate::{
    health::{Database, Entry, Field, Kind, Meal, Moment, Number, Record, number, stats},
    ui::{app::AppView, text},
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window,
    base::{HourCycle, TimeFieldState, TimePrecision},
    component::{
        ActiveTheme as _, Disableable as _,
        button::ButtonVariant,
        date_picker::DatePickerState,
        h_flex,
        input::{InputEvent, InputState},
        radio::{Radio, RadioGroup},
        time_field::TimeField,
        v_flex,
    },
    div,
};
use rust_i18n::t;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Create,
    CreateAs,
    Modify,
    Delete,
    View,
}

impl Mode {
    fn is_new(self) -> bool {
        matches!(self, Self::Create | Self::CreateAs)
    }
}

/// Input fields cannot have the names of the database as their IDs directly.
const IDS: [&str; 10] = [
    "value-0", "value-1", "value-2", "value-3", "value-4", "value-5", "value-6", "value-7",
    "value-8", "value-9",
];

struct RecordForm {
    work: Work,
    path: PathBuf,
    kind: Kind,
    mode: Mode,
    /// What the dialog was opened for.
    original: Option<Record>,
    /// The values of the last time, shown when a new record is created.
    latest: Vec<Option<Number>>,
    date: Entity<DatePickerState>,
    time: Entity<TimeFieldState>,
    values: Vec<Entity<InputState>>,
    meal: Meal,
    comment: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

pub fn open(app: &AppView, mode: Mode, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = &app.book else { return };
    let original = match mode {
        Mode::Create => None,
        _ => match app.selected_record() {
            Some(record) => Some(record),
            None => return,
        },
    };
    let latest = match mode {
        Mode::Create => stats::latest(book.kind, book.page(book.kind).content.all()),
        _ => Vec::new(),
    };
    let (path, kind) = (book.file.path.clone(), book.kind);
    let work = Work::new(cx);
    super::show(window, cx, |window, cx| {
        let entry = original.as_ref().map(|r| &r.entry);
        let moment = match entry {
            Some(e) if !mode.is_new() => e.time,
            _ => Moment::now(),
        };
        let plain = |i: usize| {
            entry
                .and_then(|e| e.values.get(i))
                .map(|v| number::plain(*v))
        };
        let values: Vec<_> = (0..kind.fields().len())
            .map(|i| text_input(&plain(i).unwrap_or_default(), String::new(), window, cx))
            .collect();
        // The field has one line only.
        let comment = entry.map(|e| text::single_line(&e.comment));
        let comment = text_input(&comment.unwrap_or_default(), String::new(), window, cx);
        let time = cx.new(|cx| {
            let mut state = TimeFieldState::new(window, cx)
                .precision(TimePrecision::Minute)
                .hour_cycle(HourCycle::H23);
            state.set_time(moment.time(), window, cx);
            state
        });
        let date = date_input(moment.date(), window, cx);
        let check = |_: &mut RecordForm, _, _: &InputEvent, cx: &mut Context<_>| cx.notify();
        let mut subscriptions: Vec<_> = values.iter().map(|v| cx.subscribe(v, check)).collect();
        subscriptions.push(cx.observe(&date, |_, _, cx| cx.notify()));
        RecordForm {
            _subscriptions: subscriptions,
            work,
            path,
            kind,
            mode,
            latest,
            date,
            time,
            values,
            meal: entry.map(|e| e.meal).unwrap_or_default(),
            comment,
            original,
        }
    });
}

impl RecordForm {
    fn old(&self) -> Option<&Entry> {
        self.original.as_ref().map(|r| &r.entry)
    }

    /// An untouched field keeps the stored value, which may not fit into the field.
    fn value(&self, i: usize, cx: &App) -> Result<Number, number::NumberError> {
        let input = self.values[i].read(cx).value();
        let old = self.old().and_then(|e| e.values.get(i)).copied();
        let field = &self.kind.fields()[i];
        let allowed = |old: &Number| !(field.required && old.is_zero());
        match old.filter(|old| number::plain(*old) == input.trim()) {
            Some(old) if allowed(&old) => Ok(old),
            _ => number::parse(&input, field),
        }
    }

    fn entry(&self, cx: &App) -> Option<Entry> {
        let (date, time) = (date_of(&self.date, cx)?, self.time.read(cx).time());
        let moment = Moment::new(date, time.hour(), time.minute());
        let old = self.old().filter(|_| !self.mode.is_new());
        // The seconds of other versions stay too.
        let unchanged = old.map(|e| e.time);
        let unchanged = unchanged.filter(|t| t.date() == date && t.time() == moment.time());
        let values: Result<_, _> = (0..self.values.len()).map(|i| self.value(i, cx)).collect();
        let comment = self.comment.read(cx).value();
        let comment = match self.old() {
            Some(e) if text::single_line(&e.comment) == text::single_line(&comment) => {
                e.comment.clone()
            }
            _ => comment.trim().to_owned(),
        };
        Some(Entry {
            time: unchanged.unwrap_or(moment),
            values: values.ok()?,
            meal: self.meal,
            comment,
        })
    }

    fn save(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        let (path, kind, mode) = (self.path.clone(), self.kind, self.mode);
        let id = self.original.as_ref().map(|r| r.id);
        let written = entry.clone();
        let job = move |cancel: &_, _: &_| {
            let mut database = Database::open(&path)?;
            match id {
                Some(id) if mode == Mode::Modify => {
                    database.update(kind, id, &written, cancel)?;
                    Ok(id)
                }
                Some(id) if mode == Mode::Delete => {
                    database.delete(kind, id, cancel)?;
                    Ok(id)
                }
                _ => database.add(kind, &written, cancel),
            }
        };
        start(self, 0, window, cx, job, move |form, id, window, cx| {
            form.saved(Record { id, entry }, window, cx);
        });
    }

    fn saved(&mut self, record: Record, window: &mut Window, cx: &mut Context<Self>) {
        let kind = text::kind(self.kind);
        let value = text::brief(self.kind, &record.entry.values);
        let message = match self.mode {
            Mode::Modify => t!("record.modified", kind = kind, value = value),
            Mode::Delete => t!("record.deleted", kind = kind, value = value),
            _ => t!("record.created", kind = kind, value = value),
        };
        notify_success(message.into_owned(), window, cx);
        let (kind, mode) = (self.kind, self.mode);
        let _ = self.work.app.update(cx, |app, cx| {
            app.changed(&self.path, cx, |book| {
                let page = book.page_mut(kind);
                let id = record.id;
                match mode {
                    Mode::Delete => {
                        let other = |down| {
                            let next = page.content.neighbor(Some(id), down);
                            next.filter(|next| *next != id)
                        };
                        let next = other(true).or_else(|| other(false));
                        page.content.remove(id);
                        page.select_changed(next);
                    }
                    Mode::Modify => {
                        page.content.replace(record);
                        page.select_changed(Some(id));
                    }
                    _ => {
                        page.content.insert(record);
                        page.by_month = false;
                        page.select_changed(Some(id));
                    }
                }
            });
        });
        self.work.close(window, cx);
    }

    /// Only what has been measured.
    fn show(&self, record: &Record, cx: &App) -> AnyElement {
        let e = &record.entry;
        let name = |key| text::text("field", key);
        let plain = |s: String| div().child(s).into_any_element();
        let mut lines = vec![(name("time"), plain(text::moment(e.time)))];
        for (field, value) in self.kind.fields().iter().zip(&e.values) {
            if !value.is_zero() {
                lines.push((name(field.name), plain(number::plain(*value))));
            }
        }
        if self.kind == Kind::Glucose {
            lines.push((name("meal"), plain(text::meal(e.meal))));
        }
        if !e.comment.trim().is_empty() {
            lines.push((name("comment"), plain(e.comment.clone())));
        }
        if self.mode == Mode::View {
            lines.push((name("id"), plain(record.id.to_string())));
        }
        details(lines, cx)
    }

    fn value_field(&self, i: usize, field: &'static Field, cx: &App) -> AnyElement {
        let name = text::text("field", field.name);
        let state = &self.values[i];
        // What is missing is explained below the fields.
        let error = self.value(i, cx).err().map(text::number_error);
        let error = error.filter(|_| !state.read(cx).value().trim().is_empty());
        let small = || {
            div()
                .text_xs()
                .whitespace_nowrap()
                .text_color(cx.theme().muted_foreground)
        };
        let unit = unit(field.name).map(|unit| small().min_w_0().truncate().child(unit));
        let latest = self.latest.get(i).copied().flatten().map(|value| {
            let latest = t!("record.last", value = number::plain(value));
            small().flex_none().child(latest.into_owned())
        });
        let label = h_flex()
            .w_full()
            .items_end()
            .gap_1()
            .child(div().flex_none().child(name.clone()))
            .children(unit)
            .child(div().flex_1())
            .children(latest);
        v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(label)
            .child(input(IDS[i], name, state, &self.work))
            .children(error.map(|e| error_text(e, cx)))
            .into_any_element()
    }

    fn meal_field(&self, cx: &Context<Self>) -> AnyElement {
        let radios = Meal::ALL.iter().enumerate().map(|(i, meal)| {
            let label = text::meal(*meal);
            Radio::new(("meal", i)).label(label)
        });
        let group = RadioGroup::horizontal("meal")
            .children(radios)
            .disabled(self.work.is_running())
            .selected_index(Meal::ALL.iter().position(|m| *m == self.meal))
            .on_click(cx.listener(|form, index: &usize, _, cx| {
                form.meal = Meal::ALL.get(*index).copied().unwrap_or_default();
                cx.notify();
            }));
        field(text::text("field", "meal"), group, None, cx)
    }

    /// What is still missing, or a doubtful value that can be saved nevertheless.
    fn hint(&self, cx: &App) -> Option<AnyElement> {
        let values: Vec<_> = (0..self.values.len()).map(|i| self.value(i, cx)).collect();
        if values.contains(&Err(number::NumberError::Missing)) {
            return Some(note(text::text("required", self.kind.name()), cx));
        }
        let [Ok(systolic), Ok(diastolic), ..] = values[..] else {
            return None;
        };
        let swapped = self.kind == Kind::Pressure && diastolic >= systolic;
        swapped.then(|| error_text(t!("record.swapped").into_owned(), cx))
    }

    fn fields(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let busy = self.work.is_running();
        let half = |child: AnyElement| div().flex_1().min_w_0().child(child);
        let pair = || h_flex().w_full().items_start().gap_3();
        let no_date = date_of(&self.date, cx).is_none();
        let no_date = no_date.then(|| t!("error.no_date").into_owned());
        let date = date_field(&self.date, busy);
        let time = TimeField::new(&self.time).w_full().disabled(busy);
        let mut fields = vec![
            pair()
                .child(half(field(
                    t!("record.date").into_owned(),
                    date,
                    no_date,
                    cx,
                )))
                .child(half(field(t!("record.time").into_owned(), time, None, cx)))
                .into_any_element(),
        ];
        let values = self.kind.fields().iter().enumerate();
        let mut values = values.map(|(i, f)| self.value_field(i, f, cx));
        if self.kind == Kind::Weight {
            // There are too many for one column.
            while let Some(left) = values.next() {
                let row: Div = pair().child(left).children(values.next());
                fields.push(row.into_any_element());
            }
        } else {
            fields.extend(values);
        }
        if self.kind == Kind::Glucose {
            fields.push(self.meal_field(cx));
        }
        let name = text::text("field", "comment");
        let comment = input("comment", name.clone(), &self.comment, &self.work);
        fields.push(field(name, comment, None, cx));
        fields.extend(self.hint(cx));
        fields
    }
}

/// The database does not know which of the units is used, so both are shown.
fn unit(field: &str) -> Option<String> {
    let has_none = matches!(field, "int_fat" | "bmi" | "age");
    (!has_none).then(|| text::text("unit", field))
}

impl Form for RecordForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        let action = match self.mode {
            Mode::Create | Mode::CreateAs => t!("record.create_title"),
            Mode::Modify => t!("record.modify_title"),
            Mode::Delete => t!("record.delete_title"),
            Mode::View => t!("record.view_title"),
        };
        format!("{action} - {}", text::kind(self.kind))
    }

    fn width(&self) -> f32 {
        let is_list = matches!(self.mode, Mode::Delete | Mode::View);
        match self.kind {
            Kind::Weight if !is_list => 490.,
            _ => 400.,
        }
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        match self.mode {
            Mode::View => None,
            Mode::Delete => Some((t!("button.delete").into_owned(), ButtonVariant::Danger)),
            _ => Some((t!("button.save").into_owned(), ButtonVariant::Primary)),
        }
    }

    fn ready(&self, cx: &App) -> bool {
        matches!(self.mode, Mode::Delete | Mode::View) || self.entry(cx).is_some()
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            Mode::Delete | Mode::View => self.work.take_focus(window, cx),
            _ => self.values[0].update(cx, |s, cx| s.focus(window, cx)),
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entry = match (&self.original, self.mode) {
            (Some(r), Mode::Delete) => Some(r.entry.clone()),
            _ => self.entry(cx),
        };
        if let Some(entry) = entry {
            self.save(entry, window, cx);
        }
    }
}

impl Render for RecordForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = match (&self.original, self.mode) {
            (Some(r), Mode::View) => vec![self.show(r, cx)],
            (Some(r), Mode::Delete) => vec![
                self.show(r, cx),
                error_text(t!("record.delete_warn").into_owned(), cx),
            ],
            _ => self.fields(cx),
        };
        frame(self, fields, cx)
    }
}
