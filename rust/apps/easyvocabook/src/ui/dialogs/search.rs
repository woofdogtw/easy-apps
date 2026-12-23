//! Searching with several conditions.

use super::{
    Form, Work, date_field, date_input, date_of, error_text, frame, input, scrolled, text_input,
};
use crate::{
    ui::{
        app::AppView,
        font::Native as _,
        text::{self, Title},
    },
    vocab::{
        Date, Language,
        list::{self, Condition, Needle, Search},
    },
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    ScrollHandle, SharedString, Styled as _, Subscription, Window,
    component::{
        IndexPath,
        button::ButtonVariant,
        checkbox::Checkbox,
        date_picker::{DatePickerEvent, DatePickerState},
        h_flex,
        input::{InputEvent, InputState},
        radio::{Radio, RadioGroup},
        select::{Select, SelectEvent, SelectState},
        v_flex,
    },
    div, px,
};
use rust_i18n::t;
use std::collections::HashSet;

const CONDITIONS: [Condition; 3] = [Condition::New, Condition::Weak, Condition::Due];
/// The first day of the range before the user changes it.
const DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Part {
    Word,
    Content,
    Class,
    Tag,
    Condition,
    Created,
}

impl Part {
    const ALL: [Self; 6] = [
        Self::Word,
        Self::Content,
        Self::Class,
        Self::Tag,
        Self::Condition,
        Self::Created,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::Word => "word",
            Self::Content => "content",
            Self::Class => "class",
            Self::Tag => "tag",
            Self::Condition => "condition",
            Self::Created => "created",
        }
    }
}

struct SearchForm {
    work: Work,
    language: Language,
    any: bool,
    /// The conditions that are checked.
    used: HashSet<Part>,
    word: Entity<InputState>,
    content: Entity<InputState>,
    /// What there is to choose from, and what is chosen.
    classes: Vec<(String, bool)>,
    tags: Vec<(String, bool)>,
    condition: Entity<SelectState<Vec<SharedString>>>,
    from: Entity<DatePickerState>,
    to: Entity<DatePickerState>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

pub fn open(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = &app.book else { return };
    let language = book.language();
    let has = |class: &str| book.in_scope().any(|w| w.entry.class == class);
    let classes = language.classes().iter().chain(&[""]).copied();
    let unused = |text: &str| (text.to_owned(), false);
    let classes = classes.filter(|c| has(c)).map(unused).collect();
    let tags = list::tags(book.in_scope()).into_iter();
    let tags = tags.map(unused).collect();
    let work = Work::new(cx);
    super::show(window, cx, |window, cx| {
        let word = text_input("", String::new(), window, cx);
        let content = text_input("", String::new(), window, cx);
        let names = [t!("search.new"), t!("search.weak"), t!("search.due")];
        let names = names.map(|n| n.into_owned().into()).to_vec();
        // Most of all the user wants to repeat the weak ones.
        let selected = Some(IndexPath::default().row(1));
        let condition = cx.new(|cx| SelectState::new(names, selected, window, cx));
        let today = Date::today();
        let days = jiff::Span::new().days(DAYS);
        let first = today.civil().and_then(|d| d.checked_sub(days).ok());
        let from = date_input(first.map_or(today, Date::from), window, cx);
        let to = date_input(today, window, cx);
        // Whoever fills in a condition also wants to use it.
        let typed = |part| {
            move |form: &mut SearchForm, _, event: &InputEvent, cx: &mut Context<_>| {
                if matches!(event, InputEvent::Change) {
                    form.used.insert(part);
                    cx.notify();
                }
            }
        };
        let subscriptions = vec![
            cx.subscribe(&word, typed(Part::Word)),
            cx.subscribe(&content, typed(Part::Content)),
            cx.subscribe(&condition, |form, _, _: &SelectEvent<_>, cx| {
                form.used.insert(Part::Condition);
                cx.notify();
            }),
            cx.subscribe(&from, SearchForm::date_changed),
            cx.subscribe(&to, SearchForm::date_changed),
        ];
        SearchForm {
            work,
            language,
            any: false,
            used: HashSet::from([Part::Word]),
            word,
            content,
            classes,
            tags,
            condition,
            from,
            to,
            scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    });
}

fn chosen(options: &[(String, bool)]) -> Vec<String> {
    let chosen = options.iter().filter(|(_, on)| *on);
    chosen.map(|(text, _)| text.clone()).collect()
}

impl SearchForm {
    fn date_changed(
        &mut self,
        _: Entity<DatePickerState>,
        _: &DatePickerEvent,
        cx: &mut Context<Self>,
    ) {
        self.used.insert(Part::Created);
        cx.notify();
    }

    fn range(&self, cx: &App) -> Option<(Date, Date)> {
        let range = (date_of(&self.from, cx)?, date_of(&self.to, cx)?);
        (range.0 <= range.1).then_some(range)
    }

    /// `None` if a condition is checked but not filled in.
    fn search(&self, cx: &App) -> Option<Search> {
        let needle = |input: &Entity<InputState>| {
            let needle = Needle::new(&input.read(cx).value());
            (!needle.is_empty()).then_some(needle)
        };
        let several = |options: &[(String, bool)]| {
            let chosen = chosen(options);
            (!chosen.is_empty()).then_some(chosen)
        };
        let mut search = Search {
            any: self.any,
            ..Search::default()
        };
        for part in &self.used {
            match part {
                Part::Word => search.word = Some(needle(&self.word)?),
                Part::Content => search.content = Some(needle(&self.content)?),
                Part::Class => search.classes = Some(several(&self.classes)?),
                Part::Tag => search.tags = Some(several(&self.tags)?),
                Part::Condition => {
                    let row = self.condition.read(cx).selected_index(cx)?.row;
                    search.condition = Some(*CONDITIONS.get(row)?);
                }
                Part::Created => search.created = Some(self.range(cx)?),
            }
        }
        (!self.used.is_empty()).then_some(search)
    }

    fn checkboxes(
        &self,
        part: Part,
        options: &[(String, bool)],
        name: impl Fn(&str) -> String,
        cx: &Context<Self>,
    ) -> AnyElement {
        let id = match part {
            Part::Class => "search-class",
            _ => "search-tag",
        };
        let boxes = options.iter().enumerate().map(|(i, (key, on))| {
            Checkbox::new((id, i))
                .label(name(key))
                .checked(*on)
                .on_click(cx.listener(move |form, on: &bool, _, cx| {
                    let options = match part {
                        Part::Class => &mut form.classes,
                        _ => &mut form.tags,
                    };
                    options[i].1 = *on;
                    form.used.insert(part);
                    cx.notify();
                }))
        });
        h_flex()
            .flex_wrap()
            .gap_x_4()
            .gap_y_1()
            .children(boxes)
            .into_any_element()
    }

    fn render_part(&self, part: Part, cx: &Context<Self>) -> Option<AnyElement> {
        let label = text::text("search", part.id());
        let control = match part {
            Part::Word | Part::Content => {
                let (id, state) = match part {
                    Part::Word => ("search-word", &self.word),
                    _ => ("search-content", &self.content),
                };
                div()
                    .native(self.language, cx)
                    .child(input(id, label.clone(), state, &self.work))
                    .into_any_element()
            }
            Part::Class if self.classes.is_empty() => return None,
            Part::Class => {
                let name = |key: &str| text::class(self.language, key);
                self.checkboxes(part, &self.classes, name, cx)
            }
            Part::Tag if self.tags.is_empty() => return None,
            Part::Tag => self.checkboxes(part, &self.tags, str::to_owned, cx),
            Part::Condition => Select::new(&self.condition)
                .id("search-condition")
                .accessibility_label(label.clone())
                .into_any_element(),
            Part::Created => {
                let half = |state| {
                    let field = date_field(state, false);
                    div().flex_1().min_w_0().child(field)
                };
                h_flex()
                    .gap_2()
                    .child(half(&self.from))
                    .child("\u{2013}")
                    .child(half(&self.to))
                    .into_any_element()
            }
        };
        let used = Checkbox::new(part.id())
            .label(label)
            .checked(self.used.contains(&part))
            .on_click(cx.listener(move |form, on: &bool, _, cx| {
                match on {
                    true => form.used.insert(part),
                    false => form.used.remove(&part),
                };
                cx.notify();
            }));
        let control = div().pl(px(24.)).child(control);
        let content = v_flex().gap(px(6.)).child(used).child(control);
        Some(content.into_any_element())
    }
}

impl Form for SearchForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("search.title").into_owned()
    }

