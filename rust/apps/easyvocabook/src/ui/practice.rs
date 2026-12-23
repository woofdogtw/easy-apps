//! The page that asks questions. What is asked and how it is graded is up to `vocab::quiz`.

use super::{
    app::AppView,
    bar::{Command, icon},
    book::{Book, message},
    card::{LABEL_GAP, badge, both, heading, label_width, lines},
    dialogs::notify_error,
    font::Native as _,
    list::lead,
    text::{self, Title},
};
use crate::vocab::{
    Answer, Cancel, Database, Date, Entry, Language, Outcome, PAIR, Result, Transitivity, Word,
    practice::{self, Reason, Round},
    quiz::{self, Kinds, Question, Reply, TYPE, Task, Verdict, WORD},
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window,
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, Disableable as _, Icon,
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        input::{Input, InputEvent, InputState},
        radio::{Radio, RadioGroup},
        scroll::ScrollableElement as _,
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};
use rust_i18n::t;
use std::{collections::HashSet, path::PathBuf};

const WIDTH: f32 = 620.;
/// Below this the answers are below the fields instead of beside them.
const ONE_LINE: f32 = 520.;

enum Stage {
    Asking,
    /// The answer is being written. Nothing is revealed before it is certain that it counts.
    Saving,
    Answered(Verdict),
}

pub struct QuizPage {
    /// The numbers of the words to ask. `None` for all.
    pub scope: Option<HashSet<i64>>,
    pub title: Title,
    round: Round,
    pub question: Option<Question>,
    stage: Stage,
    word: Entity<InputState>,
    form: Entity<InputState>,
    transitivity: Option<Transitivity>,
    chosen: HashSet<usize>,
    /// How many questions have been answered, and how many of them right.
    count: usize,
    right: usize,
    /// How many words can be asked, and how many of them are due.
    ready: usize,
    due: usize,
    scroll: ScrollHandle,
    _subscriptions: [Subscription; 2],
}

/// Every call gives another number from 0 to below 1.
fn random() -> f64 {
    let bits = getrandom::u64().unwrap_or_default() >> 11;
    bits as f64 / (1_u64 << 53) as f64
}

