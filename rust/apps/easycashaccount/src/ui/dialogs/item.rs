//! Creating, modifying, deleting and viewing a transaction.

use super::{
    Form, Work, date_field, date_input, date_of, details, error_text, field, frame, input,
    keep_adding, note, notify_success, start, text_input,
};
use crate::{
    ledger::{Database, Date, Entry, Kind, Transaction, money},
    ui::{app::AppView, list::money_text, text},
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window,
    component::{
        IndexPath,
        button::{Button, ButtonVariant, ButtonVariants as _},
        date_picker::DatePickerState,
        h_flex,
        input::{InputEvent, InputState},
        select::{Select, SelectState},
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

const KINDS: [Kind; 3] = [Kind::Income, Kind::Expense, Kind::Budget];

type Choice = Entity<SelectState<Vec<SharedString>>>;

struct ItemForm {
    work: Work,
    path: PathBuf,
    mode: Mode,
    /// What the dialog was opened for.
    original: Option<Transaction>,
    types: Vec<String>,
    date: Entity<DatePickerState>,
    type_name: Choice,
    kind: Choice,
    money: Entity<InputState>,
    descript: Entity<InputState>,
    location: Entity<InputState>,
    /// Errors are only shown after the first attempt to save.
    checked: bool,
    _subscriptions: Vec<Subscription>,
}

pub fn open(app: &AppView, mode: Mode, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = &app.book else { return };
    let original = match mode {
        Mode::Create => None,
        _ => match app.selected_transaction() {
            Some(t) => Some(t),
            None => return,
        },
    };
    let path = book.file.path.clone();
    let mut types = book.types.clone();
    if let Some(t) = &original
        && !types.contains(&t.entry.type_name)
    {
        types.push(t.entry.type_name.clone());
    }
    let work = Work::new(cx);
    super::show(window, cx, |window, cx| {
        ItemForm::new(work, path, mode, original, types, window, cx)
    });
}

impl ItemForm {
    fn new(
        work: Work,
        path: PathBuf,
        mode: Mode,
        original: Option<Transaction>,
        types: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let entry = original.as_ref().map(|t| &t.entry);
        let date = match entry {
            Some(e) if !mode.is_new() => e.date,
            _ => Date::today(),
        };
        let chosen = entry.and_then(|e| types.iter().position(|t| *t == e.type_name));
        let kind = entry.map_or(Kind::Expense, |e| e.kind);
        let kinds = KINDS.map(|k| text::kind(k).into()).to_vec();
        let names = types.iter().map(|t| text::single_line(t).into()).collect();
        let kind_index = KINDS.iter().position(|k| *k == kind);
        let amount = entry.map(|e| money::plain(e.money)).unwrap_or_default();
        let money = text_input(&amount, String::new(), window, cx);
        // The fields have one line only.
        let line = |text: &String| text::single_line(text);
        let descript = entry.map(|e| line(&e.descript)).unwrap_or_default();
        let location = entry.map(|e| line(&e.location)).unwrap_or_default();
        let check = |_: &mut Self, _, _: &InputEvent, cx: &mut Context<Self>| cx.notify();
        Self {
            date: date_input(date, window, cx),
            type_name: select(names, chosen, window, cx),
            kind: select(kinds, kind_index, window, cx),
            descript: text_input(&descript, String::new(), window, cx),
            location: text_input(&location, String::new(), window, cx),
            _subscriptions: vec![cx.subscribe(&money, check)],
            money,
            work,
            path,
            mode,
            original,
            types,
            checked: false,
        }
    }

    fn entry(&self, cx: &App) -> Option<Entry> {
        let type_index = self.type_name.read(cx).selected_index(cx)?.row;
        let kind_index = self.kind.read(cx).selected_index(cx)?.row;
        let amount = self.money.read(cx).value();
        let old = self.original.as_ref().map(|t| &t.entry);
        // An untouched field keeps the stored value, which may not fit into the field.
        let keep = |state: &Entity<InputState>, old: Option<&String>| {
            let new = state.read(cx).value();
            match old {
                Some(old) if text::single_line(old) == text::single_line(&new) => old.clone(),
                _ => new.trim().to_owned(),
            }
        };
        let money = match old {
            Some(old) if money::plain(old.money) == amount.trim() => old.money,
            _ => money::parse(&amount).ok()?,
        };
        Some(Entry {
            date: date_of(&self.date, cx)?,
            type_name: self.types.get(type_index)?.clone(),
            kind: *KINDS.get(kind_index)?,
            money,
            descript: keep(&self.descript, old.map(|e| &e.descript)),
            location: keep(&self.location, old.map(|e| &e.location)),
        })
    }

    fn save(&mut self, entry: Entry, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let no = self.original.as_ref().map(|t| t.no);
        let mode = self.mode;
        let written = entry.clone();
        let job = move |cancel: &_, _: &_| {
            let mut database = Database::open(&path)?;
            match no {
                Some(no) if mode == Mode::Modify => {
                    database.update(no, &written, cancel)?;
                    Ok(no)
                }
                Some(no) if mode == Mode::Delete => {
                    database.delete(no, cancel)?;
                    Ok(no)
                }
                _ => database.add(&written, cancel),
            }
        };
        start(self, 0, window, cx, job, move |form, no, window, cx| {
            form.saved(Transaction { no, entry }, window, cx);
        });
    }

    fn saved(&mut self, t: Transaction, window: &mut Window, cx: &mut Context<Self>) {
        let name = text::single_line(&t.entry.type_name);
        let money = text::amount(t.entry.money);
        let message = match self.mode {
            Mode::Modify => t!("item.modified", name = name, money = money),
            Mode::Delete => t!("item.deleted", name = name, money = money),
            _ => t!("item.created", name = name, money = money),
        };
        notify_success(message.into_owned(), window, cx);
        let mode = self.mode;
        let keep_adding = self.work.app.update(cx, |app, cx| {
            app.changed(&self.path, cx, |book| {
                let Some(page) = book.base_mut() else { return };
                let no = t.no;
                match mode {
                    Mode::Delete => {
                        let next = page.content.neighbor(Some(no), true);
                        let next = next.filter(|next| *next != no).or_else(|| {
                            page.content.neighbor(Some(no), false).filter(|n| *n != no)
                        });
                        page.content.remove(no);
                        page.select_changed(next);
                    }
                    Mode::Modify => {
                        page.content.replace(t);
                        page.select_changed(Some(no));
                    }
                    _ => {
                        page.content.insert(t);
                        page.select_changed(Some(no));
                    }
                }
            });
            app.settings.keep_adding
        });
        if mode.is_new() && keep_adding.unwrap_or_default() {
            self.clear(window, cx);
        } else {
            self.work.close(window, cx);
        }
    }

    /// Only the date is kept for the next transaction.
    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.original = None;
        self.mode = Mode::Create;
        self.checked = false;
        for state in [&self.money, &self.descript, &self.location] {
            state.update(cx, |state, cx| state.set_value("", window, cx));
        }
        self.type_name.update(cx, |state, cx| {
            state.set_selected_index(None, window, cx);
        });
        let expense = KINDS.iter().position(|k| *k == Kind::Expense);
        self.kind.update(cx, |state, cx| {
            state.set_selected_index(expense.map(IndexPath::new), window, cx);
        });
        self.focus(window, cx);
    }

    fn show(&self, t: &Transaction, cx: &App) -> AnyElement {
        let e = &t.entry;
        let column = |key| text::text("column", key);
        let plain = |s: &str| div().child(s.to_owned()).into_any_element();
        details(
            vec![
                (column("no"), plain(&t.no.to_string())),
                (column("date"), plain(&text::date(e.date))),
                (column("type"), plain(&e.type_name)),
                (column("kind"), plain(&text::kind(e.kind))),
                (column("money"), money_text(e.money, cx)),
                (column("descript"), plain(&e.descript)),
                (column("location"), plain(&e.location)),
            ],
            cx,
        )
    }

    fn fields(&self, cx: &App) -> Vec<AnyElement> {
        let busy = self.work.is_running();
        let column = |key| text::text("column", key);
        let wrong = |is_wrong: bool, key: &str| is_wrong.then(|| text::text("error", key));
        let amount = self.money.read(cx).value();
        let money_error = money::parse(&amount)
            .err()
            .filter(|_| self.checked || !amount.trim().is_empty())
            .filter(|_| self.entry_money_changed(&amount))
            .map(text::money_error);
        let no_type = self.type_name.read(cx).selected_index(cx).is_none();
        let no_date = date_of(&self.date, cx).is_none();
        let type_name = Select::new(&self.type_name)
            .placeholder(t!("item.choose_type").into_owned())
            .accessibility_label(column("type"))
            .disabled(busy);
        let kind = Select::new(&self.kind)
            .accessibility_label(column("kind"))
            .disabled(busy);
        let half = |element| div().flex_1().min_w_0().child(element);
        let money = input("money", column("money"), &self.money, &self.work);
        let descript = input("descript", column("descript"), &self.descript, &self.work);
        let location = input("location", column("location"), &self.location, &self.work);
        vec![
            field(
                column("date"),
                date_field(&self.date, busy),
                wrong(self.checked && no_date, "no_date"),
                cx,
            ),
            field(
                column("type"),
                type_name,
                wrong(self.checked && no_type, "no_type"),
                cx,
            ),
            h_flex()
                .w_full()
                .items_start()
                .gap_3()
                .child(half(field(column("kind"), kind, None, cx)))
                .child(half(field(column("money"), money, money_error, cx)))
                .into_any_element(),
            field(column("descript"), descript, None, cx),
            field(column("location"), location, None, cx),
        ]
    }

    /// The stored amount is accepted even if it could not be entered.
    fn entry_money_changed(&self, amount: &str) -> bool {
        let old = self.original.as_ref().map(|t| money::plain(t.entry.money));
        old.is_none_or(|old| old != amount.trim())
    }
}

fn select(
    names: Vec<SharedString>,
    index: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) -> Choice {
    cx.new(|cx| SelectState::new(names, index.map(IndexPath::new), window, cx))
}

impl Form for ItemForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        match self.mode {
            Mode::Create | Mode::CreateAs => t!("item.create_title"),
            Mode::Modify => t!("item.modify_title"),
            Mode::Delete => t!("item.delete_title"),
            Mode::View => t!("item.view_title"),
        }
        .into_owned()
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        match self.mode {
            Mode::View => None,
            Mode::Delete => Some((t!("button.delete").into_owned(), ButtonVariant::Danger)),
            _ if self.types.is_empty() => None,
            _ => Some((t!("button.save").into_owned(), ButtonVariant::Primary)),
        }
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            _ if self.button().is_none() => self.work.take_focus(window, cx),
            Mode::Delete | Mode::View => self.work.take_focus(window, cx),
            Mode::Modify | Mode::CreateAs => self.money.update(cx, |s, cx| s.focus(window, cx)),
            Mode::Create => self.type_name.update(cx, |s, cx| s.focus(window, cx)),
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.checked = true;
        let entry = match (&self.original, self.mode) {
            (Some(t), Mode::Delete) => Some(t.entry.clone()),
            _ => self.entry(cx),
        };
        if let Some(entry) = entry {
            self.save(entry, window, cx);
        }
        cx.notify();
    }

    fn extra(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.mode.is_new() || self.types.is_empty() {
            return None;
        }
        keep_adding(&self.work, |settings| &mut settings.keep_adding, cx)
    }
}

impl Render for ItemForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = match (&self.original, self.mode) {
            (Some(t), Mode::View) => vec![self.show(t, cx)],
            (Some(t), Mode::Delete) => vec![
                self.show(t, cx),
                error_text(t!("item.delete_warn").into_owned(), cx),
            ],
            _ if self.types.is_empty() => {
                let add = Button::new("add-types")
                    .primary()
                    .label(t!("book.add_types").into_owned())
                    .on_click(cx.listener(|form, _, window, cx| {
                        form.work.close(window, cx);
                        let _ = form.work.app.update(cx, |app, cx| {
                            super::types::create(app, window, cx);
                        });
                    }));
                vec![
                    note(t!("item.no_types").into_owned(), cx),
                    h_flex().child(add).into_any_element(),
                ]
            }
            _ => self.fields(cx),
        };
        frame(self, fields, cx)
    }
}
