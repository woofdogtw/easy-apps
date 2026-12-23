//! The panel on the right for the language and the colors.

use super::{field, options::radios};
use crate::{
    settings::{Appearance, Settings},
    ui::{self, app::AppView},
};
use gpui_kit::{
    App, AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _,
    WeakEntity, Window,
    component::{Placement, Theme, ThemeMode, WindowExt as _, v_flex},
    px,
};
use rust_i18n::t;

/// The languages of `locales/`. Each is shown by its own name.
const LANGUAGES: [(&str, &str); 3] = [
    ("en", "look.english"),
    ("zh-CN", "look.simplified_chinese"),
    ("zh-TW", "look.traditional_chinese"),
];
const APPEARANCES: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];

pub fn open(window: &mut Window, cx: &mut Context<AppView>) {
    let app = cx.weak_entity();
    let view = cx.new(|_| Look { app });
    window.open_sheet_at(Placement::Right, cx, move |sheet, _, _| {
        sheet
            .size(px(350.))
            .title(t!("app.look").into_owned())
            .child(view.clone())
    });
}

/// Sets the colors. With `System` they follow the system, also when it changes later.
pub fn apply(appearance: Appearance, window: &mut Window, cx: &mut App) {
    match appearance {
        Appearance::System => Theme::sync_system_appearance(Some(window), cx),
        Appearance::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
}

struct Look {
    app: WeakEntity<AppView>,
}

impl Look {
    /// Saves at once: there is nothing that could go wrong with a choice.
    fn change(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Settings),
    ) {
        let _ = self.app.update(cx, |app, cx| {
            change(&mut app.settings);
            app.save_settings(window, cx);
        });
        cx.notify();
    }
}

impl Render for Look {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(app) = self.app.upgrade() else {
            return v_flex();
        };
        let settings = app.read(cx).settings.clone();

        let mut names = vec![t!("look.system").into_owned()];
        names.extend(LANGUAGES.map(|(_, key)| t!(key).into_owned()));
        let chosen = LANGUAGES
            .iter()
            .position(|(code, _)| *code == settings.language);
        let languages = radios("look-language", names)
            .selected_index(Some(chosen.map_or(0, |i| i + 1)))
            .on_change(cx.listener(|look, i: &usize, window, cx| {
                let code = i.checked_sub(1).map_or("", |i| LANGUAGES[i].0);
                look.change(window, cx, |settings| settings.language = code.into());
                rust_i18n::set_locale(ui::language(code));
                let _ = look.app.update(cx, |app, cx| app.relabel(window, cx));
                window.refresh();
            }));

        let names = [t!("look.system"), t!("look.light"), t!("look.dark")];
        let appearances = radios("look-appearance", names.map(|n| n.into_owned()).into())
            .selected_index(APPEARANCES.iter().position(|a| *a == settings.appearance))
            .on_change(cx.listener(|look, i: &usize, window, cx| {
                let appearance = APPEARANCES[*i];
                look.change(window, cx, |settings| settings.appearance = appearance);
                apply(appearance, window, cx);
            }));

        v_flex()
            .w_full()
            .gap_3()
            .pb_4()
            .text_sm()
            .child(field(t!("look.language").into_owned(), languages, None, cx))
            .child(field(
                t!("look.appearance").into_owned(),
                appearances,
                None,
                cx,
            ))
    }
}
