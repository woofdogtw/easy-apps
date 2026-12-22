//! Creating and modifying a word.

use super::{Form, Work, error_text, field, frame, note, notify_success, scrolled, start};
use crate::{
    ui::{RemoveTag, app::AppView, bar::icon, font::Native as _, text},
    vocab::{
        self, Database, Entry, Language, Sentence, Transitivity, VerbGroup, Word, conjugate, list,
    },
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollHandle, SharedString, Styled as _, Subscription,
    Window,
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, Disableable as _, IndexPath, Sizable as _,
        button::{Button, ButtonVariant, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        input::{Enter, Input, InputEvent, InputState, Textarea, TextareaState},
        radio::{Radio, RadioGroup},
        select::{Select, SelectEvent, SelectState},
        v_flex,
    },
    div, px, relative,
};
use rust_i18n::t;
use std::path::PathBuf;

/// The dialog has two columns when the window has room for them.
const TWO_COLUMNS: f32 = 860.;
/// Of the names of the forms.
const NAME: f32 = 104.;

enum Mode {
    Create,
    CreateAs,
    Modify(Box<Word>),
}

/// What stays for the next word: the class and the tags.
struct Next {
    class: String,
    tags: Vec<String>,
}

impl Next {
    fn entry(self) -> Entry {
        Entry {
            class: self.class,
            tags: self.tags,
            ..Entry::default()
        }
    }
}

/// A form that every word of the class has, or one with a name given by the user.
struct FormFields {
    label: &'static str,
    name: Entity<InputState>,
    value: Entity<InputState>,
    reading: Entity<InputState>,
}

struct SentenceFields {
    text: Entity<InputState>,
    translation: Entity<InputState>,
}

struct Fields {
    word: Entity<InputState>,
    reading: Entity<InputState>,
    /// The keys behind the names of `class`.
    classes: Vec<String>,
    class: Entity<SelectState<Vec<SharedString>>>,
    transitivity: Option<Transitivity>,
    group: Option<VerbGroup>,
    /// One in each line.
    meanings: Entity<TextareaState>,
    note: Entity<InputState>,
    tags: Vec<String>,
    /// A tag that has not been added yet.
    tag: Entity<InputState>,
    /// The forms of all classes, so that nothing is lost when another class is selected.
    forms: Vec<FormFields>,
    /// Those that the user has added.
    more: Vec<FormFields>,
    sentences: Vec<SentenceFields>,
    /// What came out of the last suggestion of forms.
    suggested: Option<String>,
    /// Whether these have been changed. Before that it is no mistake that they are empty.
    is_word_touched: bool,
    are_meanings_touched: bool,
    _subscriptions: Vec<Subscription>,
}

struct WordForm {
    work: Work,
    path: PathBuf,
    language: Language,
    mode: Mode,
    /// Creates another word after this one.
    keep_adding: bool,
    /// The dialog was creating words before it changed to modifying one.
    next: Option<Next>,
    fields: Fields,
    scroll: ScrollHandle,
}

pub fn create(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    open(app, Mode::Create, Entry::default(), window, cx);
}

/// Creates a word with the content of the selected one.
pub fn create_as(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    if let Some(word) = selected(app) {
        open(app, Mode::CreateAs, word.entry, window, cx);
    }
}

pub fn modify(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    if let Some(word) = selected(app) {
        modify_word(app, word.id, window, cx);
    }
}

pub fn modify_word(app: &AppView, id: i64, window: &mut Window, cx: &mut Context<AppView>) {
    let word = app.book.as_ref().and_then(|b| b.word(id)).cloned();
    if let Some(word) = word {
        let entry = word.entry.clone();
        open(app, Mode::Modify(Box::new(word)), entry, window, cx);
    }
}

fn selected(app: &AppView) -> Option<Word> {
    let id = app.list_page()?.selected()?;
    app.book.as_ref()?.word(id).cloned()
}