impl QuizPage {
    pub fn new(
        scope: Option<HashSet<i64>>,
        title: Title,
        window: &mut Window,
        cx: &mut Context<AppView>,
    ) -> Self {
        let mut input = || cx.new(|cx| InputState::new(window, cx));
        let (word, form) = (input(), input());
        let subscriptions = [&word, &form].map(|input| {
            cx.subscribe(input, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
        });
        Self {
            scope,
            title,
            round: Round::default(),
            question: None,
            stage: Stage::Asking,
            word,
            form,
            transitivity: None,
            chosen: HashSet::new(),
            count: 0,
            right: 0,
            ready: 0,
            due: 0,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    pub fn has_question(&self) -> bool {
        self.question.is_some()
    }

    fn is_asking(&self) -> bool {
        self.question.is_some() && matches!(self.stage, Stage::Asking)
    }

    pub fn is_answered(&self) -> bool {
        matches!(self.stage, Stage::Answered(_))
    }

    /// The word of the question.
    pub fn asked(&self) -> Option<i64> {
        self.question.as_ref().map(|q| q.id)
    }

    /// Whether the number keys select something.
    pub fn has_options(&self) -> bool {
        let task = self.question.as_ref().map(|q| &q.task);
        self.is_asking() && matches!(task, Some(Task::Choose { .. }))
    }

    /// The words of this page.
    fn words<'a>(&'a self, words: &'a [Word]) -> impl Iterator<Item = &'a Word> {
        let is_in = |w: &&Word| self.scope.as_ref().is_none_or(|s| s.contains(&w.id));
        words.iter().filter(is_in)
    }

    fn count_words(&mut self, words: &[Word], language: Language, kinds: Kinds) {
        let today = Date::today();
        let (mut ready, mut due) = (0, 0);
        for word in self.words(words) {
            if quiz::askable(&word.entry, language, kinds) {
                ready += 1;
                let days = practice::next_in(&word.log, today);
                due += usize::from(days.is_some_and(|d| d <= 0));
            }
        }
        (self.ready, self.due) = (ready, due);
    }

    /// Asks another question. The current one counts as asked, answered or not.
    pub fn next(
        &mut self,
        words: &[Word],
        language: Language,
        kinds: Kinds,
        window: &mut Window,
        cx: &mut App,
    ) {
        if matches!(self.stage, Stage::Saving) {
            return;
        }
        if let Some(question) = self.question.take() {
            self.round.note(question.id);
        }
        self.count_words(words, language, kinds);
        self.question = quiz::next(
            words,
            self.words(words),
            language,
            kinds,
            &self.round,
            Date::today(),
            &mut random,
        );
        self.stage = Stage::Asking;
        self.transitivity = None;
        self.chosen.clear();
        for input in [&self.word, &self.form] {
            input.update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.scroll.set_offset(Default::default());
    }

    /// Call after words have changed. A question is replaced when its word is not there any more.
    pub fn update(
        &mut self,
        words: &[Word],
        language: Language,
        kinds: Kinds,
        window: &mut Window,
        cx: &mut App,
    ) {
        let exists = |id| words.binary_search_by_key(&id, |w| w.id).is_ok();
        if self.asked().is_some_and(exists) {
            self.count_words(words, language, kinds);
        } else {
            self.stage = Stage::Asking;
            self.next(words, language, kinds, window, cx);
        }
    }

    /// Drops the question, because its word is not the same any more. `None` for whatever word it
    /// is about. The one with this number keeps its question if the answer has been given.
    pub fn forget(&mut self, id: Option<i64>) {
        let applies = match id {
            Some(_) => self.asked() == id && !self.is_answered(),
            None => true,
        };
        if let Some(question) = self.question.take_if(|_| applies) {
            self.round.note(question.id);
            self.stage = Stage::Asking;
        }
    }

    /// Puts the cursor into the first field. `false` if there is none.
    pub fn focus(&self, window: &mut Window, cx: &mut App) -> bool {
        let input = match self.question.as_ref().map(|q| &q.task) {
            Some(Task::Write { .. }) if self.is_asking() => &self.word,
            Some(Task::Pair) if self.is_asking() => &self.form,
            _ => return false,
        };
        input.update(cx, |input, cx| input.focus(window, cx));
        true
    }

    /// Nothing has been entered. Then Enter must not count as a wrong answer, because it may have
    /// been pressed once too often. There is a button for not knowing the answer.
    fn is_blank(&self, cx: &App) -> bool {
        let is_empty = |input: &Entity<InputState>| input.read(cx).value().trim().is_empty();
        let has_texts = !is_empty(&self.word) || !is_empty(&self.form);
        !has_texts && self.transitivity.is_none() && self.chosen.is_empty()
    }

    fn reply(&self, cx: &App) -> Reply {
        Reply {
            word: self.word.read(cx).value().to_string(),
            form: self.form.read(cx).value().to_string(),
            transitivity: self.transitivity,
            chosen: self.chosen.clone(),
        }
    }

    /// What to tell when the page is left.
    pub fn result(&self) -> Option<String> {
        let (count, right) = (text::count(self.count), text::count(self.right));
        let result = t!("quiz.result", count = count, right = right);
        (self.count > 0).then(|| result.into_owned())
    }

    pub fn render_lead(&self, cx: &App) -> Option<AnyElement> {
        self.has_question().then(|| {
            let count = text::count;
            let texts = if self.count > 0 {
                [
                    t!("quiz.count", count = count(self.count)),
                    t!("quiz.right_count", count = count(self.right)),
                ]
            } else {
                [
                    t!("quiz.scope", count = count(self.ready)),
                    t!("quiz.due", count = count(self.due)),
                ]
            };
            lead(texts.map(|t| t.into_owned()), cx)
        })
    }
}

/// An answer on its way to the file.
struct Given {
    path: PathBuf,
    id: i64,
    /// Tells the pages apart.
    page: gpui_kit::EntityId,
    verdict: Verdict,
}

impl AppView {
    /// Enter: grades the answer, or asks the next question after it.
    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.book.as_ref().and_then(Book::quiz) else {
            return;
        };
        if page.is_answered() {
            self.next_question(window, cx);
        } else if !page.is_blank(cx) {
            self.answer(false, window, cx);
        }
    }

    pub fn next_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kinds = self.settings.questions;
        if let Some(book) = &mut self.book {
            let language = book.language();
            let (words, page) = book.words_and_quiz();
            if let Some(page) = page {
                page.next(words, language, kinds, window, cx);
            }
        }
        self.focus_page(window, cx);
        cx.notify();
    }

    fn answer(&mut self, gives_up: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(book) = &mut self.book else { return };
        let path = book.file.path.clone();
        let (words, Some(page)) = book.words_and_quiz() else {
            return;
        };
        let question = page.question.as_ref().filter(|_| page.is_asking());
        let Some(question) = question else { return };
        let id = question.id;
        let Ok(place) = words.binary_search_by_key(&id, |w| w.id) else {
            return;
        };
        let reply = (!gives_up).then(|| page.reply(cx));
        let verdict = quiz::grade(words, &words[place], &question.task, reply.as_ref());
        page.stage = Stage::Saving;
        let given = Given {
            path: path.clone(),
            id,
            page: page.word.entity_id(),
            verdict: verdict.clone(),
        };
        let work = cx.background_executor().spawn(async move {
            Database::open(&path)?.record(id, &verdict.items, &Cancel::default())
        });
        cx.spawn_in(window, async move |app, cx| {
            let result = work.await;
            let _ = app.update_in(cx, |app, window, cx| {
                app.answered(given, result, window, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn answered(
        &mut self,
        given: Given,
        result: Result<Vec<Answer>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(e) = &result {
            let message = t!("quiz.not_saved", error = text::error(e));
            notify_error(message.into_owned(), window, cx);
        }
        let is_same = |book: &&mut Book| book.file.path == given.path;
        let Some(book) = self.book.as_mut().filter(is_same) else {
            return;
        };
        let is_saved = match result {
            Ok(answers) => {
                book.add_answers(given.id, answers);
                true
            }
            Err(_) => false,
        };
        let page = book
            .quizzes_mut()
            .find(|p| p.word.entity_id() == given.page);
        if let Some(page) = page.filter(|p| matches!(p.stage, Stage::Saving)) {
            page.stage = if is_saved {
                page.count += 1;
                page.right += usize::from(given.verdict.is_right());
                Stage::Answered(given.verdict)
            } else {
                Stage::Asking
            };
        }
        self.focus_page(window, cx);
        cx.notify();
    }

    /// Selects an option or takes it back.
    pub fn choose_option(&mut self, option: usize, cx: &mut Context<Self>) {
        let page = self.book.as_mut().and_then(Book::quiz_mut);
        let Some(page) = page.filter(|p| p.has_options()) else {
            return;
        };
        let count = match page.question.as_ref().map(|q| &q.task) {
            Some(Task::Choose { options }) => options.len(),
            _ => 0,
        };
        if option < count && !page.chosen.remove(&option) {
            page.chosen.insert(option);
        }
        cx.notify();
    }

    fn set_type(&mut self, transitivity: Transitivity, cx: &mut Context<Self>) {
        let page = self.book.as_mut().and_then(Book::quiz_mut);
        if let Some(page) = page.filter(|p| p.is_asking()) {
            page.transitivity = Some(transitivity);
        }
        cx.notify();
    }

    fn view_asked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.book.as_ref().and_then(Book::quiz);
        if let Some(id) = page.and_then(QuizPage::asked) {
            super::dialogs::view::open(self, id, vec![id], window, cx);
        }
    }
}

/// The colors of right and wrong answers.
fn mark(is_right: bool, cx: &App) -> Icon {
    if is_right {
        icon("circle-check").text_color(cx.theme().green)
    } else {
        icon("circle-x").text_color(cx.theme().red)
    }
}

impl QuizPage {
    pub fn render(&self, book: &Book, room: f32, cx: &mut Context<AppView>) -> AnyElement {
        let question = self.question.as_ref();
        let found = question.and_then(|q| Some((q, book.word(q.id)?)));
        let Some((question, word)) = found else {
            let has_words = self.words(&book.words).next().is_some();
            return render_nothing(has_words, book, cx);
        };
        let parts = match &question.task {
            Task::Choose { options } => self.render_choice(question, word, options, book, cx),
            _ => self.render_writing(question, word, book, room, cx),
        };
        let column = || v_flex().w_full().max_w(px(WIDTH)).mx_auto().px(px(20.));
        let content = column().py(px(18.)).gap(px(14.)).children(parts);
        let foot = column().py(px(10.)).child(self.render_foot(book, cx));
        v_flex()
            .size_full()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("question")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(content),
                    )
                    .vertical_scrollbar(&self.scroll),
            )
            .child(
                div()
                    .flex_none()
                    .w_full()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .key_context("Buttons")
                    .child(foot),
            )
            .into_any_element()
    }

    /// The part of speech and what to do.
    fn render_task(
        &self,
        question: &Question,
        word: &Word,
        language: Language,
        cx: &App,
    ) -> AnyElement {
        let task = match (&question.task, word.entry.transitivity) {
            (Task::Pair, Some(Transitivity::Transitive)) => t!("quiz.write_intransitive"),
            (Task::Pair, _) => t!("quiz.write_transitive"),
            (Task::Write { .. }, _) => t!("quiz.write"),
            (Task::Choose { .. }, _) => t!("quiz.choose"),
        };
        let new = (question.reason == Reason::New).then(|| {
            let theme = cx.theme();
            badge(t!("quiz.new_word").into_owned(), cx)
                .bg(theme.primary)
                .border_color(theme.primary)
                .text_color(theme.primary_foreground)
        });
        h_flex()
            .flex_wrap()
            .gap_2()
            .text_color(cx.theme().muted_foreground)
            .child(badge(text::class(language, &word.entry.class), cx))
            .children(new)
            .child(task.into_owned())
            .into_any_element()
    }

    fn render_writing(
        &self,
        question: &Question,
        word: &Word,
        book: &Book,
        room: f32,
        cx: &Context<AppView>,
    ) -> Vec<AnyElement> {
        let language = book.language();
        let verdict = match &self.stage {
            Stage::Answered(verdict) => Some(verdict),
            _ => None,
        };
        // A synonym may have been written, which has other forms.
        let by = verdict.and_then(|v| book.word(v.answer)).unwrap_or(word);
        let hint = |t: Transitivity| badge(text::transitivity(t), cx).text_sm().px_2();
        let mut parts = vec![self.render_task(question, word, language, cx)];
        let title = || h_flex().flex_wrap().items_center().gap_x_3().text_3xl();
        let mut fields = Vec::new();
        let field = |item, label: String, input, value: &str, reading: &str| {
            let verdict = verdict.and_then(|v| v.outcome(item));
            self.render_field(
                item,
                label,
                input,
                verdict,
                (value, reading),
                book,
                room,
                cx,
            )
        };
        let form = |label: &str| by.entry.form(label);
        let form = |label: &str| form(label).map_or(("", ""), |f| (&*f.value, &*f.reading));
        let mut asked = PAIR;
        if let Task::Write {
            meaning,
            hint: wanted,
            extra,
        } = &question.task
        {
            parts.push(
                title()
                    .child(div().min_w_0().child(meaning.clone()))
                    .children(wanted.map(hint))
                    .into_any_element(),
            );
            let label = t!("field.word").into_owned();
            let e = &by.entry;
            fields.push(field(WORD, label, &self.word, &e.word, &e.reading));
            asked = extra.unwrap_or_default();
            match *extra {
                Some(TYPE) => fields.push(self.render_type(&by.entry, room, cx)),
                Some(label) => {
                    let (value, reading) = form(label);
                    fields.push(field(label, text::form(label), &self.form, value, reading));
                }
                None => {}
            }
        } else {
            let e = &word.entry;
            let muted = cx.theme().muted_foreground;
            parts.push(
                title()
                    .child(heading(e, language, cx))
                    .children(e.transitivity.map(hint))
                    .into_any_element(),
            );
            let meanings = text::meanings(&e.meanings);
            parts.push(
                div()
                    .text_lg()
                    .text_color(muted)
                    .child(meanings)
                    .into_any_element(),
            );
            let wanted = e.transitivity.and_then(Transitivity::opposite);
            let label = wanted.map(text::transitivity).unwrap_or_default();
            let (value, reading) = form(PAIR);
            fields.push(field(PAIR, label, &self.form, value, reading));
        }
        parts.push(v_flex().gap_2().children(fields).into_any_element());
        if let Some(verdict) = verdict {
            parts.extend(render_rest(&by.entry, asked, language, cx));
            parts.extend(render_synonyms(verdict, book, cx));
        }
        parts
    }

    /// The label, the field, whether it is right, and the answer.
    #[allow(clippy::too_many_arguments)]
    fn render_field(
        &self,
        item: &'static str,
        label: String,
        input: &Entity<InputState>,
        outcome: Option<Outcome>,
        (value, reading): (&str, &str),
        book: &Book,
        room: f32,
        cx: &Context<AppView>,
    ) -> AnyElement {
        let is_wrong = outcome.is_some_and(|o| o != Outcome::Right);
        let id = if item == WORD {
            "quiz-word"
        } else {
            "quiz-form"
        };
        let is_optional = item == PAIR && id == "quiz-form" && self.asks_for_more();
        let answer = outcome.map(|_| match value.is_empty() && reading.is_empty() {
            true => div().child(t!("quiz.nothing").into_owned()),
            false => both(value, reading, book.language(), cx),
        });
        let field = Input::new(input)
            .id(id)
            .aria_label(label.clone())
            .readonly(!self.is_asking())
            .when(is_wrong, |this| this.border_color(cx.theme().red));
        let note = (is_optional && self.is_asking())
            .then(|| div().text_xs().child(t!("quiz.may_be_empty").into_owned()));
        let field = div().native(book.language(), cx).child(field);
        let note = note.map(|n| n.text_color(cx.theme().muted_foreground));
        let field = v_flex().gap_1().child(field).children(note);
        row(label, field, outcome, answer, room, cx)
    }

    /// Whether the other verb is only an additional item, which the word may not have.
    fn asks_for_more(&self) -> bool {
        let task = self.question.as_ref().map(|q| &q.task);
        matches!(task, Some(Task::Write { .. }))
    }

    fn render_type(&self, answer: &Entry, room: f32, cx: &Context<AppView>) -> AnyElement {
        let outcome = match &self.stage {
            Stage::Answered(verdict) => verdict.outcome(TYPE),
            _ => None,
        };
        let radios = Transitivity::ALL
            .into_iter()
            .enumerate()
            .map(|(i, t)| Radio::new(("quiz-type", i)).label(text::transitivity(t)));
        let selected = Transitivity::ALL;
        let selected = selected.iter().position(|t| Some(*t) == self.transitivity);
        let group = RadioGroup::horizontal("quiz-type")
            .children(radios)
            .selected_index(selected)
            .disabled(!self.is_asking())
            .on_click(cx.listener(|app, i: &usize, _, cx| {
                if let Some(t) = Transitivity::ALL.get(*i) {
                    app.set_type(*t, cx);
                }
            }));
        let answer = answer.transitivity.map(text::transitivity);
        let answer = outcome.map(|_| div().children(answer));
        let label = t!("field.transitivity").into_owned();
        row(label, div().child(group), outcome, answer, room, cx)
    }

    fn render_choice(
        &self,
        question: &Question,
        word: &Word,
        options: &[String],
        book: &Book,
        cx: &Context<AppView>,
    ) -> Vec<AnyElement> {
        let e = &word.entry;
        let language = book.language();
        let title = heading(e, language, cx);
        let answered = self.is_answered();
        let theme = cx.theme();
        let option = |(i, option): (usize, &String)| {
            let chosen = self.chosen.contains(&i);
            let is_right = e.meanings.contains(option);
            let color = match (answered, is_right, chosen) {
                (true, true, _) => theme.green,
                (true, false, true) => theme.red,
                _ => theme.border,
            };
            let end = if !answered {
                let number = (i < 9).then(|| (i + 1).to_string());
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .children(number)
            } else if is_right || chosen {
                div().child(mark(is_right, cx).size_5())
            } else {
                div()
            };
            let hover = theme.list_hover;
            h_flex()
                .id(("option", i))
                .test_support()
                .aria_selected(chosen)
                .gap(px(10.))
                .px_3()
                .py(px(9.))
                .rounded(theme.radius)
                .border_1()
                .border_color(color)
                .when(!answered, |this| {
                    this.cursor_pointer().hover(move |this| this.bg(hover))
                })
                // The row handles the click; the box only shows the state.
                .child(Checkbox::new("chosen").checked(chosen).tab_stop(false))
                .child(div().flex_1().min_w_0().text_base().child(option.clone()))
                .child(end.flex_none())
                .on_click(cx.listener(move |app, _, _, cx| app.choose_option(i, cx)))
        };
        let options = options.iter().enumerate().map(option);
        vec![
            self.render_task(question, word, language, cx),
            title.into_any_element(),
            v_flex().gap_2().children(options).into_any_element(),
        ]
    }

    fn render_foot(&self, book: &Book, cx: &Context<AppView>) -> AnyElement {
        let Stage::Answered(verdict) = &self.stage else {
            let saving = matches!(self.stage, Stage::Saving);
            let submit = Button::new("submit")
                .primary()
                .label(t!("quiz.submit").into_owned())
                .loading(saving)
                .disabled(saving || self.is_blank(cx))
                .on_click(cx.listener(|app, _, window, cx| app.answer(false, window, cx)));
            let give_up = Button::new("give-up")
                .label(t!("quiz.give_up").into_owned())
                .disabled(saving)
                .on_click(cx.listener(|app, _, window, cx| app.answer(true, window, cx)));
            return h_flex()
                .gap_2()
                .child(submit)
                .child(give_up)
                .into_any_element();
        };
        let view = Button::new("quiz-view")
            .label(Command::View.label())
            .on_click(cx.listener(|app, _, window, cx| app.view_asked(window, cx)));
        let next = Button::new("next")
            .primary()
            .label(t!("quiz.next").into_owned())
            .on_click(cx.listener(|app, _, window, cx| app.next_question(window, cx)));
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(mark(verdict.is_right(), cx).size_6())
            .child(
                div()
                    .flex_1()
                    .min_w(px(120.))
                    .text_base()
                    .child(summary(verdict, book)),
            )
            .child(view)
            .child(next)
            .into_any_element()
    }
}

/// One item of a question.
fn row(
    label: String,
    field: Div,
    outcome: Option<Outcome>,
    answer: Option<Div>,
    room: f32,
    cx: &App,
) -> AnyElement {
    let one_line = room >= ONE_LINE;
    let is_right = outcome == Some(Outcome::Right);
    let mark = div()
        .flex_none()
        .w(px(20.))
        .children(outcome.map(|_| mark(is_right, cx).size_5()));
    let answer = answer.map(|a| {
        let strong = outcome.is_some() && !is_right;
        a.text_base()
            .when(strong, |this| this.font_weight(FontWeight::SEMIBOLD))
    });
    let line = h_flex()
        .w_full()
        .items_start()
        .gap(LABEL_GAP)
        .child(line_height(div().w(label_width()).truncate().child(label)))
        .child(field.flex_1().flex_grow(1.2).min_w_0())
        .child(line_height(mark));
    if one_line {
        // It has its place even without an answer, so that the field does not move.
        let answer = div().flex_1().min_w_0().children(answer);
        line.child(answer.min_h(FIELD).pt(px(4.)))
            .into_any_element()
    } else {
        let answer = answer.map(|a| div().pl(label_width() + LABEL_GAP).child(a));
        v_flex()
            .w_full()
            .gap_1()
            .child(line)
            .children(answer)
            .into_any_element()
    }
}

/// The height of a field.
const FIELD: Pixels = px(32.);

/// Centers something beside the first line of a field.
fn line_height(content: Div) -> Div {
    h_flex().flex_none().h(FIELD).child(content)
}

fn summary(verdict: &Verdict, book: &Book) -> String {
    let partly = verdict.is_partly_right();
    if verdict.is_right() {
        return t!("quiz.right").into_owned();
    }
    if verdict.has_given_up() {
        return t!("quiz.gave_up").into_owned();
    }
    if let Some(other) = verdict.other.and_then(|id| book.word(id)) {
        let type_ = other.entry.transitivity.map(text::transitivity);
        let type_ = type_.unwrap_or_else(|| t!("quiz.another_word").into_owned());
        // In the middle of a sentence.
        let type_ = type_.to_lowercase();
        let word = &other.entry.word;
        let text = match partly {
            true => t!("quiz.partly_other", word = word, kind = type_),
            false => t!("quiz.wrong_other", word = word, kind = type_),
        };
        return text.into_owned();
    }
    match partly {
        true => t!("quiz.partly"),
        false => t!("quiz.wrong"),
    }
    .into_owned()
}

/// What has not been asked, to learn it on the way.
fn render_rest(e: &Entry, asked: &str, language: Language, cx: &App) -> Option<AnyElement> {
    let labels = language.forms(&e.class).iter();
    let forms = labels.filter(|l| **l != asked).filter_map(|l| e.form(l));
    let mut rest: Vec<_> = forms
        .map(|f| {
            let content = both(&f.value, &f.reading, language, cx).into_any_element();
            (text::form(&f.label), content)
        })
        .collect();
    let mut add = |name: String, value: String| rest.push((name, value.into_any_element()));
    if let Some(t) = e.transitivity.filter(|_| asked != TYPE) {
        add(t!("field.transitivity").into_owned(), text::transitivity(t));
    }
    if let Some(group) = e.group {
        add(t!("field.verb_group").into_owned(), text::verb_group(group));
    }
    (!rest.is_empty()).then(|| {
        lines(rest, cx)
            .pt(px(10.))
            .border_t_1()
            .border_color(cx.theme().border)
            .into_any_element()
    })
}

fn render_synonyms(verdict: &Verdict, book: &Book, cx: &App) -> Option<AnyElement> {
    let words = verdict.synonyms.iter().filter_map(|id| book.word(*id));
    let words: Vec<_> = words
        .map(|w| both(&w.entry.word, &w.entry.reading, book.language(), cx))
        .collect();
    (!words.is_empty()).then(|| {
        h_flex()
            .flex_wrap()
            .items_baseline()
            .gap_x_4()
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(t!("quiz.synonyms").into_owned()),
            )
            .children(words)
            .into_any_element()
    })
}

fn render_nothing(has_words: bool, book: &Book, cx: &Context<AppView>) -> AnyElement {
    let button = |id: &'static str, command: Command, label: String| {
        Button::new(id)
            .icon(command.icon())
            .label(label)
            .on_click(cx.listener(move |app, _, window, cx| app.run(command, window, cx)))
    };
    let (title, text, buttons) = if has_words {
        let kinds = Command::Kinds.label().to_string();
        (
            t!("quiz.no_question"),
            t!("quiz.no_question_text"),
            vec![button("quiz-kinds", Command::Kinds, kinds).primary()],
        )
    } else {
        let words = Button::new("to-words")
            .primary()
            .label(t!("quiz.to_words").into_owned())
            .on_click(cx.listener(|app, _, window, cx| {
                app.show_tab(super::Tab::Words, window, cx);
            }));
        let mut buttons = vec![words];
        if book.is_untouched() {
            let label = t!("book.sync").into_owned();
            buttons.push(button("quiz-sync", Command::Sync, label));
        }
        let text = match book.is_untouched() {
            true => t!("quiz.empty_text"),
            false => t!("quiz.empty_text_changed"),
        };
        (t!("quiz.empty"), text, buttons)
    };
    let picture = h_flex()
        .justify_center()
        .child(icon("graduation-cap").size_8());
    v_flex()
        .size_full()
        .justify_center()
        .gap_3()
        .child(picture)
        .child(
            message(Some(title.into_owned()), text.into_owned(), cx)
                .h_auto()
                .p_0()
                .px_4(),
        )
        .child(h_flex().justify_center().gap_2().children(buttons))
        .into_any_element()
}