    fn width(&self, _: &Window) -> f32 {
        460.
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        let label = t!("search.button").into_owned();
        Some((label, ButtonVariant::Primary))
    }

    fn ready(&self, cx: &App) -> bool {
        self.search(cx).is_some()
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.word.update(cx, |input, cx| input.focus(window, cx));
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(search) = self.search(cx) else {
            return;
        };
        self.work.close(window, cx);
        let _ = self.work.app.update(cx, |app, cx| {
            let Some(book) = &mut app.book else { return };
            book.searches += 1;
            let title = Title::Found(book.searches);
            let today = Date::today();
            let found = book.in_scope().filter(|w| search.matches(w, today));
            let ids = found.map(|w| w.id).collect();
            app.show_found(ids, title, window, cx);
        });
    }
}

impl Render for SearchForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let modes = [t!("search.all"), t!("search.any")].map(|t| t.into_owned());
        let modes = modes.into_iter().enumerate();
        let modes = modes.map(|(i, label)| Radio::new(("search-mode", i)).label(label));
        let mode = RadioGroup::horizontal("search-mode")
            .children(modes)
            .selected_index(Some(usize::from(self.any)))
            .on_click(cx.listener(|form, i: &usize, _, cx| {
                form.any = *i == 1;
                cx.notify();
            }));
        let parts = Part::ALL.into_iter();
        let parts = parts.filter_map(|part| self.render_part(part, cx));
        let content = v_flex().gap_3().child(mode).children(parts);
        let mut fields = vec![scrolled(content, &self.scroll, window)];
        if self.used.contains(&Part::Created) && self.range(cx).is_none() {
            fields.push(error_text(t!("search.reversed").into_owned(), cx));
        }
        frame(self, fields, cx)
    }
}