fn open(app: &AppView, mode: Mode, entry: Entry, window: &mut Window, cx: &mut Context<AppView>) {
    let Some(book) = &app.book else { return };
    let (path, language) = (book.file.path.clone(), book.language());
    let keep_adding = app.settings.keep_adding;
    let work = Work::new(cx);
    super::show(window, cx, |window, cx| WordForm {
        work,
        path,
        language,
        mode,
        keep_adding,
        next: None,
        fields: Fields::new(&entry, language, window, cx),
        scroll: ScrollHandle::new(),
    });
}

fn line(text: &str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    // The field has one line only.
    let text = SharedString::from(text::single_line(text));
    cx.new(|cx| InputState::new(window, cx).default_value(text))
}

impl FormFields {
    fn new(
        label: &'static str,
        form: Option<&vocab::Form>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let name = form.map_or(String::new(), |f| text::form(&f.label));
        Self {
            label,
            name: line(&name, window, cx),
            value: line(form.map_or("", |f| &f.value), window, cx),
            reading: line(form.map_or("", |f| &f.reading), window, cx),
        }
    }

    fn form(&self, cx: &App) -> vocab::Form {
        vocab::Form {
            label: match self.label {
                "" => text::form_label(&self.name.read(cx).value()),
                label => label.to_owned(),
            },
            value: self.value.read(cx).value().to_string(),
            reading: self.reading.read(cx).value().to_string(),
        }
    }

    /// There is something to store, but no name for it.
    fn lacks_name(&self, cx: &App) -> bool {
        let form = self.form(cx);
        let has_text = !form.value.trim().is_empty() || !form.reading.trim().is_empty();
        form.label.is_empty() && has_text
    }
}

impl SentenceFields {
    fn new(sentence: &Sentence, window: &mut Window, cx: &mut App) -> Self {
        Self {
            text: line(&sentence.text, window, cx),
            translation: line(&sentence.translation, window, cx),
        }
    }
}

impl Fields {
    fn new(
        entry: &Entry,
        language: Language,
        window: &mut Window,
        cx: &mut Context<WordForm>,
    ) -> Self {
        let mut classes = vec![String::new()];
        classes.extend(language.classes().iter().map(|c| c.to_string()));
        if !classes.contains(&entry.class) {
            classes.push(entry.class.clone());
        }
        let name = |class: &String| match &**class {
            "" => t!("word.no_class").into_owned().into(),
            class => text::class(language, class).into(),
        };
        let names: Vec<SharedString> = classes.iter().map(name).collect();
        let row = classes.iter().position(|c| *c == entry.class);
        let row = row.map(|row| IndexPath::default().row(row));
        let class = cx.new(|cx| SelectState::new(names, row, window, cx));

        let own = language.forms(&entry.class);
        let mut labels = own.to_vec();
        for label in language.classes().iter().flat_map(|c| language.forms(c)) {
            if !labels.contains(label) {
                labels.push(label);
            }
        }
        let fixed = |label: &&'static str| {
            let form = entry.form(label).filter(|_| own.contains(label));
            FormFields::new(label, form, window, cx)
        };
        let forms = labels.iter().map(fixed).collect();
        let more = entry.forms.iter().filter(|f| !own.contains(&&*f.label));
        let more = more.map(|f| FormFields::new("", Some(f), window, cx));
        let more = more.collect();
        let sentences = entry.sentences.iter();
        let sentences = sentences.map(|s| SentenceFields::new(s, window, cx));
        let sentences = sentences.collect();

