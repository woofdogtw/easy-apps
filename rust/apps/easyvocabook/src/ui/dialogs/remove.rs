//! Asking before a word or all answers are deleted.

use super::{Form, Work, error_text, frame, notify_success, scrolled, start};
use crate::{
    ui::{app::AppView, card},
    vocab::{Database, Language, Word},
};
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, ScrollHandle, Styled as _, Window,
    component::{button::ButtonVariant, v_flex},
    div,
};
use rust_i18n::t;
use std::path::PathBuf;

struct WordForm {
    work: Work,
    path: PathBuf,
    language: Language,
    word: Word,
    scroll: ScrollHandle,
}

/// Deletes the selected word.
pub fn word(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let selected = app.list_page().and_then(|p| p.selected());
    let found = app
        .book
        .as_ref()
        .and_then(|b| Some((b, b.word(selected?)?)));
    let Some((book, word)) = found else { return };
    let form = WordForm {
        work: Work::new(cx),
        path: book.file.path.clone(),
        language: book.language(),
        word: word.clone(),
        scroll: ScrollHandle::new(),
    };
    super::show(window, cx, |_, _| form);
}

impl Form for WordForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("word.delete_title").into_owned()
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        Some((t!("button.delete").into_owned(), ButtonVariant::Danger))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (path, id) = (self.path.clone(), self.word.id);
        let job = move |cancel: &_, _: &_| Database::open(&path)?.delete(id, cancel);
        start(self, 0, window, cx, job, |form, (), window, cx| {
            let message = t!("word.deleted", word = form.word.entry.word);
            notify_success(message.into_owned(), window, cx);
            let id = form.word.id;
            let _ = form.work.app.update(cx, |app, cx| {
                let content = app.list_page().map(|p| &p.content);
                let other = |down| {
                    let next = content.and_then(|c| c.neighbor(Some(id), down));
                    next.filter(|next| *next != id)
                };
                let next = other(true).or_else(|| other(false));
                app.changed(&form.path, window, cx, |book| book.remove(id));
                if let Some(next) = next {
                    app.reveal_word(next, window, cx);
                }
            });
            form.work.close(window, cx);
        });
    }
}

impl Render for WordForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tags = self.word.entry.tags.iter();
        let tags = tags.map(|t| card::tag(t, cx)).collect();
        let parts = card::card(&self.word, &[], self.language, tags, cx);
        let content = v_flex().gap_3().children(parts);
        let warning = error_text(t!("word.delete_warn").into_owned(), cx);
        let content = scrolled(content, &self.scroll, window);
        frame(self, vec![warning, content], cx)
    }
}

struct PracticeForm {
    work: Work,
    path: PathBuf,
}

/// Deletes the answers of the whole book.
pub fn practice(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = &app.book else { return };
    let (work, path) = (Work::new(cx), book.file.path.clone());
    super::show(window, cx, |_, _| PracticeForm { work, path });
}

impl Form for PracticeForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("clear.title").into_owned()
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        Some((t!("button.clear").into_owned(), ButtonVariant::Danger))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.path.clone();
        let job = move |cancel: &_, _: &_| Database::open(&path)?.clear_practice(cancel);
        start(self, 0, window, cx, job, |form, (), window, cx| {
            notify_success(t!("clear.done").into_owned(), window, cx);
            let _ = form.work.app.update(cx, |app, cx| {
                app.changed(&form.path, window, cx, |book| book.clear_logs());
            });
            form.work.close(window, cx);
        });
    }
}

impl Render for PracticeForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let warning = error_text(t!("clear.warn").into_owned(), cx);
        let text = div().child(t!("clear.text").into_owned());
        frame(self, vec![warning, text.into_any_element()], cx)
    }
}
