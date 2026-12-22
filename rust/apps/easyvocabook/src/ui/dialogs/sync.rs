//! Synchronizing the open book. Progress, questions and errors share one dialog.

use super::{Form, Work, details, field, login, note, options};
use crate::{
    settings::Paths,
    sync::{
        self, Answer, Config, Error, Identity, Message, Outcome, Question, Stamp, Step, Task,
        secret::Secrets,
    },
    ui::{app::AppView, book::WEBSITE, format::FORMAT, text},
    vocab::{
        files::DbFile,
        merge::{Merged, Side},
    },
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Window,
    component::{
        ActiveTheme as _, Disableable as _, WindowExt as _,
        alert::Alert,
        button::{Button, ButtonVariant, ButtonVariants as _},
        h_flex,
        input::{Input, InputState},
        notification::Notification,
        progress::Progress,
        v_flex,
    },
    div,
};
use rust_i18n::t;

enum Phase {
    /// Asks for the password, and tells what was wrong with the last one.
    Secret(Option<String>),
    Running(Step),
    Trust(Identity),
    Ask(Question),
    Done(Outcome),
    Failed {
        message: String,
        remedy: Remedy,
    },
    NotSetUp,
}

/// What may help after an error, besides trying again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Remedy {
    None,
    Settings,
    Login,
}

/// What the buttons do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Choice {
    UseSecret,
    Cancel,
    Stop,
    Continue,
    Answer(Answer),
    Download,
    Options,
    Login,
    Retry,
    Close,
}

struct SyncForm {
    work: Work,
    file: DbFile,
    paths: Paths,
    config: Config,
    secrets: Secrets,
    input: Entity<InputState>,
    /// The password was entered here, or there is none. Then it is asked for when it is wrong.
    ask_again: bool,
    phase: Phase,
    /// Asks whether to cancel. Meanwhile nothing new is started.
    confirming: bool,
    sync: Option<sync::Sync>,
}

pub fn open(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = &app.book else { return };
    let file = book.file.clone();
    let (paths, config, secrets) = (
        app.paths.clone(),
        app.settings.sync.clone(),
        app.secrets.clone(),
    );
    let work = Work::new(cx);
    super::show(window, cx, |window, cx| {
        let mut form = SyncForm {
            work,
            file,
            paths,
            secrets,
            input: cx.new(|cx| InputState::new(window, cx).masked(true)),
            ask_again: false,
            phase: Phase::NotSetUp,
            confirming: false,
            sync: None,
            config,
        };
        if form.config.is_complete() {
            form.begin(window, cx);
        }
        form
    });
}