        let word = line(&entry.word, window, cx);
        let meanings = SharedString::from(entry.meanings.join("\n"));
        let meanings = cx.new(|cx| TextareaState::new(window, cx).default_value(meanings));
        let tag = line("", window, cx);
        let reading = line(&entry.reading, window, cx);
        let is_change = |event: &InputEvent| matches!(event, InputEvent::Change);
        let subscriptions = vec![
            cx.subscribe(&word, move |form, _, event, cx| {
                form.fields.is_word_touched |= is_change(event);
                cx.notify();
            }),
            cx.subscribe(&meanings, move |form, _, event, cx| {
                form.fields.are_meanings_touched |= is_change(event);
                cx.notify();
            }),
            cx.subscribe(&reading, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&tag, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&class, |form, _, _: &SelectEvent<_>, cx| {
                form.fields.suggested = None;
                cx.notify();
            }),
        ];
        Self {
            word,
            reading,
            classes,
            class,
            transitivity: entry.transitivity,
            group: entry.group,
            meanings,
            note: line(&entry.note, window, cx),
            tags: entry.tags.clone(),
            tag,
            forms,
            more,
            sentences,
            suggested: None,
            is_word_touched: false,
            are_meanings_touched: false,
            _subscriptions: subscriptions,
        }
    }

    fn class(&self, cx: &App) -> &str {
        let place = self.class.read(cx).selected_index(cx);
        let class = place.and_then(|i| self.classes.get(i.row));
        class.map_or("", String::as_str)
    }

    /// The forms of the class.
    fn own_forms(&self, language: Language, cx: &App) -> Vec<&FormFields> {
        let labels = language.forms(self.class(cx)).iter();
        let find = |label| self.forms.iter().find(|f| f.label == label);
        labels.filter_map(|label| find(*label)).collect()
    }

    fn entry(&self, language: Language, cx: &App) -> Entry {
        let class = self.class(cx);
        let has_types = language.has_verb_types(class);
        let text = |input: &Entity<InputState>| input.read(cx).value().to_string();
        let forms = self.own_forms(language, cx).into_iter().chain(&self.more);
        let sentences = self.sentences.iter().map(|s| Sentence {
            text: text(&s.text),
            translation: text(&s.translation),
        });
        let mut tags = self.tags.clone();
        // It counts even without Enter.
        tags.extend(list::split_tags(&text(&self.tag)));
        let meanings = self.meanings.read(cx).value();
        let entry = Entry {
            word: text(&self.word),
            reading: text(&self.reading),
            class: class.to_owned(),
            meanings: meanings.lines().map(str::to_owned).collect(),
            note: text(&self.note),
            transitivity: self.transitivity.filter(|_| has_types),
            group: self.group.filter(|_| has_types),
            forms: forms.map(|f| f.form(cx)).collect(),
            sentences: sentences.collect(),
            tags,
        };
        entry.tidy()
    }
}

impl WordForm {
    fn entry(&self, cx: &App) -> Entry {
        self.fields.entry(self.language, cx)
    }

    fn is_wide(window: &Window) -> bool {
        window.viewport_size().width >= px(TWO_COLUMNS)
    }

    /// Fills the dialog with another entry.
    fn show(&mut self, entry: &Entry, window: &mut Window, cx: &mut Context<Self>) {
        self.fields = Fields::new(entry, self.language, window, cx);
        self.scroll.set_offset(Default::default());
        self.focus(window, cx);
        cx.notify();
    }

    /// Another word of the book that is the same as what has been entered.
    fn duplicate(&self, entry: &Entry, cx: &App) -> Option<Word> {
        if entry.word.is_empty() {
            return None;
        }
        let own = match &self.mode {
            Mode::Modify(word) => Some(word.id),
            _ => None,
        };
        let app = self.work.app.upgrade()?;
        let mut words = app.read(cx).book.as_ref()?.words.iter();
        let same = words.find(|w| Some(w.id) != own && w.entry.is_same(entry));
        same.cloned()
    }

