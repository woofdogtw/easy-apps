//! Creating, renaming, describing, saving as and deleting the files of books.

use super::{
    Counter, Form, Work, error_text, field, frame, input, note, notify_success, start, text_input,
};
use crate::{
    ui::{app::AppView, text},
    vocab::{
        Cancel, Database, Info, Language, Result, Word, db,
        files::{self, DbFile},
    },
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, Render, SharedString,
    Subscription, Window,
    component::{
        IndexPath,
        button::ButtonVariant,
        input::{InputEvent, InputState},
        select::{Select, SelectState},
    },
};
use rust_i18n::t;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

enum Mode {
    Create,
    Rename(DbFile),
    Descript(DbFile),
    SaveAs(Info, Arc<Vec<Word>>),
}

struct FileForm {
    work: Work,
    folder: PathBuf,
    mode: Mode,
    /// The names that are taken, in lower case.
    taken: Vec<String>,
    name: Entity<InputState>,
    descript: Entity<InputState>,
    /// Only for a new book.
    language: Entity<SelectState<Vec<SharedString>>>,
    _subscriptions: Vec<Subscription>,
}

pub fn create(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    open(app, Mode::Create, "", window, cx);
}

pub fn rename(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    if let Some(book) = &app.book {
        open(app, Mode::Rename(book.file.clone()), "", window, cx);
    }
}

pub fn descript(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    if let Some(book) = &app.book {
        let file = book.file.clone();
        let descript = file.info.descript.clone();
        open(app, Mode::Descript(file), &descript, window, cx);
    }
}

/// Saves everything, with the answers.
pub fn save_as(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = app.book.as_ref().filter(|b| b.is_ready()) else {
        return;
    };
    let (info, words) = (book.file.info.clone(), Arc::new(book.words.clone()));
    let descript = info.descript.clone();
    open(app, Mode::SaveAs(info, words), &descript, window, cx);
}

fn open(app: &AppView, mode: Mode, descript: &str, window: &mut Window, cx: &mut Context<AppView>) {
    let names = app.files.rows().iter().map(|f| f.name.to_lowercase());
    let taken = match &mode {
        // A file can be renamed to another case of its own name.
        Mode::Rename(file) => {
            let own = file.name.to_lowercase();
            names.filter(|n| *n != own).collect()
        }
        _ => names.collect(),
    };
    let name = match &mode {
        Mode::Rename(file) => file.name.clone(),
        _ => String::new(),
    };
    let folder = app.paths.databases.clone();
    let work = Work::new(cx);
    let descript = descript.to_owned();
    super::show(window, cx, |window, cx| {
        let name = text_input(&name, t!("file.name_hint").into_owned(), window, cx);
        let hint = t!("file.descript_hint").into_owned();
        let descript = text_input(&descript, hint, window, cx);
        let names = Language::ALL
            .map(|l| text::language_name(l).into())
            .to_vec();
        let first = Some(IndexPath::default());
        let language = cx.new(|cx| SelectState::new(names, first, window, cx));
        FileForm {
            _subscriptions: vec![cx.subscribe(&name, |_, _, _: &InputEvent, cx| cx.notify())],
            work,
            folder,
            mode,
            taken,
            name,
            descript,
            language,
        }
    });
}

impl FileForm {
    /// The name to write to, or why the input cannot be used.
    fn file_name(&self, cx: &App) -> std::result::Result<String, String> {
        let input = self.name.read(cx).value();
        let name = files::file_name(&input).map_err(text::name_error)?;
        if self.taken.contains(&name.to_lowercase()) {
            return Err(t!("error.file_exists").into_owned());
        }
        Ok(name)
    }

    fn write(
        &mut self,
        name: String,
        mut info: Info,
        words: Arc<Vec<Word>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saving = matches!(self.mode, Mode::SaveAs(..));
        let folder = self.folder.clone();
        let path = folder.join(&name);
        info.descript = self.descript.read(cx).value().trim().to_owned();
        let total = words.len();
        let job = move |cancel: &Cancel, counter: &Counter| {
            fs::create_dir_all(&folder)?;
            if files::exists(&folder, &name)? {
                return Err(crate::vocab::Error::FileExists);
            }
            let path = folder.join(&name);
            db::create(&path, &info, &words, cancel, |n| counter.set(n))?;
            Ok(name)
        };
        start(
            self,
            total,
            window,
            cx,
            job,
            move |form, name, window, cx| {
                let message = if saving {
                    t!("file.saved", name = name)
                } else {
                    t!("file.created", name = name)
                };
                // A new book is opened right away; a copy is not, like in the original.
                let select = (!saving).then_some(path);
                form.finish(message.into_owned(), select, window, cx);
            },
        );
    }

    fn finish(
        &self,
        message: String,
        select: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        notify_success(message, window, cx);
        self.work.close(window, cx);
        let _ = self.work.app.update(cx, |app, cx| {
            app.reload_files(select, window, cx);
        });
    }

    fn rename(&mut self, path: PathBuf, name: String, window: &mut Window, cx: &mut Context<Self>) {
        start(
            self,
            0,
            window,
            cx,
            move |_, _| files::rename(&path, &name).map(|to| (to, name)),
            |form, (to, name), window, cx| {
                let _ = form.work.app.update(cx, |app, _| {
                    // The content stays the same, so it does not have to be read again.
                    if let Some(book) = &mut app.book {
                        book.file.path = to;
                        book.file.name = name;
                    }
                });
                form.finish(Self::saved_text(), None, window, cx);
            },
        );
    }

