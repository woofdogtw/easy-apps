//! Dialogs. Each is a view that implements [`Form`]; this file has what they share.
//!
//! While a form writes to a database its fields are locked, but it can be cancelled. Errors are
//! shown inside the dialog, so that nothing the user has entered is lost.

pub mod file;
pub mod find;
pub mod import;
pub mod item;
pub mod keyring;
pub mod licenses;
pub mod login;
pub mod look;
pub mod menu;
pub mod options;
pub mod range;
pub mod sync;
pub mod transfer;
pub mod types;

use super::{app::AppView, files::TICK, text};
use crate::{
    ledger::{Cancel, Date, Error, Result},
    settings::Settings,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, WeakEntity, Window,
    component::{
        ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
        button::{Button, ButtonVariant, ButtonVariants as _},
        checkbox::Checkbox,
        date_picker::{DatePicker, DatePickerState},
        dialog::DialogId,
        h_flex,
        input::{Input, InputState},
        notification::Notification,
        progress::Progress,
        v_flex,
    },
    div, px,
};
use rust_i18n::t;
use std::{
    cell::Cell,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

/// Tells the screen how far running work is.
#[derive(Debug, Clone, Default)]
pub struct Counter(Arc<AtomicUsize>);

impl Counter {
    pub fn set(&self, n: usize) {
        self.0.store(n, Ordering::Relaxed);
    }

    fn get(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

struct Running {
    cancel: Cancel,
    counter: Counter,
    /// 0 when the work is too short to show its progress.
    total: usize,
}

/// The part of a form that deals with the dialog around it and the work it starts.
pub struct Work {
    pub app: WeakEntity<AppView>,
    /// Holds the focus when there is no field, so that Enter and Escape reach the dialog.
    focus: FocusHandle,
    dialog: Option<DialogId>,
    running: Option<Running>,
    error: Option<String>,
}

impl Work {
    pub fn new(app: &Context<AppView>) -> Self {
        Self {
            app: app.weak_entity(),
            focus: app.focus_handle(),
            dialog: None,
            running: None,
            error: None,
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn take_focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    pub fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some(id) = self.dialog {
            window.close_dialog_by_id(id, cx);
        }
    }
}

pub trait Form: Render + Sized {
    fn work(&self) -> &Work;
    fn work_mut(&mut self) -> &mut Work;
    fn title(&self) -> String;

    /// The main button. `None` for dialogs that only show something.
    fn button(&self) -> Option<(String, ButtonVariant)> {
        Some((t!("button.ok").into_owned(), ButtonVariant::Primary))
    }

    /// Whether the main button can be used.
    fn ready(&self, _: &App) -> bool {
        true
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>);

    /// Puts the cursor into the first field.
    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.work().take_focus(window, cx);
    }

    /// Returns to the previous step of the form, if there is one.
    fn step_back(&mut self, _: &mut Window, _: &mut Context<Self>) -> bool {
        false
    }

    /// Something on the left of the buttons.
    fn extra(&self, _: &mut Context<Self>) -> Option<AnyElement> {
        None
    }
}

/// The choice to create another one after saving, which is remembered in `choice`.
fn keep_adding(
    work: &Work,
    choice: fn(&mut Settings) -> &mut bool,
    cx: &App,
) -> Option<AnyElement> {
    let app = work.app.upgrade()?;
    let checked = *choice(&mut app.read(cx).settings.clone());
    let checkbox = Checkbox::new("keep-adding")
        .label(t!("item.keep_adding").into_owned())
        .checked(checked)
        .on_click(move |on, window, cx| {
            let on = *on;
            app.update(cx, |app, cx| {
                *choice(&mut app.settings) = on;
                app.save_settings(window, cx);
                cx.notify();
            });
        });
    Some(checkbox.into_any_element())
}

pub fn show<F: Form>(
    window: &mut Window,
    cx: &mut Context<AppView>,
    build: impl FnOnce(&mut Window, &mut Context<F>) -> F,
) -> Entity<F> {
    let form = cx.new(|cx| build(window, cx));
    let view = form.clone();
    let focused = Cell::new(false);
    let id = window.open_dialog(cx, move |dialog, window, cx| {
        if !focused.replace(true) {
            // The dialog takes the focus when it opens, so this has to come after it.
            let view = view.clone();
            window.defer(cx, move |window, cx| {
                view.update(cx, |form, cx| form.focus(window, cx));
            });
        }
        let (ok, cancel) = (view.clone(), view.clone());
        dialog
            .title(view.read(cx).title())
            .w(px(420.))
            .overlay_closable(false)
            .close_button(false)
            .child(view.clone())
            // The form closes the dialog by itself when its work is done.
            .on_ok(move |_, window, cx| {
                ok.update(cx, |form, cx| submit(form, window, cx));
                false
            })
            .on_cancel(move |_, window, cx| {
                cancel.update(cx, |form, cx| dismiss(form, window, cx));
                false
            })
    });
    form.update(cx, |form, _| form.work_mut().dialog = Some(id));
    form
}

fn submit<F: Form>(form: &mut F, window: &mut Window, cx: &mut Context<F>) {
    if form.button().is_none() {
        form.work().close(window, cx);
    } else if !form.work().is_running() && form.ready(cx) {
        form.submit(window, cx);
    }
}

fn dismiss<F: Form>(form: &mut F, window: &mut Window, cx: &mut Context<F>) {
    if let Some(running) = &form.work().running {
        // The dialog closes when the work has stopped: it may have finished already.
        running.cancel.cancel();
    } else if form.step_back(window, cx) {
        form.work_mut().error = None;
    } else {
        form.work().close(window, cx);
    }
    cx.notify();
}

/// Runs `job` in the background and hands its result to `done`.
pub fn start<F: Form, T: Send + 'static>(
    form: &mut F,
    total: usize,
    window: &mut Window,
    cx: &mut Context<F>,
    job: impl FnOnce(&Cancel, &Counter) -> Result<T> + Send + 'static,
    done: impl FnOnce(&mut F, T, &mut Window, &mut Context<F>) + 'static,
) {
    let cancel = Cancel::default();
    let counter = Counter::default();
    let work = form.work_mut();
    work.error = None;
    work.running = Some(Running {
        cancel: cancel.clone(),
        counter: counter.clone(),
        total,
    });
    cx.notify();
    if total > 0 {
        cx.spawn(async move |form, cx| {
            let running = |form: &mut F, cx: &mut Context<F>| {
                cx.notify();
                form.work().is_running()
            };
            while form.update(cx, running).unwrap_or_default() {
                cx.background_executor().timer(TICK).await;
            }
        })
        .detach();
    }
    let job = cx
        .background_executor()
        .spawn(async move { job(&cancel, &counter) });
    cx.spawn_in(window, async move |form, cx| {
        let result = job.await;
        let _ = form.update_in(cx, |form, window, cx| {
            form.work_mut().running = None;
            match result {
                Ok(value) => done(form, value, window, cx),
                Err(Error::Cancelled) => {
                    form.work().close(window, cx);
                    let message = t!("work.cancelled").into_owned();
                    window.push_notification(Notification::info(message), cx);
                }
                Err(e) => form.work_mut().error = Some(text::error(&e)),
            }
            cx.notify();
        });
    })
    .detach();
}

/// The fields of a form with its error, progress and buttons below.
pub fn frame<F: Form>(form: &F, fields: Vec<AnyElement>, cx: &mut Context<F>) -> Div {
    let work = form.work();
    let running = work.running.as_ref();
    let stopping = running.is_some_and(|r| r.cancel.is_cancelled());
    let progress = running.filter(|r| r.total > 0).map(|r| {
        let done = r.counter.get();
        v_flex()
            .gap_1()
            .child(Progress::new("work").value(done as f32 * 100. / r.total as f32))
            .child(t!("work.progress", done = done, total = r.total).into_owned())
    });
    let error = work.error.clone().map(|e| error_text(e, cx));
    let button = form.button();
    let cancel = match button {
        Some(_) => t!("button.cancel"),
        None => t!("button.close"),
    };
    let cancel = Button::new("dialog-cancel")
        .label(cancel.into_owned())
        .disabled(stopping)
        .on_click(cx.listener(|form, _, window, cx| dismiss(form, window, cx)));
    let ok = button.map(|(label, variant)| {
        Button::new("dialog-ok")
            .label(label)
            .with_variant(variant)
            .loading(running.is_some())
            .disabled(running.is_some() || !form.ready(cx))
            .on_click(cx.listener(|form, _, window, cx| submit(form, window, cx)))
    });
    let extra = form.extra(cx);
    v_flex()
        .track_focus(&work.focus)
        .w_full()
        .gap_3()
        .text_sm()
        .children(fields)
        .children(progress)
        .children(error)
        .child(
            h_flex()
                .w_full()
                .pt_1()
                .gap_2()
                .child(div().flex_1().min_w_0().children(extra))
                .child(cancel)
                .children(ok),
        )
}

pub fn error_text(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .text_color(cx.theme().red)
        .child(text.into())
        .into_any_element()
}

pub fn note(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
        .into_any_element()
}

/// A field with its label above and, if its content is wrong, the reason below.
pub fn field(
    label: String,
    control: impl IntoElement,
    error: Option<String>,
    cx: &App,
) -> AnyElement {
    v_flex()
        .w_full()
        .gap_1()
        .child(label)
        .child(control)
        .children(error.map(|e| error_text(e, cx)))
        .into_any_element()
}

pub fn text_input(
    value: &str,
    hint: String,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    cx.new(|cx| {
        let input = InputState::new(window, cx).placeholder(hint);
        input.default_value(SharedString::from(value))
    })
}

pub fn input(
    id: &'static str,
    label: String,
    state: &Entity<InputState>,
    work: &Work,
) -> impl IntoElement + use<> {
    Input::new(state)
        .id(id)
        .aria_label(label)
        .disabled(work.is_running())
}

pub fn date_input(date: Date, window: &mut Window, cx: &mut App) -> Entity<DatePickerState> {
    cx.new(|cx| {
        let mut state = DatePickerState::new(window, cx).date_format("%Y/%-m/%-d");
        if let Some(date) = date.civil() {
            state.set_date(date, window, cx);
        }
        state
    })
}

pub fn date_of(state: &Entity<DatePickerState>, cx: &App) -> Option<Date> {
    state.read(cx).date().start().map(Date::from)
}

pub fn date_field(state: &Entity<DatePickerState>, disabled: bool) -> impl IntoElement + use<> {
    DatePicker::new(state).w_full().disabled(disabled)
}

pub fn notify_success(message: String, window: &mut Window, cx: &mut App) {
    window.push_notification(Notification::success(message), cx);
}

pub fn notify_error(message: String, window: &mut Window, cx: &mut App) {
    window.push_notification(Notification::error(message), cx);
}

/// A small button that fills in a value.
pub fn shortcut(id: &'static str, label: String) -> Button {
    Button::new(id).small().outline().label(label)
}

/// Lines with a label on the left and a value on the right.
pub fn details(lines: Vec<(String, AnyElement)>, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    v_flex()
        .w_full()
        .gap_2()
        .children(lines.into_iter().map(|(label, value)| {
            h_flex()
                .items_start()
                .gap_3()
                .child(div().flex_none().w(px(90.)).text_color(muted).child(label))
                .child(div().flex_1().min_w_0().child(value))
        }))
        .into_any_element()
}