    /// Goes on with the word that was there already, and adds what is new.
    fn modify_duplicate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entry = self.entry(cx);
        let Some(word) = self.duplicate(&entry, cx) else {
            return;
        };
        let next = Next {
            class: entry.class.clone(),
            tags: entry.tags.clone(),
        };
        let continues = matches!(self.mode, Mode::Create) && self.keep_adding;
        self.next = continues.then_some(next);
        let mut merged = word.entry.clone();
        merged.absorb(&entry);
        self.mode = Mode::Modify(Box::new(word));
        self.show(&merged, window, cx);
        notify_success(t!("word.merged").into_owned(), window, cx);
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (path, entry) = (self.path.clone(), self.entry(cx));
        let old = match &self.mode {
            Mode::Modify(word) => Some(word.clone()),
            _ => None,
        };
        let job = move |cancel: &_, _: &_| {
            let mut database = Database::open(&path)?;
            match old {
                Some(mut word) => {
                    word.entry = database.update(word.id, entry, cancel)?;
                    Ok(*word)
                }
                None => database.add(entry, cancel),
            }
        };
        start(self, 0, window, cx, job, Self::saved);
    }

    fn saved(&mut self, word: Word, window: &mut Window, cx: &mut Context<Self>) {
        let text = &word.entry.word;
        let message = match self.mode {
            Mode::Modify(_) => t!("word.modified", word = text),
            _ => t!("word.created", word = text),
        };
        notify_success(message.into_owned(), window, cx);
        let next = match self.mode {
            Mode::Create if self.keep_adding => Some(Next {
                class: word.entry.class.clone(),
                tags: word.entry.tags.clone(),
            }),
            _ => self.next.take(),
        };
        let creates = matches!(self.mode, Mode::Create);
        let _ = self.work.app.update(cx, |app, cx| {
            if creates && app.settings.keep_adding != self.keep_adding {
                app.settings.keep_adding = self.keep_adding;
                app.save_settings(window, cx);
            }
            let id = word.id;
            app.changed(&self.path, window, cx, |book| book.put(word));
            app.reveal_word(id, window, cx);
        });
        match next {
            Some(next) => {
                self.mode = Mode::Create;
                self.show(&next.entry(), window, cx);
            }
            None => self.work.close(window, cx),
        }
    }

    /// The dialog confirms on this action of the input, so a key binding of its own would be late.
    fn add_tag(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.fields.tag.read(cx).value();
        if typed.trim().is_empty() {
            // Then Enter is for the whole dialog.
            return cx.propagate();
        }
        for tag in list::split_tags(&typed) {
            self.put_tag(tag, window, cx);
        }
    }

    fn put_tag(&mut self, tag: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.fields.tags.contains(&tag) {
            self.fields.tags.push(tag);
        }
        self.fields.tag.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    fn remove_tag(&mut self, _: &RemoveTag, _: &mut Window, cx: &mut Context<Self>) {
        if self.fields.tag.read(cx).value().is_empty() {
            self.fields.tags.pop();
            cx.notify();
        } else {
            cx.propagate();
        }
    }

    /// Fills in the forms that follow from the rules, but only where there is nothing yet.
    fn suggest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let suggestions = conjugate::suggest(&self.entry(cx));
        let mut filled = 0;
        for suggestion in &suggestions {
            let forms = self.fields.forms.iter();
            for form in forms.filter(|f| f.label == suggestion.label) {
                for (input, text) in [
                    (&form.value, &suggestion.value),
                    (&form.reading, &suggestion.reading),
                ] {
                    if !text.is_empty() && input.read(cx).value().trim().is_empty() {
                        filled += 1;
                        let text = SharedString::from(text);
                        input.update(cx, |input, cx| input.set_value(text, window, cx));
                    }
                }
            }
        }
        let message = match (suggestions.is_empty(), filled) {
            (true, _) => t!("word.suggest_none"),
            (false, 0) => t!("word.suggest_full"),
            _ => t!("word.suggest_done"),
        };
        self.fields.suggested = Some(message.into_owned());
        cx.notify();
    }

    /// Whether there are rules for the forms of the class.
    fn can_suggest(&self, cx: &App) -> bool {
        let class = self.fields.class(cx);
        self.language == Language::Japanese
            && match class {
                "verb" => self.fields.group.is_some(),
                _ => matches!(class, "i-adj" | "na-adj"),
            }
    }

    /// A field in the language of the book.
    fn native(
        &self,
        id: impl Into<gpui_kit::ElementId>,
        label: String,
        state: &Entity<InputState>,
        cx: &App,
    ) -> Div {
        div()
            .min_w_0()
            .native(self.language, cx)
            .child(self.plain(id, label, state))
    }

    fn plain(
        &self,
        id: impl Into<gpui_kit::ElementId>,
        label: String,
        state: &Entity<InputState>,
    ) -> Input {
        Input::new(state)
            .id(id)
            .aria_label(label)
            .disabled(self.work.is_running())
    }

    fn render_word(&self, entry: &Entry, cx: &Context<Self>) -> Vec<AnyElement> {
        let fields = &self.fields;
        let missing = |applies: bool| applies.then(|| t!("word.required").into_owned());
        let half = |child: AnyElement| div().flex_1().min_w_0().child(child);
        let label = t!("field.word").into_owned();
        let error = missing(fields.is_word_touched && entry.word.is_empty());
        let word = self.native("word", label.clone(), &fields.word, cx);
        let word = field(label, word, error, cx);
        let label = text::text("reading", self.language.key());
        let reading = self.native("reading", label.clone(), &fields.reading, cx);
        let reading = field(label, reading, None, cx);
        let first = h_flex()
            .items_start()
            .gap_3()
            .child(half(word))
            .child(half(reading));

        let label = t!("field.class").into_owned();
        let class = Select::new(&fields.class)
            .id("class")
            .accessibility_label(label.clone())
            .disabled(self.work.is_running());
        let mut parts = vec![first.into_any_element(), field(label, class, None, cx)];
        if self.language.has_verb_types(fields.class(cx)) {
            parts.extend(self.render_types(cx));
        }

        let title = h_flex()
            .gap_2()
            .child(t!("field.meaning").into_owned())
            .child(note(t!("word.meanings_note").into_owned(), cx));
        let meanings = Textarea::new(&fields.meanings)
            .aria_label(t!("field.meaning").into_owned())
            .h(px(78.))
            .disabled(self.work.is_running());
        let error = missing(fields.are_meanings_touched && entry.meanings.is_empty());
        let meanings = v_flex()
            .gap_1()
            .child(title)
            .child(div().id("meanings").test_support().child(meanings))
            .children(error.map(|e| error_text(e, cx)));
        parts.push(meanings.into_any_element());

        let label = t!("field.note").into_owned();
        let control = self.plain("note", label.clone(), &fields.note);
        parts.push(field(label, control, None, cx));
        parts.push(self.render_tags(cx));
        parts.extend(self.render_duplicate(entry, cx));
        parts
    }

    fn render_types(&self, cx: &Context<Self>) -> [AnyElement; 2] {
        let fields = &self.fields;
        let types = Transitivity::ALL.map(text::transitivity);
        let types = types.into_iter().enumerate();
        let types = types.map(|(i, label)| Radio::new(("transitivity", i)).label(label));
        let mut all = Transitivity::ALL.iter();
        let selected = all.position(|t| Some(*t) == fields.transitivity);
        let types = RadioGroup::horizontal("transitivity")
            .children(types)
            .selected_index(selected)
            .disabled(self.work.is_running())
            .on_click(cx.listener(|form, i: &usize, _, cx| {
                form.fields.transitivity = Transitivity::ALL.get(*i).copied();
                cx.notify();
            }));
        let groups = VerbGroup::ALL.map(text::verb_group);
        let groups = groups.into_iter().enumerate();
        let groups = groups.map(|(i, label)| Radio::new(("verb-group", i)).label(label));
        let mut all = VerbGroup::ALL.iter();
        let selected = all.position(|g| Some(*g) == fields.group);
        let groups = RadioGroup::horizontal("verb-group")
            .children(groups)
            .selected_index(selected)
            .disabled(self.work.is_running())
            .on_click(cx.listener(|form, i: &usize, _, cx| {
                form.fields.group = VerbGroup::ALL.get(*i).copied();
                form.fields.suggested = None;
                cx.notify();
            }));
        [
            field(t!("field.transitivity").into_owned(), types, None, cx),
            field(t!("field.verb_group").into_owned(), groups, None, cx),
        ]
    }

    fn render_tags(&self, cx: &Context<Self>) -> AnyElement {
        let fields = &self.fields;
        let theme = cx.theme();
        let tags = fields.tags.iter().enumerate().map(|(i, tag)| {
            let label = t!("word.remove_tag", tag = tag).into_owned();
            let remove = Button::new(("remove-tag", i))
                .ghost()
                .xsmall()
                .icon(icon("x"))
                .accessibility_label(label)
                .disabled(self.work.is_running())
                .on_click(cx.listener(move |form, _, _, cx| {
                    if i < form.fields.tags.len() {
                        form.fields.tags.remove(i);
                    }
                    cx.notify();
                }));
            h_flex()
                .max_w_full()
                .pl(px(9.))
                .rounded_full()
                .bg(theme.secondary)
                .text_xs()
                .child(div().min_w_0().truncate().child(tag.clone()))
                .child(remove)
        });
        let typed = fields.tag.read(cx).value();
        let suggested = self.work.app.upgrade().and_then(|app| {
            let words = &app.read(cx).book.as_ref()?.words;
            let tags = list::suggest_tags(words, &fields.tags, &typed);
            Some(tags.into_iter().map(str::to_owned).collect::<Vec<_>>())
        });
        let suggested = suggested.into_iter().flatten().enumerate();
        let suggested = suggested.map(|(i, tag)| {
            let name = tag.clone();
            Button::new(("suggest-tag", i))
                .outline()
                .xsmall()
                .rounded_full()
                .label(tag)
                .disabled(self.work.is_running())
                .on_click(cx.listener(move |form, _, window, cx| {
                    form.put_tag(name.clone(), window, cx);
                }))
        });
        let label = t!("field.tags").into_owned();
        let hint = fields.tags.is_empty() && typed.is_empty();
        let hint = hint.then(|| {
            // Not the placeholder of the field, which cannot be changed while rendering.
            div()
                .absolute()
                .left(px(10.))
                .text_color(theme.muted_foreground)
                .child(t!("word.tag_hint").into_owned())
        });
        let input = self.plain("tag", label.clone(), &fields.tag);
        let control = h_flex()
            .key_context("Tags")
            .on_action(cx.listener(Self::add_tag))
            .on_action(cx.listener(Self::remove_tag))
            .relative()
            .w_full()
            .min_h(px(32.))
            .flex_wrap()
            .gap_1()
            .px_1()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.input)
            .children(tags)
            .child(
                div()
                    .flex_1()
                    .min_w(px(90.))
                    .child(input.appearance(false).small()),
            )
            .children(hint);
        let title = h_flex()
            .flex_wrap()
            .gap_1()
            .child(div().pr_1().child(label))
            .children(suggested);
        let content = v_flex().w_full().gap_1().child(title).child(control);
        content.into_any_element()
    }

    /// Tells that the word is there already. It can be saved nevertheless.
    fn render_duplicate(&self, entry: &Entry, cx: &Context<Self>) -> Option<AnyElement> {
        let word = self.duplicate(entry, cx)?.entry;
        let mut about = text::meanings(&word.meanings);
        if !word.tags.is_empty() {
            about = format!(
                "{about}{}{}",
                t!("word.separator"),
                text::meanings(&word.tags)
            );
        }
        let warning = t!("word.duplicate", word = word.word, about = about);
        let modify = !matches!(self.mode, Mode::Modify(_));
        let modify = modify.then(|| {
            let button = Button::new("modify-duplicate")
                .label(t!("word.modify_duplicate").into_owned())
                .tooltip(t!("word.modify_duplicate_tip").into_owned())
                .disabled(self.work.is_running())
                .on_click(cx.listener(|form, _, window, cx| form.modify_duplicate(window, cx)));
            h_flex().child(button)
        });
        let content = v_flex()
            .gap_2()
            .child(error_text(warning.into_owned(), cx))
            .children(modify);
        Some(content.into_any_element())
    }

    fn add_button(&self, id: &'static str, name: &str, label: String) -> Button {
        Button::new(id)
            .ghost()
            .small()
            .icon(icon(name))
            .label(label)
            .disabled(self.work.is_running())
    }

    fn remove_button(&self, id: (&'static str, usize)) -> Button {
        Button::new(id)
            .ghost()
            .icon(icon("x"))
            .accessibility_label(t!("word.remove").into_owned())
            .tooltip(t!("word.remove").into_owned())
            .disabled(self.work.is_running())
    }

    fn render_forms(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let fields = &self.fields;
        let has_readings = self.language == Language::Japanese;
        let suggest = self.can_suggest(cx).then(|| {
            let label = t!("word.suggest").into_owned();
            self.add_button("suggest", "wand-sparkles", label)
                .tooltip(t!("word.suggest_tip").into_owned())
                .on_click(cx.listener(|form, _, window, cx| form.suggest(window, cx)))
        });
        let add = self
            .add_button("add-form", "plus", t!("word.add_form").into_owned())
            .on_click(cx.listener(|form, _, window, cx| {
                let new = FormFields::new("", None, window, cx);
                new.name.update(cx, |input, cx| input.focus(window, cx));
                cx.observe(&new.name, |_, _, cx| cx.notify()).detach();
                cx.observe(&new.value, |_, _, cx| cx.notify()).detach();
                form.fields.more.push(new);
                cx.notify();
            }));
        let mut parts = vec![section(t!("field.forms").into_owned(), suggest, add)];

        let cell = |child: Div| child.flex_1();
        let value = |id: (&'static str, usize), name: &str, state| {
            cell(self.native(id, name.to_owned(), state, cx))
        };
        let reading = |id: (&'static str, usize), name: &str, state| {
            let label = format!("{name} {}", t!("field.reading"));
            has_readings.then(|| cell(self.native(id, label, state, cx)))
        };
        let own = fields.own_forms(self.language, cx);
        let lacks_name = fields.more.iter().any(|f| f.lacks_name(cx));
        if own.is_empty() && fields.more.is_empty() {
            parts.push(note(t!("word.no_forms").into_owned(), cx));
        } else if has_readings {
            let title = |text: String| div().flex_1().child(note(text, cx));
            let header = h_flex()
                .gap_2()
                .child(div().flex_none().w(px(NAME)))
                .child(title(t!("word.written").into_owned()))
                .child(title(t!("field.reading").into_owned()));
            parts.push(header.into_any_element());
        }
        for (i, form) in own.into_iter().enumerate() {
            let name = text::form(form.label);
            let row = h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .w(px(NAME))
                        .line_height(relative(1.2))
                        .child(name.clone()),
                )
                .child(value(("form-value", i), &name, &form.value))
                .children(reading(("form-reading", i), &name, &form.reading));
            parts.push(row.into_any_element());
        }
        for (i, form) in fields.more.iter().enumerate() {
            let hint = t!("word.form_name").into_owned();
            let name = self.plain(("more-name", i), hint.clone(), &form.name);
            let remove = self.remove_button(("remove-form", i)).on_click(cx.listener(
                move |form, _, _, cx| {
                    if i < form.fields.more.len() {
                        form.fields.more.remove(i);
                    }
                    cx.notify();
                },
            ));
            let row = h_flex()
                .gap_2()
                .child(div().flex_none().w(px(NAME)).child(name))
                .child(value(("more-value", i), &hint, &form.value))
                .children(reading(("more-reading", i), &hint, &form.reading))
                .child(remove);
            parts.push(row.into_any_element());
        }
        if lacks_name {
            parts.push(error_text(t!("word.name_missing").into_owned(), cx));
        }
        parts.extend(fields.suggested.clone().map(|text| note(text, cx)));
        parts
    }

    fn render_sentences(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let add = self
            .add_button("add-sentence", "plus", t!("word.sentence").into_owned())
            .on_click(cx.listener(|form, _, window, cx| {
                let new = SentenceFields::new(&Sentence::default(), window, cx);
                new.text.update(cx, |input, cx| input.focus(window, cx));
                form.fields.sentences.push(new);
                cx.notify();
            }));
        let mut parts = vec![section(t!("field.sentences").into_owned(), None, add)];
        if self.fields.sentences.is_empty() {
            parts.push(note(t!("word.no_sentences").into_owned(), cx));
        }
        for (i, sentence) in self.fields.sentences.iter().enumerate() {
            let label = t!("word.sentence").into_owned();
            let text = self.native(("sentence", i), label, &sentence.text, cx);
            let label = t!("word.translation").into_owned();
            let translation = self.plain(("translation", i), label, &sentence.translation);
            let remove = self
                .remove_button(("remove-sentence", i))
                .on_click(cx.listener(move |form, _, _, cx| {
                    if i < form.fields.sentences.len() {
                        form.fields.sentences.remove(i);
                    }
                    cx.notify();
                }));
            let fields = v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(text)
                .child(translation);
            let row = h_flex().items_start().gap_2().child(fields).child(remove);
            parts.push(row.into_any_element());
        }
        parts
    }
}

