//! Creating, renaming, merging and deleting transaction types.

use super::{
    Form, Work, error_text, field, frame, input, keep_adding, note, notify_success, start,
    text_input,
};
use crate::{
    ledger::Database,
    ui::{app::AppView, text},
};
use gpui_kit::{
    AnyElement, App, Context, Entity, IntoElement, Render, Subscription, Window,
    component::{
        button::ButtonVariant,
        input::{InputEvent, InputState},
    },
};
use rust_i18n::t;
use std::path::PathBuf;

enum Mode {
    Create,
    Modify { from: String },
    Delete { name: String },
}

struct TypeForm {
    work: Work,
    path: PathBuf,
    mode: Mode,
    types: Vec<String>,
    /// How many transactions use the type.
    usage: usize,
    name: Entity<InputState>,
    /// Asks before the type is merged with another one.
    merging: bool,
    _subscription: Subscription,
}

pub fn create(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    open(app, Mode::Create, window, cx);
}

pub fn modify(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let selected = app.book.as_ref().and_then(|b| b.selected_type.clone());
    if let Some(from) = selected {
        open(app, Mode::Modify { from }, window, cx);
    }
}

pub fn delete(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let selected = app.book.as_ref().and_then(|b| b.selected_type.clone());
    if let Some(name) = selected {
        open(app, Mode::Delete { name }, window, cx);
    }
}

fn open(app: &AppView, mode: Mode, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = &app.book else { return };
    let old = match &mode {
        Mode::Create => "",
        Mode::Modify { from: name } | Mode::Delete { name } => name,
    };
    let usage = book.usage(old);
    let (path, types) = (book.file.path.clone(), book.types.clone());
    let work = Work::new(cx);
    let old = old.to_owned();
    super::show(window, cx, |window, cx| {
        let name = text_input(&old, t!("type.name_hint").into_owned(), window, cx);
        TypeForm {
            _subscription: cx.subscribe(&name, |_, _, _: &InputEvent, cx| cx.notify()),
            work,
            path,
            mode,
            types,
            usage,
            name,
            merging: false,
        }
    });
}

impl TypeForm {
    fn value(&self, cx: &App) -> String {
        self.name.read(cx).value().trim().to_owned()
    }

    fn exists(&self, cx: &App) -> bool {
        self.types.contains(&self.value(cx))
    }

    fn create(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let new = name.clone();
        start(
            self,
            0,
            window,
            cx,
            move |cancel, _| Database::open(&path)?.add_type(&new, cancel),
            move |form, (), window, cx| {
                let message = t!("type.created", name = text::single_line(&name));
                form.types.push(name.clone());
                form.publish(
                    message.into_owned(),
                    Some(name),
                    window,
                    cx,
                    |types, name| {
                        types.extend(name.cloned());
                    },
                );
                let app = form.work.app.upgrade();
                if app.is_some_and(|app| app.read(cx).settings.keep_adding_types) {
                    let name = &form.name;
                    name.update(cx, |state, cx| state.set_value("", window, cx));
                    form.focus(window, cx);
                } else {
                    form.work.close(window, cx);
                }
            },
        );
    }

    fn modify(&mut self, from: String, to: String, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let merge = self.merging;
        let (old, new) = (from.clone(), to.clone());
        start(
            self,
            0,
            window,
            cx,
            move |cancel, _| Database::open(&path)?.rename_type(&old, &new, merge, cancel),
            move |form, _, window, cx| {
                let _ = form.work.app.update(cx, |app, cx| {
                    app.changed(&form.path, cx, |book| {
                        if let Some(page) = book.base_mut() {
                            page.content.rename_type(&from, &to);
                        }
                    });
                });
                let message = t!("type.modified", name = text::single_line(&to));
                form.finish(message.into_owned(), Some(to), window, cx, |types, to| {
                    types.retain(|t| *t != from && Some(t) != to);
                    types.extend(to.cloned());
                });
            },
        );
    }

    fn delete(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let old = name.clone();
        start(
            self,
            0,
            window,
            cx,
            move |cancel, _| Database::open(&path)?.delete_type(&old, cancel),
            move |form, (), window, cx| {
                let message = t!("type.deleted", name = text::single_line(&name));
                form.finish(message.into_owned(), None, window, cx, |types, _| {
                    types.retain(|t| *t != name);
                });
            },
        );
    }

