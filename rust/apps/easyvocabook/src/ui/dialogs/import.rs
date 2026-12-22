//! Importing the content of another book of the list.

use super::{Counter, Form, Work, error_text, field, frame, note, notify_success, start};
use crate::{
    ui::{app::AppView, text},
    vocab::{Access, Cancel, Database, Language, Word, db::Imported, files::DbFile},
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Window,
    component::{
        Disableable as _,
        button::ButtonVariant,
        checkbox::Checkbox,
        select::{Select, SelectState},
    },
    div,
};
use rust_i18n::t;
use std::{path::PathBuf, sync::Arc};

/// What has been read from the other book and waits for the confirmation.
struct Plan {
    from: String,
    words: Arc<Vec<Word>>,
    preview: Imported,
}

impl Plan {
    fn is_empty(&self) -> bool {
        self.preview.added == 0 && self.preview.tagged == 0
    }
}

struct ImportForm {
    work: Work,
    path: PathBuf,
    /// The name of the open book.
    to: String,
    sources: Vec<DbFile>,
    source: Entity<SelectState<Vec<SharedString>>>,
    language: Language,
    /// Also takes the answers of the words that are added.
    with_log: bool,
    plan: Option<Plan>,
}

fn name(file: &DbFile) -> String {
    format!("{} ({})", text::descript(&file.info.descript), file.name)
}

pub fn open(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = &app.book else { return };
    let path = book.file.path.clone();
    let to = name(&book.file);
    let language = book.language();
    let usable = |f: &&DbFile| {
        f.path != path && f.info.access() != Access::TooNew && f.info.language == language
    };
    let sources: Vec<_> = app.files.rows().iter().filter(usable).cloned().collect();
    let names = sources.iter().map(|f| name(f).into()).collect::<Vec<_>>();
    let work = Work::new(cx);
    super::show(window, cx, |window, cx| {
        let source = cx.new(|cx| SelectState::new(names, None, window, cx));
        cx.observe(&source, |_, _, cx| cx.notify()).detach();
        ImportForm {
            work,
            path,
            to,
            sources,
            source,
            language,
            with_log: true,
            plan: None,
        }
    });
}

fn counts(imported: Imported) -> String {
    let count = text::count;
    let mut text = t!("import.added", count = count(imported.added)).into_owned();
    if imported.skipped > 0 {
        text += &t!("import.skipped", count = count(imported.skipped));
    }
    if imported.tagged > 0 {
        text += &t!("import.tagged", count = count(imported.tagged));
    }
    text
}

impl ImportForm {
    fn selected(&self, cx: &App) -> Option<&DbFile> {
        self.sources
            .get(self.source.read(cx).selected_index(cx)?.row)
    }

    /// Reads the other book and counts what is new in it.
    fn prepare(&mut self, source: &DbFile, window: &mut Window, cx: &mut Context<Self>) {
        let (from, from_name) = (source.path.clone(), name(source));
        let to = self.path.clone();
        let job = move |cancel: &Cancel, _: &Counter| {
            let source = Database::open(&from)?;
            let words = source.words(cancel, |_| {})?;
            let preview = Database::open(&to)?.preview_import(&words, cancel)?;
            Ok(Plan {
                from: from_name,
                words: Arc::new(words),
                preview,
            })
        };
        start(self, 0, window, cx, job, |form, plan, window, cx| {
            form.plan = Some(plan);
            form.work.take_focus(window, cx);
        });
    }

    fn import(&mut self, words: Arc<Vec<Word>>, window: &mut Window, cx: &mut Context<Self>) {
        let (to, language, with_log) = (self.path.clone(), self.language, self.with_log);
        let total = words.len();
        let job = move |cancel: &Cancel, counter: &Counter| {
            let mut to = Database::open(&to)?;
            to.import(language, &words, with_log, cancel, |n| counter.set(n))
        };
        start(
            self,
            total,
            window,
            cx,
            job,
            move |form, imported, window, cx| {
                let message = t!("import.done", counts = counts(imported));
                notify_success(message.into_owned(), window, cx);
                form.work.close(window, cx);
                let _ = form.work.app.update(cx, |app, cx| {
                    let open = app.book.as_ref().map(|b| &b.file.path);
                    if open == Some(&form.path) {
                        app.reload_book(window, cx);
                    }
                });
            },
        );
    }
}

impl Form for ImportForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("import.title").into_owned()
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        let label = t!("command.import").into_owned();
        (!self.sources.is_empty()).then_some((label, ButtonVariant::Primary))
    }

    fn ready(&self, cx: &App) -> bool {
        match &self.plan {
            Some(plan) => !plan.is_empty(),
            None => self.selected(cx).is_some(),
        }
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sources.is_empty() {
            self.work.take_focus(window, cx);
        } else {
            self.source.update(cx, |s, cx| s.focus(window, cx));
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(plan) = &self.plan {
            self.import(plan.words.clone(), window, cx);
        } else if let Some(source) = self.selected(cx).cloned() {
            self.prepare(&source, window, cx);
        }
    }

    fn step_back(&mut self, _: &mut Window, cx: &mut Context<Self>) -> bool {
        cx.notify();
        self.plan.take().is_some()
    }
}

impl Render for ImportForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.plan {
            _ if self.sources.is_empty() => {
                vec![note(t!("import.no_files").into_owned(), cx)]
            }
            Some(plan) if plan.is_empty() => {
                let message = t!("import.nothing", from = plan.from);
                vec![error_text(message.into_owned(), cx)]
            }
            Some(plan) => {
                let question = t!("import.confirm", from = plan.from, to = self.to);
                let preview = counts(plan.preview);
                vec![
                    div().child(question.into_owned()).into_any_element(),
                    div().child(preview).into_any_element(),
                    note(t!("import.no_undo").into_owned(), cx),
                ]
            }
            None => {
                let select = Select::new(&self.source).disabled(self.work.is_running());
                let with_log = Checkbox::new("with-log")
                    .label(t!("import.with_log").into_owned())
                    .checked(self.with_log)
                    .disabled(self.work.is_running())
                    .on_click(cx.listener(|form, on: &bool, _, cx| {
                        form.with_log = *on;
                        cx.notify();
                    }));
                let sources = match self.language {
                    Language::Other => t!("import.note_other").into_owned(),
                    l => t!("import.note", language = text::language_name(l)).into_owned(),
                };
                vec![
                    field(t!("import.choose").into_owned(), select, None, cx),
                    with_log.into_any_element(),
                    note(format!("{sources}{}", t!("import.note_same")), cx),
                ]
            }
        };
        frame(self, content, cx)
    }
}
