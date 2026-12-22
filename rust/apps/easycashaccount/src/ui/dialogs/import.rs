//! Importing the content of another database of the list.

use super::{Counter, Form, Work, error_text, field, frame, note, notify_success, start};
use crate::{
    ledger::{Access, Cancel, Database, Transaction, db::Inserted, files::DbFile},
    ui::{app::AppView, text},
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Window,
    component::{
        button::ButtonVariant,
        select::{Select, SelectState},
    },
    div,
};
use rust_i18n::t;
use std::{path::PathBuf, sync::Arc};

/// What has been read from the other database and waits for the confirmation.
struct Plan {
    from: String,
    content: Arc<(Vec<String>, Vec<Transaction>)>,
    preview: Inserted,
}

impl Plan {
    fn is_empty(&self) -> bool {
        self.preview == Inserted::default()
    }
}

struct ImportForm {
    work: Work,
    path: PathBuf,
    /// The name of the open database.
    to: String,
    sources: Vec<DbFile>,
    source: Entity<SelectState<Vec<SharedString>>>,
    plan: Option<Plan>,
}

fn name(file: &DbFile) -> String {
    format!("{} ({})", text::descript(&file.info.descript), file.name)
}

pub fn open(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = &app.book else { return };
    let path = book.file.path.clone();
    let to = name(&book.file);
    let usable = |f: &&DbFile| f.path != path && f.info.access() != Access::TooNew;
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
            plan: None,
        }
    });
}

impl ImportForm {
    fn selected(&self, cx: &App) -> Option<&DbFile> {
        self.sources
            .get(self.source.read(cx).selected_index(cx)?.row)
    }

    /// Reads the other database and counts what is new in it.
    fn prepare(&mut self, source: &DbFile, window: &mut Window, cx: &mut Context<Self>) {
        let (from, from_name) = (source.path.clone(), name(source));
        let to = self.path.clone();
        let job = move |cancel: &Cancel, _: &Counter| {
            let source = Database::open(&from)?;
            let types = source.types()?;
            let transactions = source.transactions(cancel, |_| {})?;
            let preview = Database::open(&to)?.preview_import(&types, &transactions, cancel)?;
            Ok(Plan {
                from: from_name,
                content: Arc::new((types, transactions)),
                preview,
            })
        };
        start(self, 0, window, cx, job, |form, plan, window, cx| {
            form.plan = Some(plan);
            form.work.take_focus(window, cx);
        });
    }

    fn import(
        &mut self,
        content: Arc<(Vec<String>, Vec<Transaction>)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = self.path.clone();
        let total = content.1.len();
        let job = move |cancel: &Cancel, _: &Counter| {
            let (types, transactions) = &*content;
            Database::open(&to)?.import(types, transactions, cancel, |_| {})
        };
        start(
            self,
            0,
            window,
            cx,
            job,
            move |form, inserted, window, cx| {
                let added = inserted.transactions;
                let message = t!(
                    "import.done",
                    added = text::count(added),
                    skipped = text::count(total - added)
                );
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
            self.import(plan.content.clone(), window, cx);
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
                let Inserted {
                    types,
                    transactions,
                } = plan.preview;
                let skipped = plan.content.1.len() - transactions;
                let question = t!("import.confirm", from = plan.from, to = self.to);
                let preview = t!(
                    "import.preview",
                    added = text::count(transactions),
                    types = text::count(types),
                    skipped = text::count(skipped)
                );
                vec![
                    div().child(question.into_owned()).into_any_element(),
                    div().child(preview.into_owned()).into_any_element(),
                    note(t!("import.no_undo").into_owned(), cx),
                ]
            }
            None => {
                let select = Select::new(&self.source).disabled(self.work.is_running());
                vec![field(t!("import.choose").into_owned(), select, None, cx)]
            }
        };
        frame(self, content, cx)
    }
}