    fn finish(
        &self,
        message: String,
        selected: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Vec<String>, Option<&String>),
    ) {
        self.publish(message, selected, window, cx, change);
        self.work.close(window, cx);
    }

    /// Tells the user and the list of types what has changed.
    fn publish(
        &self,
        message: String,
        selected: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Vec<String>, Option<&String>),
    ) {
        notify_success(message, window, cx);
        let _ = self.work.app.update(cx, |app, cx| {
            app.changed(&self.path, cx, |book| {
                change(&mut book.types, selected.as_ref());
                text::sort(&mut book.types);
                book.selected_type = selected;
                if book.pages.len() == 1 {
                    book.types_tab = true;
                }
            });
        });
    }
}

impl Form for TypeForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        match self.mode {
            Mode::Create => t!("type.create_title"),
            Mode::Modify { .. } if self.merging => t!("type.merge_title"),
            Mode::Modify { .. } => t!("type.modify_title"),
            Mode::Delete { .. } => t!("type.delete_title"),
        }
        .into_owned()
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        let (label, variant) = match self.mode {
            Mode::Delete { .. } => (t!("button.delete"), ButtonVariant::Danger),
            _ if self.merging => (t!("button.merge"), ButtonVariant::Danger),
            _ => (t!("button.save"), ButtonVariant::Primary),
        };
        Some((label.into_owned(), variant))
    }

    fn ready(&self, cx: &App) -> bool {
        match &self.mode {
            Mode::Create => !self.value(cx).is_empty() && !self.exists(cx),
            Mode::Modify { from } => !self.value(cx).is_empty() && self.value(cx) != *from,
            Mode::Delete { .. } => self.usage == 0,
        }
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.mode {
            Mode::Delete { .. } => self.work.take_focus(window, cx),
            _ => self.name.update(cx, |state, cx| state.focus(window, cx)),
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.value(cx);
        match &self.mode {
            Mode::Create => self.create(value, window, cx),
            Mode::Modify { .. } if self.exists(cx) && !self.merging => {
                self.merging = true;
                self.work.take_focus(window, cx);
                cx.notify();
            }
            Mode::Modify { from } => self.modify(from.clone(), value, window, cx),
            Mode::Delete { name } => self.delete(name.clone(), window, cx),
        }
    }

    fn extra(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        matches!(self.mode, Mode::Create)
            .then(|| keep_adding(&self.work, |s| &mut s.keep_adding_types, cx))?
    }

    fn step_back(&mut self, _: &mut Window, cx: &mut Context<Self>) -> bool {
        cx.notify();
        std::mem::take(&mut self.merging)
    }
}

impl Render for TypeForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = t!("type.name").into_owned();
        let name = |error: Option<String>, cx: &App| -> AnyElement {
            let control = input("type-name", label.clone(), &self.name, &self.work);
            field(label.clone(), control, error, cx)
        };
        let usage = || (self.usage > 0).then(|| t!("type.usage", count = self.usage));
        let fields = match &self.mode {
            Mode::Create => {
                let exists = self.exists(cx) && !self.work.is_running();
                vec![name(
                    exists.then(|| t!("error.type_exists").into_owned()),
                    cx,
                )]
            }
            Mode::Modify { from } if self.merging => {
                let (from, to) = (text::single_line(from), text::single_line(&self.value(cx)));
                let warning = t!("type.merge_warn", from = from, to = to, count = self.usage);
                vec![error_text(warning.into_owned(), cx)]
            }
            Mode::Modify { .. } => {
                let mut fields = vec![name(None, cx)];
                fields.extend(usage().map(|usage| note(usage.into_owned(), cx)));
                fields
            }
            Mode::Delete { name } => {
                let name = text::single_line(name);
                let mut fields = vec![note(t!("type.delete_warn", name = name).into_owned(), cx)];
                if self.usage > 0 {
                    let warning = t!("type.in_use", count = self.usage);
                    fields.push(error_text(warning.into_owned(), cx));
                }
                fields
            }
        };
        frame(self, fields, cx)
    }
}
