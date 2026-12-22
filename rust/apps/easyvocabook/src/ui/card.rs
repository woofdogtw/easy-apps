//! Everything about one word, for looking it up and before deleting it.

use super::{bar::icon, font::Native as _, text};
use crate::vocab::{Date, Entry, Language, Word, practice, stats};
use gpui_kit::{
    AnyElement, App, Div, IntoElement, ParentElement as _, Pixels, Styled as _,
    component::{ActiveTheme as _, Sizable as _, h_flex, v_flex},
    div, px,
};
use rust_i18n::t;

/// A short text with a border.
pub fn badge(text: impl Into<gpui_kit::SharedString>, cx: &App) -> Div {
    div()
        .flex_none()
        .px(px(5.))
        .rounded(px(4.))
        .border_1()
        .border_color(cx.theme().input)
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .whitespace_nowrap()
        .child(text.into())
}

/// A tag that cannot be clicked.
pub fn tag(text: &str, cx: &App) -> AnyElement {
    div()
        .flex_none()
        .max_w_full()
        .truncate()
        .px(px(9.))
        .rounded_full()
        .border_1()
        .border_color(cx.theme().input)
        .text_xs()
        .child(text.to_owned())
        .into_any_element()
}

/// The writing with the reading behind it.
pub fn both(value: &str, reading: &str, language: Language, cx: &App) -> Div {
    let (main, more) = match value.is_empty() {
        true => (reading, ""),
        false => (value, reading),
    };
    let more = Some(more).filter(|m| !m.is_empty() && *m != main);
    let muted = cx.theme().muted_foreground;
    h_flex()
        .flex_wrap()
        .items_baseline()
        .gap_x_2()
        .native(language, cx)
        .child(main.to_owned())
        .children(more.map(|m| div().text_sm().text_color(muted).child(m.to_owned())))
}

/// The word in large letters with the reading behind it.
pub fn heading(e: &Entry, language: Language, cx: &App) -> Div {
    // Texts are aligned by their lower edge, which is farther from large letters.
    let reading = (!e.reading.is_empty()).then(|| {
        div()
            .pb(px(5.))
            .text_lg()
            .text_color(cx.theme().muted_foreground)
            .child(e.reading.clone())
    });
    h_flex()
        .flex_wrap()
        .items_end()
        .gap_x_3()
        .native(language, cx)
        .child(div().text_3xl().child(e.word.clone()))
        .children(reading)
}

/// The width of the names on the left. The English ones are longer.
pub fn label_width() -> Pixels {
    match rust_i18n::locale().starts_with("zh") {
        true => px(80.),
        false => px(104.),
    }
}

/// The space between a name and what it belongs to.
pub const LABEL_GAP: Pixels = px(10.);

/// Lines with a name on the left.
pub fn lines(lines: impl IntoIterator<Item = (String, AnyElement)>, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    let line = |(name, content): (String, AnyElement)| {
        h_flex()
            .items_baseline()
            .gap(LABEL_GAP)
            .child(
                div()
                    .flex_none()
                    .w(label_width())
                    .text_color(muted)
                    .child(name),
            )
            .child(div().flex_1().min_w_0().child(content))
    };
    v_flex().gap_1().children(lines.into_iter().map(line))
}

