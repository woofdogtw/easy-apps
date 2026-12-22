//! Backup, restore and CSV export: everything that uses the file dialogs of the system.

use super::{Form, Work, error_text, frame, notify_error, notify_success};
use crate::{
    ui::{app::AppView, text},
    vocab::{Error, Result, csv, files},
};
use gpui_kit::{Context, IntoElement, PathPromptOptions, Render, Window, component::button::*};
use rust_i18n::t;
use std::{
    fs,
    io::BufWriter,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Backup,
    Restore,
}

type Copies = Vec<(PathBuf, PathBuf)>;

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_default()
}

/// Waits for a file dialog of the system, then goes on in the view.
fn choose<T: 'static>(
    answer: impl Future<Output = Option<std::result::Result<Option<T>, String>>> + 'static,
    window: &mut Window,
    cx: &mut Context<AppView>,
    then: impl FnOnce(&mut AppView, T, &mut Window, &mut Context<AppView>) + 'static,
) {
    cx.spawn_in(window, async move |app, cx| {
        let answer = answer.await;
        let _ = app.update_in(cx, |app, window, cx| match answer {
            Some(Ok(Some(value))) => then(app, value, window, cx),
            Some(Err(message)) => notify_error(message, window, cx),
            _ => {}
        });
    })
    .detach();
}

fn choose_new_file(
    name: &str,
    window: &mut Window,
    cx: &mut Context<AppView>,
    then: impl FnOnce(&mut AppView, PathBuf, &mut Window, &mut Context<AppView>) + 'static,
) {
    let answer = cx.prompt_for_new_path(&home(), Some(name));
    let answer = async { Some(answer.await.ok()?.map_err(|e| e.to_string())) };
    choose(answer, window, cx, then);
}

fn choose_existing(
    directories: bool,
    window: &mut Window,
    cx: &mut Context<AppView>,
    then: impl FnOnce(&mut AppView, Vec<PathBuf>, &mut Window, &mut Context<AppView>) + 'static,
) {
    let prompt = if directories {
        t!("file.choose_folder")
    } else {
        t!("file.choose_files")
    };
    let answer = cx.prompt_for_paths(PathPromptOptions {
        files: !directories,
        directories,
        multiple: !directories,
        prompt: Some(prompt.into_owned().into()),
    });
    let answer = async { Some(answer.await.ok()?.map_err(|e| e.to_string())) };
    choose(answer, window, cx, then);
}

pub fn backup(app: &mut AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let files = app.target_files();
    if let [file] = &*files {
        let from = file.path.clone();
        choose_new_file(&file.name, window, cx, |_, to, window, cx| {
            // The dialog of the system has already asked about an existing file.
            copy(Direction::Backup, vec![(from, to)], true, window, cx);
        });
    } else if !files.is_empty() {
        choose_existing(true, window, cx, move |_, folders, window, cx| {
            let Some(folder) = folders.first() else {
                return;
            };
            let copies = files.iter().map(|f| (f.path.clone(), folder.join(&f.name)));
            copy(Direction::Backup, copies.collect(), false, window, cx);
        });
    }
}

pub fn restore(app: &mut AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let folder = app.paths.databases.clone();
    choose_existing(false, window, cx, move |app, paths, window, cx| {
        let mut copies = Vec::new();
        for from in paths {
            let name = from.file_name().unwrap_or_default().to_string_lossy();
            match files::file_name(&name) {
                // Use the case of the existing name, or there would be two files on Linux.
                Ok(name) => {
                    let mut rows = app.files.rows().iter();
                    let same = rows.find(|f| f.name.to_lowercase() == name.to_lowercase());
                    let name = same.map_or(&name, |f| &f.name);
                    copies.push((from, folder.join(name)));
                }
                Err(e) => notify_error(format!("{name}: {}", text::name_error(e)), window, cx),
            }
        }
        copy(Direction::Restore, copies, false, window, cx);
    });
}

#[derive(Default)]
struct Outcome {
    copied: Vec<PathBuf>,
    existing: Copies,
    failed: Vec<(PathBuf, Error)>,
}