/// A title with the buttons that belong to it.
fn section(title: String, first: Option<Button>, second: Button) -> AnyElement {
    h_flex()
        .gap_2()
        .min_h(px(28.))
        .child(
            div()
                .flex_1()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(first)
        .child(second)
        .into_any_element()
}

impl Form for WordForm {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        match self.mode {
            Mode::Modify(_) => t!("word.modify_title"),
            _ => t!("word.create_title"),
        }
        .into_owned()
    }

    fn width(&self, window: &Window) -> f32 {
        if Self::is_wide(window) { 800. } else { 440. }
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        Some((t!("button.save").into_owned(), ButtonVariant::Primary))
    }

    fn extra(&self, cx: &Context<Self>) -> Option<AnyElement> {
        matches!(self.mode, Mode::Create).then(|| {
            Checkbox::new("keep-adding")
                .label(t!("word.keep_adding").into_owned())
                .checked(self.keep_adding)
                .on_click(cx.listener(|form, on: &bool, _, cx| {
                    form.keep_adding = *on;
                    cx.notify();
                }))
                .into_any_element()
        })
    }

    fn ready(&self, cx: &App) -> bool {
        let entry = self.entry(cx);
        let lacks_name = self.fields.more.iter().any(|f| f.lacks_name(cx));
        !entry.word.is_empty() && !entry.meanings.is_empty() && !lacks_name
    }

    fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        let word = &self.fields.word;
        word.update(cx, |input, cx| input.focus(window, cx));
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.save(window, cx);
    }
}

impl Render for WordForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entry = self.entry(cx);
        let column = |parts| v_flex().w_full().min_w_0().gap_3().children(parts);
        let left = column(self.render_word(&entry, cx));
        let mut right = self.render_forms(cx);
        right.extend(self.render_sentences(cx));
        let right = column(right);
        let content = if Self::is_wide(window) {
            h_flex()
                .items_start()
                .gap_6()
                .child(left.flex_1())
                .child(right.flex_1())
        } else {
            v_flex().gap_4().child(left).child(right)
        };
        let content = scrolled(content, &self.scroll, window);
        frame(self, vec![content], cx)
    }
}
