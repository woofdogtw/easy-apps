//! The settings for synchronization, in a sheet on the right.

use super::{field, keyring, login, note, notify_error, notify_success, text_input};
use crate::{
    sync::{
        Config, Method,
        config::{Account, Tls},
        oauth,
        secret::{Place, Secrets},
    },
    ui::{app::AppView, bar::icon},
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _,
    PathPromptOptions, Render, SharedString, Styled as _, Subscription, WeakEntity, Window,
    component::{
        Disableable as _, Placement, WindowExt as _,
        alert::Alert,
        button::{Button, ButtonVariants as _},
        h_flex,
        input::{Input, InputEvent, InputState},
        radio::{Radio, RadioGroup},
        v_flex,
    },
    div, px,
};
use rust_i18n::t;
use std::path::PathBuf;

const METHODS: [Method; 5] = [
    Method::Off,
    Method::Ftp,
    Method::Sftp,
    Method::Google,
    Method::OneDrive,
];
const ENCRYPTIONS: [Tls; 3] = [Tls::Explicit, Tls::Implicit, Tls::Off];

struct Options {
    app: WeakEntity<AppView>,
    secrets: Secrets,
    saved: Config,
    method: Method,
    tls: Tls,
    with_key: bool,
    key: Option<PathBuf>,
    host: Entity<InputState>,
    port: Entity<InputState>,
    user: Entity<InputState>,
    secret: Entity<InputState>,
    folder: Entity<InputState>,
    /// The name of the password that is already saved, if there is one.
    stored: Option<String>,
    _subscriptions: Vec<Subscription>,
}

pub fn open(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let (saved, secrets) = (app.settings.sync.clone(), app.secrets.clone());
    let owner = cx.entity();
    let view = cx.new(|cx| {
        let mut input = || text_input("", String::new(), window, cx);
        let [host, port, user, folder] = [input(), input(), input(), input()];
        let secret = cx.new(|cx| InputState::new(window, cx).masked(true));
        let inputs = [&host, &port, &user, &folder, &secret];
        let mut _subscriptions: Vec<_> = inputs
            .map(|input| cx.subscribe(input, |_, _, _: &InputEvent, cx| cx.notify()))
            .into();
        // Logging in and out takes effect at once, even if nothing is applied.
        _subscriptions.push(cx.observe(&owner, |options: &mut Options, app, cx| {
            let sync = &app.read(cx).settings.sync;
            let accounts = (sync.google.account.clone(), sync.onedrive.account.clone());
            let saved = &mut options.saved;
            (saved.google.account, saved.onedrive.account) = accounts;
            cx.notify();
        }));
        let mut options = Options {
            app: owner.downgrade(),
            secrets,
            method: saved.method,
            saved,
            tls: Tls::default(),
            with_key: false,
            key: None,
            host,
            port,
            user,
            secret,
            folder,
            stored: None,
            _subscriptions,
        };
        options.choose_method(options.method, window, cx);
        options
    });
    window.open_sheet_at(Placement::Right, cx, move |sheet, _, _| {
        sheet
            .size(px(350.))
            .title(t!("app.sync_options").into_owned())
            .child(view.clone())
    });
}

impl Options {
    /// Shows what is saved for this method. Changes that were not applied are lost.
    fn choose_method(&mut self, method: Method, window: &mut Window, cx: &mut Context<Self>) {
        self.method = method;
        self.tls = self.saved.ftp.tls;
        self.key = self.saved.sftp.key.clone();
        self.with_key = self.key.is_some();
        let (host, port, user, folder) = match method {
            Method::Sftp => {
                let saved = &self.saved.sftp;
                (&saved.host, saved.port, &saved.user, &saved.folder)
            }
            Method::Ftp | Method::Off | Method::Google | Method::OneDrive => {
                let saved = &self.saved.ftp;
                (&saved.host, saved.port, &saved.user, &saved.folder)
            }
        };
        let folder = self.saved.cloud(method).map_or(folder, |c| &c.folder);
        let values = [
            (&self.host, host.clone()),
            (&self.port, port.to_string()),
            (&self.user, user.clone()),
            (&self.folder, folder.clone()),
            (&self.secret, String::new()),
        ];
        for (input, value) in values {
            set(input, value, window, cx);
        }
        self.look_for_secret(cx);
        cx.notify();
    }