/// `others` are the words to look for homophones in. `tags` are the elements that show the tags.
pub fn card(
    word: &Word,
    others: &[Word],
    language: Language,
    tags: Vec<AnyElement>,
    cx: &App,
) -> Vec<AnyElement> {
    let e = &word.entry;
    let theme = cx.theme();
    let (muted, border) = (theme.muted_foreground, theme.border);
    let title = heading(e, language, cx);
    let badges = h_flex()
        .flex_wrap()
        .gap(px(6.))
        .child(badge(text::class_of(word, language), cx))
        .children(e.group.map(|g| badge(text::verb_group(g), cx)))
        .children(tags);
    let numbered = e.meanings.len() > 1;
    let meanings = e.meanings.iter().enumerate().map(|(i, meaning)| {
        let number = numbered.then(|| div().flex_none().child(format!("{}.", i + 1)));
        h_flex()
            .items_start()
            .gap_2()
            .children(number)
            .child(div().flex_1().min_w_0().child(meaning.clone()))
    });
    let mut parts = vec![
        title.into_any_element(),
        badges.into_any_element(),
        v_flex().text_lg().children(meanings).into_any_element(),
    ];
    if !e.forms.is_empty() {
        let form = |f: &crate::vocab::Form| {
            let content = both(&f.value, &f.reading, language, cx).text_base();
            (text::form(&f.label), content.into_any_element())
        };
        parts.push(lines(e.forms.iter().map(form), cx).into_any_element());
    }
    for sentence in &e.sentences {
        let translation = div().text_color(muted).child(sentence.translation.clone());
        let part = v_flex()
            .pl(px(10.))
            .border_l_3()
            .border_color(border)
            .child(
                div()
                    .text_base()
                    .native(language, cx)
                    .child(sentence.text.clone()),
            )
            .child(translation);
        parts.push(part.into_any_element());
    }
    if !e.note.is_empty() {
        let note = h_flex()
            .items_start()
            .gap_2()
            .p_2()
            .rounded(theme.radius)
            .bg(theme.muted)
            .child(icon("info").small().mt(px(2.)))
            .child(div().flex_1().min_w_0().child(e.note.clone()));
        parts.push(note.into_any_element());
    }
    parts.extend(relatives(word, others, language, cx));
    let info = div().text_color(muted).child(practice_info(word));
    parts.push(info.into_any_element());
    parts
}

/// Other words with the same spelling, and those that only sound the same.
fn relatives(word: &Word, others: &[Word], language: Language, cx: &App) -> Vec<AnyElement> {
    let e = &word.entry;
    let spelling = e.word.to_lowercase();
    let others = || others.iter().filter(|w| w.id != word.id);
    let is_same = |w: &&Word| w.entry.word.to_lowercase() == spelling;
    let sounds_same = |w: &&Word| !e.reading.is_empty() && w.entry.reading == e.reading;
    let mut parts = Vec::new();
    let same: Vec<_> = others().filter(is_same).collect();
    if !same.is_empty() {
        let line = |w: &&Word| {
            h_flex()
                .gap_2()
                .child(badge(text::class_of(w, language), cx))
                .child(div().min_w_0().child(text::meanings(&w.entry.meanings)))
        };
        let content = v_flex().children(same.iter().map(line)).into_any_element();
        parts.push((t!("card.same_word").into_owned(), content));
    }
    let homophones: Vec<_> = others().filter(|w| sounds_same(w) && !is_same(w)).collect();
    if !homophones.is_empty() {
        let line = |w: &&Word| {
            h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .native(language, cx)
                        .child(w.entry.word.clone()),
                )
                .child(div().min_w_0().child(text::meanings(&w.entry.meanings)))
        };
        let content = v_flex().children(homophones.iter().map(line));
        parts.push((
            t!("card.homophones").into_owned(),
            content.into_any_element(),
        ));
    }
    let lines = (!parts.is_empty()).then(|| lines(parts, cx).into_any_element());
    lines.into_iter().collect()
}

fn practice_info(word: &Word) -> String {
    let created = t!("card.created", date = text::date(word.created.date()));
    let Some(last) = word.log.last() else {
        return t!("card.new", created = created).into_owned();
    };
    let days = practice::next_in(&word.log, Date::today()).unwrap_or_default();
    let due = match days {
        ..=0 => t!("card.due_today"),
        1 => t!("card.due_tomorrow"),
        _ => t!("card.due_in", days = days),
    };
    t!(
        "card.practiced",
        count = text::count(stats::questions(word)),
        skill = text::percent(practice::skill(&word.log)),
        date = text::date(last.time.date()),
        due = due,
        created = created
    )
    .into_owned()
}