impl SyncForm {
    /// Looks up the password first, which may have to wait until the user unlocks the keyring.
    fn begin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = Phase::Running(Step::Connect);
        let (secrets, place) = (self.secrets.clone(), self.config.secrets);
        let name = self.config.secret_name();
        let secret = cx
            .background_executor()
            .spawn(async move { secrets.load(place, &name) });
        cx.spawn_in(window, async move |form, cx| {
            let secret = secret.await;
            let _ = form.update_in(cx, |form, window, cx| {
                form.ask_again = secret.is_none();
                match secret {
                    None if form.config.method.is_cloud() => form.log_in(window, cx),
                    None if form.config.needs_secret() => form.ask_secret(None, window, cx),
                    secret => form.start(secret.unwrap_or_default(), window, cx),
                }
            });
        })
        .detach();
    }

    /// Starts again after the login.
    fn log_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        let method = self.config.method;
        let _ = self.work.app.update(cx, |app, cx| {
            login::open(app, method, |app, w, cx| open(app, w, cx), window, cx);
        });
    }

    /// Microsoft replaces its tokens. The old one is valid for some time, so it is no problem if
    /// this fails.
    fn keep_secret(&self, secret: String, cx: &mut Context<Self>) {
        let (secrets, place) = (self.secrets.clone(), self.config.secrets);
        let name = self.config.secret_name();
        let saving = async move {
            let _ = secrets.save(place, &name, &secret);
        };
        cx.background_executor().spawn(saving).detach();
    }

    fn ask_secret(&mut self, problem: Option<String>, w: &mut Window, cx: &mut Context<Self>) {
        self.phase = Phase::Secret(problem);
        self.confirming = false;
        self.input.update(cx, |input, cx| {
            input.set_value("", w, cx);
            input.focus(w, cx);
        });
        cx.notify();
    }

    fn start(&mut self, secret: String, window: &mut Window, cx: &mut Context<Self>) {
        let (sync, mut messages) = sync::start(Task {
            file: self.file.path.clone(),
            name: self.file.name.clone(),
            config: self.config.clone(),
            secret,
            format: FORMAT,
            state: self.paths.sync_state.clone(),
            backups: self.paths.backups.clone(),
            temp: self.paths.temp.clone(),
        });
        if self.confirming {
            sync.pause();
        }
        self.sync = Some(sync);
        self.phase = Phase::Running(Step::Connect);
        self.work.take_focus(window, cx);
        cx.spawn_in(window, async move |form, cx| {
            while let Some(message) = messages.recv().await {
                let receive = |form: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                    form.receive(message, window, cx);
                };
                if form.update_in(cx, receive).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn receive(&mut self, message: Message, window: &mut Window, cx: &mut Context<Self>) {
        match message {
            Message::Step(step) => self.phase = Phase::Running(step),
            Message::Trust(identity) => self.phase = Phase::Trust(identity),
            Message::Ask(question) => self.phase = Phase::Ask(question),
            Message::Secret(secret) => self.keep_secret(secret, cx),
            Message::Done(result) => {
                self.sync = None;
                self.confirming = false;
                match result {
                    Ok(outcome) => self.finish(outcome, window, cx),
                    Err(e) => self.fail(&e, window, cx),
                }
            }
        }
        cx.notify();
    }

    fn finish(&mut self, outcome: Outcome, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = Phase::Done(outcome);
        let has_changed = match outcome {
            Outcome::Replaced => true,
            Outcome::Merged { merged, .. } => !merged.same_as_local,
            Outcome::Same | Outcome::Created => false,
        };
        if has_changed {
            let path = self.file.path.clone();
            let _ = self.work.app.update(cx, |app, cx| {
                app.file_replaced(&path, window, cx);
            });
            // The new list has taken it.
            self.work.take_focus(window, cx);
        }
    }

    fn fail(&mut self, error: &Error, window: &mut Window, cx: &mut Context<Self>) {
        let message = text::sync_error(error);
        if matches!(error, Error::Login | Error::Passphrase) {
            self.secrets.forget(&self.config.secret_name());
            if self.ask_again {
                return self.ask_secret(Some(message), window, cx);
            }
        }
        let remedy = match error {
            Error::LoggedOut => Remedy::Login,
            e if e.is_about_settings() => Remedy::Settings,
            _ => Remedy::None,
        };
        self.phase = Phase::Failed { message, remedy };
    }

    /// What the buttons are, from left to right. The last one is for the Enter key.
    fn choices(&self) -> Vec<Choice> {
        if self.confirming {
            return vec![Choice::Continue, Choice::Stop];
        }
        let no = Choice::Answer(Answer::No);
        let yes = Choice::Answer(Answer::Yes);
        match &self.phase {
            Phase::Secret(_) => vec![Choice::Close, Choice::UseSecret],
            Phase::Running(_) => vec![Choice::Cancel],
            Phase::Trust(_) => vec![yes, no],
            Phase::Ask(Question::Conflict { .. }) => vec![no, yes],
            Phase::Ask(Question::Restored { .. }) => vec![
                Choice::Answer(Answer::KeepLocal),
                Choice::Answer(Answer::KeepRemote),
                no,
            ],
            Phase::Ask(Question::NewerFormat { .. }) => vec![no, yes, Choice::Download],
            Phase::Done(_) => vec![Choice::Close],
            Phase::Failed { remedy, .. } => match remedy {
                Remedy::Settings => vec![Choice::Options, Choice::Retry, Choice::Close],
                Remedy::Login => vec![Choice::Close, Choice::Login],
                Remedy::None => vec![Choice::Retry, Choice::Close],
            },
            Phase::NotSetUp => vec![Choice::Close, Choice::Options],
        }
    }

    fn choose(&mut self, choice: Choice, window: &mut Window, cx: &mut Context<Self>) {
        match choice {
            Choice::UseSecret => {
                let secret = self.input.read(cx).value().to_string();
                if secret.is_empty() {
                    return;
                }
                self.ask_again = true;
                self.secrets.remember(&self.config.secret_name(), &secret);
                self.start(secret, window, cx);
            }
            Choice::Cancel => {
                // It is too late while files are being replaced.
                self.confirming = self.sync.as_ref().is_none_or(sync::Sync::pause);
            }
            Choice::Continue => {
                self.confirming = false;
                if let Some(sync) = &self.sync {
                    sync.resume();
                }
            }
            Choice::Stop => {
                self.close(window, cx);
                let message = t!("sync.cancelled").into_owned();
                window.push_notification(Notification::info(message), cx);
            }
            Choice::Answer(answer) => {
                if let Some(sync) = &self.sync {
                    sync.answer(answer);
                }
                let step = match self.phase {
                    Phase::Trust(_) => Step::Connect,
                    _ => Step::Compare,
                };
                self.phase = Phase::Running(step);
            }
            Choice::Download => {
                cx.open_url(WEBSITE);
                self.close(window, cx);
            }
            Choice::Options => {
                self.close(window, cx);
                let _ = self
                    .work
                    .app
                    .update(cx, |app, cx| options::open(app, window, cx));
            }
            Choice::Login => self.log_in(window, cx),
            Choice::Retry => self.begin(window, cx),
            Choice::Close => self.close(window, cx),
        }
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sync = None;
        self.work.close(window, cx);
    }

    fn label(&self, choice: Choice) -> String {
        let uploads = |local: &Stamp, remote: &Stamp| local.words_modify > remote.words_modify;
        match (choice, &self.phase) {
            (Choice::Answer(Answer::Yes), Phase::Trust(identity)) => {
                if identity.previous.is_some() {
                    t!("sync.trust_new")
                } else {
                    t!("sync.trust")
                }
            }
            (Choice::Answer(Answer::No), Phase::Trust(_)) | (Choice::Stop, _) => t!("sync.stop"),
            (Choice::Answer(Answer::Yes), Phase::Ask(Question::Conflict { local, remote })) => {
                if uploads(local, remote) {
                    t!("sync.overwrite_remote")
                } else {
                    t!("sync.overwrite_local")
                }
            }
            (Choice::Answer(Answer::Yes) | Choice::Continue, _) => t!("sync.continue"),
            (Choice::Answer(Answer::KeepLocal), _) => t!("sync.keep_local"),
            (Choice::Answer(Answer::KeepRemote), _) => t!("sync.keep_remote"),
            (Choice::Answer(Answer::No) | Choice::Cancel, _)
            | (Choice::Close, Phase::Secret(_) | Phase::NotSetUp) => t!("button.cancel"),
            (Choice::UseSecret, _) => t!("button.ok"),
            (Choice::Download, _) => t!("sync.update_first"),
            (Choice::Options, _) => t!("app.sync_options"),
            (Choice::Login, _) => t!("options.log_in"),
            (Choice::Retry, _) => t!("book.retry"),
            (Choice::Close, _) => t!("button.close"),
        }
        .into_owned()
    }

    fn fields(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.confirming {
            let text = t!("sync.confirm_cancel").into_owned();
            return vec![div().child(text).into_any_element()];
        }
        match &self.phase {
            Phase::Secret(problem) => self.render_secret(problem.clone(), cx),
            Phase::Running(step) => render_progress(*step),
            Phase::Trust(identity) => render_identity(identity, cx),
            Phase::Ask(question) => self.render_question(question, cx),
            Phase::Done(outcome) => {
                let text = match outcome {
                    Outcome::Same => t!("sync.same"),
                    Outcome::Created => t!("sync.created"),
                    Outcome::Replaced => t!("sync.replaced"),
                    Outcome::Merged { words, merged } => {
                        return render_merged(*words, merged, cx);
                    }
                };
                vec![Alert::success("sync-done", text.into_owned()).into_any_element()]
            }
            Phase::Failed { message, .. } => {
                vec![Alert::error("sync-error", message.clone()).into_any_element()]
            }
            Phase::NotSetUp => {
                let text = t!("sync.not_set_up").into_owned();
                vec![div().child(text).into_any_element()]
            }
        }
    }

    fn render_secret(&self, problem: Option<String>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let label = if self.config.needs_secret() {
            t!("options.password")
        } else {
            t!("options.passphrase")
        };
        let input = Input::new(&self.input)
            .id("sync-secret")
            .aria_label(label.clone().into_owned())
            .mask_toggle();
        vec![
            note(self.config.server(), cx),
            field(label.into_owned(), input, problem, cx),
        ]
    }

    fn render_question(&self, question: &Question, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let name = &self.file.name;
        let (text, stamps) = match question {
            Question::Conflict { local, remote } => {
                let text = if local.words_modify > remote.words_modify {
                    t!("sync.conflict_local", name = name)
                } else {
                    t!("sync.conflict_remote", name = name)
                };
                (text, (local, remote))
            }
            Question::Restored { local, remote } => {
                let text = if is_emptied(local, remote) {
                    t!("sync.emptied", name = name)
                } else {
                    t!("sync.restored", name = name)
                };
                (text, (local, remote))
            }
            Question::NewerFormat {
                remote,
                local_changed,
            } => {
                let text = t!(
                    "sync.newer_format",
                    name = name,
                    version = remote.version,
                    supported = FORMAT.version
                );
                let mut warning = t!("sync.newer_format_warning").into_owned();
                if *local_changed {
                    warning.push_str(&t!("sync.newer_format_changes"));
                }
                return vec![
                    div().child(text.into_owned()).into_any_element(),
                    Alert::warning("sync-warning", warning).into_any_element(),
                ];
            }
        };
        vec![
            div().child(text.into_owned()).into_any_element(),
            compare(stamps.0, stamps.1, cx),
            note(t!("sync.backup_note").into_owned(), cx),
        ]
    }
}

/// The local file is newer, so the question is asked because it has no entries.
fn is_emptied(local: &Stamp, remote: &Stamp) -> bool {
    local.words_modify > remote.words_modify
}

/// The words and the answers are not treated the same way, so each has its own line.
fn render_merged(words: Option<Side>, merged: &Merged, cx: &App) -> Vec<AnyElement> {
    let words = match words {
        None => t!("sync.nothing_new"),
        Some(Side::Local) => t!("sync.words_uploaded"),
        Some(Side::Remote) => t!("sync.words_downloaded"),
    };
    let practice = match (merged.from_local, merged.from_remote) {
        (0, 0) => t!("sync.nothing_new"),
        (local, remote) => {
            let (local, remote) = (text::count(local), text::count(remote));
            t!("sync.practice_merged", local = local, remote = remote)
        }
    };
    let line = |name: String, text: String| (name, div().child(text).into_any_element());
    let lines = vec![
        line(t!("sync.words").into_owned(), words.into_owned()),
        line(t!("sync.practice").into_owned(), practice.into_owned()),
    ];
    vec![
        Alert::success("sync-done", t!("sync.done").into_owned()).into_any_element(),
        details(lines, cx),
    ]
}

fn render_progress(step: Step) -> Vec<AnyElement> {
    let text = match step {
        Step::Connect => t!("sync.connecting"),
        Step::Compare => t!("sync.comparing"),
        Step::Upload => t!("sync.uploading"),
        Step::Verify => t!("sync.verifying"),
        Step::Replace => t!("sync.replacing"),
    };
    vec![
        Progress::new("sync-progress")
            .value(step.percent().into())
            .into_any_element(),
        div().child(text.into_owned()).into_any_element(),
    ]
}

fn render_identity(identity: &Identity, cx: &mut Context<SyncForm>) -> Vec<AnyElement> {
    let code = |text: &str| {
        let font = cx.theme().mono_font_family.clone();
        // Colons are no place to break a line, so add some that cannot be seen.
        let text = text.replace(':', ":\u{200b}");
        div().font_family(font).child(text).into_any_element()
    };
    let mut lines = vec![(t!("sync.server").into_owned(), code(&identity.server))];
    let alert = if let Some(previous) = &identity.previous {
        lines.push((t!("sync.fingerprint_old").into_owned(), code(previous)));
        let new = code(&identity.fingerprint);
        lines.push((t!("sync.fingerprint_new").into_owned(), new));
        Alert::error("sync-warning", t!("sync.identity_changed").into_owned())
    } else {
        let text = code(&identity.fingerprint);
        lines.push((t!("sync.fingerprint").into_owned(), text));
        Alert::warning("sync-warning", t!("sync.identity_unknown").into_owned())
    };
    vec![alert.into_any_element(), details(lines, cx)]
}

/// A table with the two versions.
fn compare(local: &Stamp, remote: &Stamp, cx: &mut Context<SyncForm>) -> AnyElement {
    let row = |name: String, time: String, count: String| {
        h_flex()
            .w_full()
            .gap_3()
            .child(div().flex_1().child(name))
            .child(div().flex_1().child(time))
            .child(div().flex_1().text_right().child(count))
    };
    let side = |name: String, stamp: &Stamp| {
        let count = stamp.count.map_or("-".into(), |n| text::count(n as usize));
        row(name, text::time(stamp.words_modify), count)
    };
    let header = row(
        String::new(),
        t!("sync.last_modify").into_owned(),
        t!("sync.count").into_owned(),
    );
    v_flex()
        .w_full()
        .gap_1()
        .child(header.text_color(cx.theme().muted_foreground))
        .child(side(t!("sync.local").into_owned(), local))
        .child(side(t!("sync.remote").into_owned(), remote))
        .into_any_element()
}

impl Form for SyncForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        match &self.phase {
            _ if self.confirming => t!("sync.title"),
            Phase::Trust(identity) if identity.previous.is_some() => t!("sync.title_changed"),
            Phase::Trust(_) => t!("sync.title_unknown"),
            Phase::Ask(Question::Conflict { .. }) => t!("sync.title_conflict"),
            Phase::Ask(Question::Restored { local, remote }) if is_emptied(local, remote) => {
                t!("sync.title_emptied")
            }
            Phase::Ask(Question::Restored { .. }) => t!("sync.title_restored"),
            Phase::Ask(Question::NewerFormat { .. }) => t!("sync.title_newer_format"),
            _ => t!("sync.title"),
        }
        .into_owned()
    }

    /// Enter.
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.choices().last() {
            // Enter must not stop anything that the user is only watching.
            None | Some(Choice::Cancel) => {}
            Some(choice) => self.choose(*choice, window, cx),
        }
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Secret(_) => self.input.update(cx, |input, cx| input.focus(window, cx)),
            _ => self.work.take_focus(window, cx),
        }
    }

    /// Escape. Closes the dialog only when nothing is going on.
    fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let choices = self.choices();
        let way_out = [Choice::Continue, Choice::Cancel, Choice::Answer(Answer::No)];
        let choice = way_out.into_iter().find(|c| choices.contains(c));
        if let Some(choice) = choice {
            self.choose(choice, window, cx);
        }
        choice.is_some()
    }
}

impl Render for SyncForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = self.fields(cx);
        let choices = self.choices();
        let last = choices.len() - 1;
        let replacing = matches!(self.phase, Phase::Running(Step::Replace));
        let buttons = choices.into_iter().enumerate().map(|(i, choice)| {
            let variant = match choice {
                Choice::Stop => ButtonVariant::Danger,
                _ if i == last && choice != Choice::Cancel => ButtonVariant::Primary,
                _ => ButtonVariant::default(),
            };
            Button::new(("sync-button", i))
                .label(self.label(choice))
                .with_variant(variant)
                .disabled(choice == Choice::Cancel && replacing)
                .on_click(cx.listener(move |form, _, window, cx| form.choose(choice, window, cx)))
        });
        let buttons: Vec<_> = buttons.collect();
        v_flex()
            .track_focus(&self.work.focus)
            .w_full()
            .gap_3()
            .text_sm()
            .children(fields)
            .child(
                h_flex()
                    .w_full()
                    .pt_1()
                    .gap_2()
                    .flex_wrap()
                    .justify_end()
                    .children(buttons),
            )
    }
}