    /// What is saved, but for another method.
    fn config_of(&self, method: Method) -> Config {
        Config {
            method,
            ..self.saved.clone()
        }
    }

    fn look_for_secret(&mut self, cx: &mut Context<Self>) {
        self.stored = None;
        let config = self.config_of(self.method);
        if !config.is_complete() {
            return;
        }
        let (name, secrets) = (config.secret_name(), self.secrets.clone());
        let found = cx.background_executor().spawn(async move {
            let found = secrets.stored(config.secrets, &name).is_some();
            found.then_some(name)
        });
        let method = self.method;
        cx.spawn(async move |options, cx| {
            let found = found.await;
            let _ = options.update(cx, |options, cx| {
                if options.method == method {
                    options.stored = found;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The settings as they are on the screen, or `None` if the port is wrong.
    fn draft(&self, cx: &App) -> Option<Config> {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
        let mut config = self.config_of(self.method);
        let (host, user, folder) = (text(&self.host), text(&self.user), text(&self.folder));
        let port = text(&self.port).parse().ok().filter(|port| *port > 0);
        match self.method {
            Method::Off => {}
            Method::Ftp => {
                let ftp = &mut config.ftp;
                (ftp.host, ftp.user, ftp.folder) = (host, user, folder);
                (ftp.port, ftp.tls) = (port?, self.tls);
            }
            Method::Sftp => {
                let sftp = &mut config.sftp;
                (sftp.host, sftp.user, sftp.folder) = (host, user, folder);
                sftp.port = port?;
                sftp.key = self.key.clone().filter(|_| self.with_key);
            }
            Method::Google => config.google.folder = folder,
            Method::OneDrive => config.onedrive.folder = folder,
        }
        Some(config)
    }

    fn host_problem(&self, cx: &App) -> Option<String> {
        let host = self.host.read(cx).value();
        let wrong = host
            .trim()
            .contains(|c: char| c == '/' || c.is_whitespace());
        wrong.then(|| t!("options.host_only").into_owned())
    }

    /// What would be saved, if there is something to save.
    fn changed(&self, cx: &App) -> Option<Config> {
        let draft = self.draft(cx)?;
        let key_is_missing = draft.method == Method::Sftp && self.with_key && self.key.is_none();
        let usable = draft.method == Method::Off
            || (draft.is_complete() && self.host_problem(cx).is_none() && !key_is_missing);
        let new_secret = draft.method != Method::Off && !self.secret.read(cx).value().is_empty();
        (usable && (draft != self.saved || new_secret)).then_some(draft)
    }

    fn apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(config) = self.changed(cx) else {
            return;
        };
        let name = config.secret_name();
        let secret = match config.method {
            Method::Off => String::new(),
            _ => self.secret.read(cx).value().to_string(),
        };
        // The password of a server that is not used any more should not stay around.
        let before = self.config_of(config.method);
        let unused = before.is_complete().then(|| before.secret_name());
        let unused = unused.filter(|n| config.method != Method::Off && *n != name);
        window.close_sheet(cx);
        let _ = self.app.update(cx, |app, cx| {
            app.settings.sync = config;
            app.save_settings(window, cx);
            let job = move |secrets: &Secrets, place| {
                if let Some(unused) = unused {
                    secrets.delete(place, &unused);
                }
                if secret.is_empty() {
                    Ok(())
                } else {
                    secrets.save(place, &name, &secret)
                }
            };
            keyring::keep(app, window, cx, job, |_, window, cx| {
                notify_success(t!("options.saved").into_owned(), window, cx);
            });
        });
    }

    fn log_out(&mut self, cx: &mut Context<Self>) {
        let method = self.method;
        let _ = self.app.update(cx, |app, cx| {
            if let Some(cloud) = app.settings.sync.cloud_mut(method) {
                cloud.account = Account::default();
            }
            // The sheet is in front of any message. If this fails, the account is still there after
            // the next start.
            let _ = app.settings.save(&app.paths);
            cx.notify();
        });
        let config = self.config_of(method);
        let (secrets, name) = (self.secrets.clone(), config.secret_name());
        cx.background_executor()
            .spawn(async move { secrets.delete(config.secrets, &name) })
            .detach();
    }

    fn choose_encryption(&mut self, tls: Tls, window: &mut Window, cx: &mut Context<Self>) {
        // Follows as long as the user has not chosen another port.
        if *self.port.read(cx).value() == *self.tls.port().to_string() {
            set(&self.port, tls.port().to_string(), window, cx);
        }
        self.tls = tls;
        cx.notify();
    }

    fn choose_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("options.key_file").into_owned().into()),
        });
        cx.spawn_in(window, async move |options, cx| {
            let answer = answer.await;
            let _ = options.update_in(cx, |options, window, cx| match answer {
                Ok(Ok(Some(paths))) => {
                    options.key = paths.into_iter().next();
                    cx.notify();
                }
                Ok(Err(e)) => notify_error(e.to_string(), window, cx),
                _ => {}
            });
        })
        .detach();
    }

    fn render_fields(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let text = |id: &'static str, label: String, state: &Entity<InputState>, error| {
            let input = Input::new(state).id(id).aria_label(label.clone());
            field(label, input, error, cx)
        };
        let host = t!("options.host").into_owned();
        let port = t!("options.port").into_owned();
        let port_problem = self.draft(cx).is_none();
        let port_problem = port_problem.then(|| t!("options.port_wrong").into_owned());
        let host = text("sync-host", host, &self.host, self.host_problem(cx));
        let port = text("sync-port", port, &self.port, port_problem);
        let user = t!("options.user").into_owned();
        let user = text("sync-user", user, &self.user, None);
        let folder = t!("options.folder").into_owned();
        let folder = text("sync-folder", folder, &self.folder, None);

        let mut fields = vec![host];
        if self.method == Method::Ftp {
            fields.extend(self.render_encryption(cx));
        }
        fields.extend([port, user]);
        if self.method == Method::Sftp {
            fields.extend(self.render_login(cx));
        }
        fields.extend(self.render_secret(cx));
        fields.push(folder);
        fields.push(note(t!("options.folder_note").into_owned(), cx));
        fields
    }