fn copy_all(copies: Copies, overwrite: bool) -> Outcome {
    let mut outcome = Outcome::default();
    for (from, to) in copies {
        let folder = to.parent().map_or(Ok(()), fs::create_dir_all);
        let result = folder
            .map_err(Error::from)
            .and_then(|()| files::copy(&from, &to, overwrite));
        match result {
            Ok(()) => outcome.copied.push(to),
            Err(Error::FileExists) => outcome.existing.push((from, to)),
            Err(e) => outcome.failed.push((from, e)),
        }
    }
    outcome
}

fn copy(
    direction: Direction,
    copies: Copies,
    overwrite: bool,
    window: &mut Window,
    cx: &mut Context<AppView>,
) {
    let work = cx
        .background_executor()
        .spawn(async move { copy_all(copies, overwrite) });
    cx.spawn_in(window, async move |app, cx| {
        let outcome = work.await;
        let _ = app.update_in(cx, |app, window, cx| {
            copied(app, direction, outcome, window, cx);
        });
    })
    .detach();
}

fn copied(
    app: &mut AppView,
    direction: Direction,
    outcome: Outcome,
    window: &mut Window,
    cx: &mut Context<AppView>,
) {
    for (path, error) in &outcome.failed {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        notify_error(format!("{name}: {}", text::error(error)), window, cx);
    }
    let count = outcome.copied.len();
    if count > 0 {
        let message = match direction {
            Direction::Backup => t!("file.backed_up", count = count),
            Direction::Restore => t!("file.restored", count = count),
        };
        notify_success(message.into_owned(), window, cx);
        match direction {
            Direction::Backup => app.pick_files(false, cx),
            Direction::Restore => {
                app.reload_files(None, window, cx);
                let open = app.book.as_ref().map(|b| b.file.path.clone());
                if open.is_some_and(|open| outcome.copied.contains(&open)) {
                    app.close_book(window, cx);
                }
            }
        }
    }
    if !outcome.existing.is_empty() {
        let work = Work::new(cx);
        super::show(window, cx, |_, _| OverwriteForm {
            work,
            direction,
            copies: outcome.existing,
        });
    }
    cx.notify();
}

/// Asks before existing files are replaced.
struct OverwriteForm {
    work: Work,
    direction: Direction,
    copies: Copies,
}

impl Form for OverwriteForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("file.overwrite_title").into_owned()
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        Some((t!("button.overwrite").into_owned(), ButtonVariant::Danger))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let copies = std::mem::take(&mut self.copies);
        let direction = self.direction;
        self.work.close(window, cx);
        let _ = self.work.app.update(cx, |_, cx| {
            copy(direction, copies, true, window, cx);
        });
    }
}

impl Render for OverwriteForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let names = super::file::names(self.copies.iter().map(|(_, to)| to.as_path()), cx);
        let warning = error_text(t!("file.overwrite_warn").into_owned(), cx);
        frame(self, vec![warning, names], cx)
    }
}

/// Exports all words, regardless of the filter.
pub fn export_csv(app: &mut AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = &app.book else { return };
    let (language, words) = (book.language(), book.words.clone());
    let stem = Path::new(&book.file.name).file_stem();
    let stem = stem.unwrap_or_default().to_string_lossy();
    let name = format!("{stem}.csv");
    choose_new_file(&name, window, cx, move |_, path, window, cx| {
        let header = [
            t!("field.word"),
            t!("field.reading"),
            t!("field.class"),
            t!("field.transitivity"),
            t!("field.verb_group"),
            t!("field.meaning"),
            t!("field.forms"),
            t!("field.sentences"),
            t!("field.note"),
            t!("field.tags"),
            t!("field.created"),
            t!("field.questions"),
            t!("field.skill"),
        ];
        let header = header.map(|name| name.into_owned());
        let count = text::count(words.len());
        let job = move || -> Result<()> {
            let file = BufWriter::new(fs::File::create(&path)?);
            let name = |key: &str| text::term(language, key);
            Ok(csv::write(file, &words, &header, name)?)
        };
        let work = cx.background_executor().spawn(async move { job() });
        cx.spawn_in(window, async move |_, cx| {
            let result = work.await;
            let _ = cx.update(|window, cx| match result {
                Ok(()) => {
                    let message = t!("file.exported", count = count).into_owned();
                    notify_success(message, window, cx);
                }
                Err(e) => notify_error(text::error(&e), window, cx),
            });
        })
        .detach();
    });
}