    fn set_descript(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let descript = self.descript.read(cx).value().trim().to_owned();
        start(
            self,
            0,
            window,
            cx,
            move |cancel, _| Database::open(&path)?.set_descript(&descript, cancel),
            |form, (), window, cx| form.finish(Self::saved_text(), None, window, cx),
        );
    }

    fn saved_text() -> String {
        t!("file.changed").into_owned()
    }
}

impl Form for FileForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        match self.mode {
            Mode::Create => t!("file.create_title"),
            Mode::Rename(_) => t!("file.rename_title"),
            Mode::Descript(_) => t!("file.descript_title"),
            Mode::SaveAs(..) => t!("file.save_as_title"),
        }
        .into_owned()
    }

    fn ready(&self, cx: &App) -> bool {
        match &self.mode {
            Mode::Descript(_) => true,
            Mode::Rename(file) => self.file_name(cx).is_ok_and(|name| name != file.name),
            _ => self.file_name(cx).is_ok(),
        }
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let first = match self.mode {
            Mode::Descript(_) => &self.descript,
            _ => &self.name,
        };
        first.update(cx, |state, cx| state.focus(window, cx));
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.file_name(cx).unwrap_or_default();
        match &self.mode {
            Mode::Create => {
                let place = self.language.read(cx).selected_index(cx);
                let language = place.and_then(|i| Language::ALL.get(i.row));
                let Some(language) = language else { return };
                self.write(name, Info::new(*language, ""), Arc::default(), window, cx);
            }
            Mode::SaveAs(info, words) => {
                self.write(name, info.clone(), words.clone(), window, cx);
            }
            Mode::Rename(file) => self.rename(file.path.clone(), name, window, cx),
            Mode::Descript(file) => self.set_descript(file.path.clone(), window, cx),
        }
    }
}

impl Render for FileForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut fields = Vec::<AnyElement>::new();
        if !matches!(self.mode, Mode::Descript(_)) {
            let label = t!("file.name").into_owned();
            let empty = self.name.read(cx).value().trim().is_empty();
            let error = self.file_name(cx).err();
            let error = error.filter(|_| !empty && !self.work.is_running());
            let control = input("file-name", label.clone(), &self.name, &self.work);
            fields.push(field(label, control, error, cx));
        }
        if !matches!(self.mode, Mode::Rename(_)) {
            let label = t!("file.descript").into_owned();
            let control = input("file-descript", label.clone(), &self.descript, &self.work);
            fields.push(field(label, control, None, cx));
        }
        if matches!(self.mode, Mode::Create) {
            let label = t!("file.language").into_owned();
            let control = Select::new(&self.language)
                .id("file-language")
                .accessibility_label(label.clone())
                .disabled(self.work.is_running());
            fields.push(field(label, control, None, cx));
            fields.push(note(t!("file.language_note").into_owned(), cx));
        }
        frame(self, fields, cx)
    }
}

struct DeleteForm {
    work: Work,
    files: Vec<DbFile>,
}

pub fn delete(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let files = app.target_files();
    if files.is_empty() {
        return;
    }
    let work = Work::new(cx);
    super::show(window, cx, |_, _| DeleteForm { work, files });
}

/// Deletes as many files as possible. The first error is reported at the end.
fn delete_all(paths: &[PathBuf]) -> Result<usize> {
    let mut error = None;
    for path in paths {
        if let Err(e) = files::delete(path) {
            error.get_or_insert(e);
        }
    }
    error.map_or(Ok(paths.len()), Err)
}

impl Form for DeleteForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("file.delete_title").into_owned()
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        Some((t!("button.delete").into_owned(), ButtonVariant::Danger))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths: Vec<_> = self.files.iter().map(|f| f.path.clone()).collect();
        // Stop reading the file first: Windows does not delete files that are in use.
        let _ = self.work.app.update(cx, |app, cx| {
            let open = app.book.as_ref().map(|b| b.file.path.clone());
            if open.is_some_and(|open| paths.contains(&open)) {
                // The focus stays in the dialog, so this does not use `close_book`.
                app.book = None;
            }
            app.pick_files(false, cx);
        });
        let job = move |_: &Cancel, _: &Counter| delete_all(&paths);
        start(self, 0, window, cx, job, |form, count, window, cx| {
            let message = t!("file.deleted", count = count).into_owned();
            notify_success(message, window, cx);
            form.work.close(window, cx);
            form.reload(window, cx);
        });
    }
}

impl DeleteForm {
    fn reload(&self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = self.work.app.update(cx, |app, cx| {
            app.reload_files(None, window, cx);
        });
    }
}

impl Render for DeleteForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut fields = vec![error_text(t!("file.delete_warn").into_owned(), cx)];
        fields.push(names(self.files.iter().map(|f| f.path.as_path()), cx));
        frame(self, fields, cx)
    }
}

/// File names, at most ten of them.
pub fn names<'a>(paths: impl Iterator<Item = &'a Path>, cx: &App) -> AnyElement {
    let mut names: Vec<_> = paths
        .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
        .collect();
    if names.len() > 10 {
        let rest = names.split_off(9).len();
        names.push(t!("file.more", count = rest).into_owned());
    }
    note(names.join("\n"), cx)
}