    fn render_cloud(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let account = self.saved.cloud(self.method).map(|c| &c.account);
        let account = account.filter(|a| !a.id.is_empty());
        let login = if let Some(account) = account {
            let log_out = Button::new("sync-logout")
                .label(t!("options.log_out").into_owned())
                .on_click(cx.listener(|options, _, _, cx| options.log_out(cx)));
            h_flex()
                .w_full()
                .gap_2()
                .child(div().flex_1().min_w_0().child(account.name.clone()))
                .child(log_out)
        } else {
            let method = self.method;
            let log_in = Button::new("sync-login")
                .label(t!("options.log_in").into_owned())
                .on_click(cx.listener(move |options, _, window, cx| {
                    let _ = options.app.update(cx, |app, cx| {
                        login::open(app, method, |_, _, _| {}, window, cx);
                    });
                }));
            h_flex().w_full().child(log_in)
        };
        let label = t!("options.account", company = login::company(self.method));
        let folder = t!("options.folder").into_owned();
        let input = Input::new(&self.folder)
            .id("sync-folder")
            .aria_label(folder.clone());
        let hint = match self.method {
            Method::Google => t!("options.folder_google"),
            _ => t!("options.folder_onedrive"),
        };
        vec![
            field(label.into_owned(), login, None, cx),
            field(folder, input, None, cx),
            note(hint.into_owned(), cx),
        ]
    }

    /// Methods that this program cannot use are left out, unless the user has chosen them before.
    fn methods(&self) -> Vec<Method> {
        let usable = |m: &Method| {
            !m.is_cloud() || *m == self.saved.method || oauth::is_available(&self.saved, *m)
        };
        METHODS.into_iter().filter(usable).collect()
    }

    fn render_encryption(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let labels = [
            t!("options.tls_explicit"),
            t!("options.tls_implicit"),
            t!("options.tls_off"),
        ];
        let choice = radios("sync-tls", labels.map(|l| l.into_owned()).into())
            .selected_index(ENCRYPTIONS.iter().position(|t| *t == self.tls))
            .on_change(cx.listener(|options, i: &usize, window, cx| {
                options.choose_encryption(ENCRYPTIONS[*i], window, cx);
            }));
        let mut fields = vec![field(t!("options.tls").into_owned(), choice, None, cx)];
        if self.tls == Tls::Off {
            let warning = t!("options.tls_off_warning").into_owned();
            fields.push(Alert::warning("sync-plain", warning).into_any_element());
        }
        fields
    }

