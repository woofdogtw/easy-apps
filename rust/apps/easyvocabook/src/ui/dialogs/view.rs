//! Everything about one word, and the words beside it in the list.

use super::{Form, Work, frame, scrolled, word};
use crate::ui::{
    NextWord, PreviousWord,
    app::AppView,
    bar::{Command, icon},
    book::Book,
    card,
    text::Title,
};
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    ScrollHandle, Styled as _, Window,
    component::{
        Disableable as _, Sizable as _,
        button::{Button, ButtonVariant},
        h_flex, v_flex,
    },
};
use rust_i18n::t;

struct ViewForm {
    work: Work,
    id: i64,
    /// The words to go through.
    ids: Vec<i64>,
    /// Clicking a tag opens another page, which would interrupt practicing.
    has_links: bool,
    scroll: ScrollHandle,
}

pub fn open(app: &AppView, id: i64, ids: Vec<i64>, window: &mut Window, cx: &mut Context<AppView>) {
    let form = ViewForm {
        work: Work::new(cx),
        id,
        ids,
        has_links: app.book.as_ref().is_some_and(|b| b.quiz().is_none()),
        scroll: ScrollHandle::new(),
    };
    super::show(window, cx, |_, _| form);
}

impl ViewForm {
    fn beside(&self, next: bool) -> Option<i64> {
        let place = self.ids.iter().position(|id| *id == self.id)?;
        let place = match next {
            true => place + 1,
            false => place.checked_sub(1)?,
        };
        self.ids.get(place).copied()
    }

    fn turn(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.beside(next) else { return };
        self.id = id;
        self.scroll.set_offset(Default::default());
        let _ = self.work.app.update(cx, |app, cx| {
            app.reveal_word(id, window, cx);
        });
        cx.notify();
    }

    fn modify(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.work.close(window, cx);
        let id = self.id;
        let _ = self.work.app.update(cx, |app, cx| {
            word::modify_word(app, id, window, cx);
        });
    }

    /// Lists the words with the same tag.
    fn show_tag(&self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.work.close(window, cx);
        let _ = self.work.app.update(cx, |app, cx| {
            let words = app.book.iter().flat_map(|b| &b.words);
            let words = words.filter(|w| w.entry.tags.iter().any(|t| t == tag));
            let ids = words.map(|w| w.id).collect();
            let title = Title::Tag(tag.to_string());
            app.show_found(ids, title, window, cx);
        });
    }

    fn render_tag(&self, i: usize, tag: &str, cx: &Context<Self>) -> AnyElement {
        if !self.has_links {
            return card::tag(tag, cx);
        }
        let name = tag.to_owned();
        Button::new(("tag", i))
            .xsmall()
            .outline()
            .rounded_full()
            .label(tag.to_owned())
            .tooltip(t!("card.tag_tip").into_owned())
            .on_click(cx.listener(move |form, _, window, cx| {
                form.show_tag(&name, window, cx);
            }))
            .into_any_element()
    }
}

impl Form for ViewForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("card.title").into_owned()
    }

    fn width(&self, _: &Window) -> f32 {
        480.
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        None
    }

    fn submit(&mut self, _: &mut Window, _: &mut Context<Self>) {}

    fn extra(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let beside = |id: &'static str, name, label: String, next| {
            Button::new(id)
                .icon(icon(name))
                .accessibility_label(label.clone())
                .tooltip(label)
                .disabled(self.beside(next).is_none())
                .on_click(cx.listener(move |form, _, window, cx| form.turn(next, window, cx)))
        };
        let previous = t!("card.previous").into_owned();
        let next = t!("card.next").into_owned();
        let modify = Button::new("view-modify")
            .label(Command::Modify.label())
            .on_click(cx.listener(|form, _, window, cx| form.modify(window, cx)));
        let row = h_flex()
            .justify_between()
            .child(
                h_flex()
                    .gap_1()
                    .child(beside("previous", "chevron-left", previous, false))
                    .child(beside("following", "chevron-right", next, true)),
            )
            .child(modify);
        Some(row.into_any_element())
    }
}

impl Render for ViewForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app = self.work.app.upgrade();
        let parts = app.and_then(|app| {
            let book: &Book = app.read(cx).book.as_ref()?;
            let word = book.word(self.id)?;
            let tags = word.entry.tags.iter().enumerate();
            let tags = tags.map(|(i, t)| self.render_tag(i, t, cx)).collect();
            Some(card::card(word, &book.words, book.language(), tags, cx))
        });
        let content = v_flex().gap_3().children(parts.into_iter().flatten());
        let content = scrolled(content, &self.scroll, window);
        frame(self, vec![content], cx)
            .key_context("Card")
            .on_action(cx.listener(|form, _: &PreviousWord, window, cx| {
                form.turn(false, window, cx);
            }))
            .on_action(cx.listener(|form, _: &NextWord, window, cx| form.turn(true, window, cx)))
    }
}
