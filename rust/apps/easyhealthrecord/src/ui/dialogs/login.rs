//! Waits while the user logs in to Google or Microsoft in the browser.

use super::{Form, Work, frame, keyring, note};
use crate::{
    sync::{
        Config, Method,
        background::Background,
        oauth::{self, Event, Login},
        secret::Secrets,
    },
    ui::{app::AppView, text},
};
use gpui_kit::{
    ClipboardItem, Context, IntoElement, ParentElement as _, Render, Styled as _, Window,
    component::{
        Disableable as _,
        button::{Button, ButtonVariant},
        h_flex,
        spinner::Spinner,
    },
    div,
};
use rust_i18n::t;

/// What comes after the login.
pub type Next = fn(&mut AppView, &mut Window, &mut Context<AppView>);

struct LoginForm {
    work: Work,
    config: Config,
    method: Method,
    next: Next,
    /// The page in the browser.
    page: Option<String>,
    copied: bool,
    /// `None` when it has failed.
    login: Option<Background>,
}

pub fn open(
    app: &AppView,
    method: Method,
    next: Next,
    window: &mut Window,
    cx: &mut Context<AppView>,
) {
    let (work, config) = (Work::new(cx), app.settings.sync.clone());
    super::show(window, cx, |window, cx| {
        let mut form = LoginForm {
            work,
            config,
            method,
            next,
            page: None,
            copied: false,
            login: None,
        };
        form.begin(window, cx);
        form
    });
}

/// The company that has the account.
pub fn company(method: Method) -> &'static str {
    match method {
        Method::OneDrive => "Microsoft",
        _ => "Google",
    }
}

impl LoginForm {
    fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = None;
        self.copied = false;
        self.work.error = None;
        let text = t!("login.page").into_owned();
        let (login, mut events) = oauth::login(&self.config, self.method, text);
        self.login = Some(login);
        cx.spawn_in(window, async move |form, cx| {
            while let Some(event) = events.recv().await {
                let receive = |form: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                    form.receive(event, window, cx);
                };
                if form.update_in(cx, receive).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn receive(&mut self, event: Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            Event::Open(page) => {
                cx.open_url(&page);
                self.page = Some(page);
            }
            Event::Done(result) => {
                self.login = None;
                match result {
                    Ok(login) => self.finish(login, window, cx),
                    Err(e) => self.work.error = Some(text::sync_error(&e)),
                }
            }
        }
        cx.notify();
    }

    fn finish(&mut self, login: Login, window: &mut Window, cx: &mut Context<Self>) {
        // The browser is in front now.
        window.activate_window();
        self.work.close(window, cx);
        let (method, next) = (self.method, self.next);
        let _ = self.work.app.update(cx, |app, cx| {
            if let Some(cloud) = app.settings.sync.cloud_mut(method) {
                cloud.account = login.account;
            }
            app.save_settings(window, cx);
            cx.notify();
            let name = Config {
                method,
                ..Default::default()
            };
            let name = name.secret_name();
            let job = move |secrets: &Secrets, place| secrets.save(place, &name, &login.secret);
            keyring::keep(app, window, cx, job, next);
        });
    }
}

impl Form for LoginForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("login.title", company = company(self.method)).into_owned()
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        Some(if self.login.is_some() {
            (t!("login.open").into_owned(), ButtonVariant::default())
        } else {
            (t!("book.retry").into_owned(), ButtonVariant::Primary)
        })
    }

    fn ready(&self, _: &gpui_kit::App) -> bool {
        self.login.is_none() || self.page.is_some()
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.page {
            Some(page) if self.login.is_some() => cx.open_url(page),
            _ => self.begin(window, cx),
        }
    }
}

impl Render for LoginForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut fields = Vec::new();
        if self.login.is_some() {
            let text = t!("login.waiting", company = company(self.method)).into_owned();
            let waiting = h_flex()
                .w_full()
                .gap_3()
                .child(Spinner::new())
                .child(div().flex_1().min_w_0().child(text));
            fields.push(waiting.into_any_element());
            let promise = match self.method {
                Method::OneDrive => t!("login.promise_onedrive"),
                _ => t!("login.promise_google"),
            };
            fields.push(note(promise.into_owned(), cx));
            // Google redirects to an address that only works in the same browser, so it is no use
            // to copy that one.
            let label = match self.copied {
                true => t!("login.copied"),
                false => t!("login.copy"),
            };
            let copy = Button::new("login-copy")
                .label(label.into_owned())
                .disabled(self.page.is_none())
                .on_click(cx.listener(|form, _, _, cx| {
                    if let Some(page) = form.page.clone() {
                        cx.write_to_clipboard(ClipboardItem::new_string(page));
                        form.copied = true;
                        cx.notify();
                    }
                }));
            let hint = div().flex_1().min_w_0();
            fields.push(
                h_flex()
                    .w_full()
                    .gap_3()
                    .child(hint.child(note(t!("login.other_browser").into_owned(), cx)))
                    .child(copy)
                    .into_any_element(),
            );
        }
        frame(self, fields, cx)
    }
}
