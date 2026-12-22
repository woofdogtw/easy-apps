//! Which kinds of questions are asked.

use super::{Form, Work, frame};
use crate::{
    ui::{app::AppView, book::Book, text},
    vocab::{
        Language,
        quiz::{Kind, Kinds},
    },
};
use gpui_kit::{
    App, Context, IntoElement, ParentElement as _, Render, Styled as _, Window,
    component::{checkbox::Checkbox, v_flex},
};
use rust_i18n::t;

struct KindsForm {
    work: Work,
    language: Language,
    kinds: Kinds,
}

pub fn open(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(language) = app.book.as_ref().map(Book::language) else {
        return;
    };
    let (work, kinds) = (Work::new(cx), app.settings.questions);
    super::show(window, cx, |_, _| KindsForm {
        work,
        language,
        kinds,
    });
}

fn key(kind: Kind) -> &'static str {
    match kind {
        Kind::Write => "write",
        Kind::Choose => "choose",
        Kind::Pair => "pair",
    }
}

impl Form for KindsForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("kinds.title").into_owned()
    }

    fn ready(&self, _: &App) -> bool {
        Kind::of(self.language).iter().any(|k| self.kinds.has(*k))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.work.close(window, cx);
        let _ = self.work.app.update(cx, |app, cx| {
            if app.settings.questions != self.kinds {
                app.settings.questions = self.kinds;
                app.save_settings(window, cx);
                app.next_question(window, cx);
            }
        });
    }
}

impl Render for KindsForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kinds = Kind::of(self.language).iter().map(|&kind| {
            Checkbox::new(key(kind))
                .label(text::text("kinds", key(kind)))
                .checked(self.kinds.has(kind))
                .on_click(cx.listener(move |form, on: &bool, _, cx| {
                    let kinds = &mut form.kinds;
                    let wanted = match kind {
                        Kind::Write => &mut kinds.write,
                        Kind::Choose => &mut kinds.choose,
                        Kind::Pair => &mut kinds.pair,
                    };
                    *wanted = *on;
                    cx.notify();
                }))
        });
        let content = v_flex()
            .gap_2()
            .child(t!("kinds.label").into_owned())
            .children(kinds);
        frame(self, vec![content.into_any_element()], cx)
    }
}