    fn render_login(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let labels = [t!("options.password"), t!("options.key_file")];
        let choice = radios("sync-login", labels.map(|l| l.into_owned()).into())
            .selected_index(Some(self.with_key.into()))
            .on_change(cx.listener(|options, i: &usize, _, cx| {
                options.with_key = *i == 1;
                cx.notify();
            }));
        let mut fields = vec![field(t!("options.login").into_owned(), choice, None, cx)];
        if self.with_key {
            let button = Button::new("sync-key")
                .label(t!("options.choose_key").into_owned())
                .icon(icon("file-text"))
                .on_click(cx.listener(|options, _, window, cx| options.choose_key(window, cx)));
            if let Some(key) = &self.key {
                let key = key.display().to_string();
                fields.push(div().child(key).into_any_element());
            }
            fields.push(div().child(button).into_any_element());
        }
        fields
    }

    fn render_secret(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let with_key = self.method == Method::Sftp && self.with_key;
        let label = if with_key {
            t!("options.passphrase")
        } else {
            t!("options.password")
        };
        let input = Input::new(&self.secret)
            .id("sync-password")
            .aria_label(label.clone().into_owned())
            .mask_toggle();
        let name = self.draft(cx).map(|draft| draft.secret_name());
        let hint = if self.stored.is_some() && self.stored == name {
            t!("options.secret_stored")
        } else if with_key {
            t!("options.passphrase_hint")
        } else {
            t!("options.secret_missing")
        };
        let mut fields = vec![
            field(label.into_owned(), input, None, cx),
            note(hint.into_owned(), cx),
        ];
        let place = match self.saved.secrets {
            Place::System => return fields,
            Place::File => t!("options.place_file"),
            Place::Session => t!("options.place_session"),
        };
        let change = Button::new("sync-place")
            .label(t!("options.change").into_owned())
            .on_click(cx.listener(|options, _, window, cx| {
                window.close_sheet(cx);
                let _ = options
                    .app
                    .update(cx, |app, cx| keyring::open(app, window, cx));
            }));
        let row = h_flex()
            .w_full()
            .gap_2()
            .child(div().flex_1().child(place.into_owned()))
            .child(change);
        fields.push(row.into_any_element());
        fields
    }
}

fn set(input: &Entity<InputState>, value: String, window: &mut Window, cx: &mut App) {
    input.update(cx, |input, cx| {
        input.set_value(SharedString::from(value), window, cx);
    });
}

/// Radio buttons named after the group: `sync-tls-0` and so on.
pub fn radios(id: &'static str, labels: Vec<String>) -> RadioGroup {
    let radios = labels.into_iter().enumerate().map(|(i, label)| {
        let id = SharedString::from(format!("{id}-{i}"));
        Radio::new(id).label(label)
    });
    RadioGroup::vertical(id).children(radios)
}

impl Render for Options {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let apply = Button::new("sync-apply")
            .primary()
            .w_full()
            .label(t!("options.apply").into_owned())
            .disabled(self.changed(cx).is_none())
            .on_click(cx.listener(|options, _, window, cx| options.apply(window, cx)));
        let all = self.methods();
        let label = |method: &Method| match method {
            Method::Off => t!("options.off"),
            Method::Ftp => t!("options.ftp"),
            Method::Sftp => t!("options.sftp"),
            Method::Google => t!("options.google"),
            Method::OneDrive => t!("options.onedrive"),
        };
        let labels = all.iter().map(|m| label(m).into_owned()).collect();
        let methods = radios("sync-method", labels)
            .selected_index(all.iter().position(|m| *m == self.method))
            .on_change(cx.listener(move |options, i: &usize, window, cx| {
                options.choose_method(all[*i], window, cx);
            }));
        let fields = match self.method {
            Method::Off => Vec::new(),
            Method::Google | Method::OneDrive => self.render_cloud(cx),
            _ => self.render_fields(cx),
        };
        v_flex()
            .w_full()
            .gap_3()
            .pb_4()
            .text_sm()
            .child(apply)
            .child(methods)
            .children(fields)
    }
}
