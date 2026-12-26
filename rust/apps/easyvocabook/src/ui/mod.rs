//! The user interface.

mod app;
mod assets;
mod bar;
mod book;
mod card;
mod columns;
mod content;
mod dialogs;
mod files;
mod font;
pub mod format;
mod list;
mod practice;
mod rows;
mod stats;
#[cfg(windows)]
mod taskbar;
pub mod text;

pub use app::AppView;
pub use assets::Assets;
pub use bar::Command;
pub use book::Tab;

use crate::settings::Paths;
use gpui_kit::{
    Action, App, AppContext as _, KeyBinding, TaskExt as _, WindowBounds, WindowOptions, actions,
    component::TitleBar, px, size,
};
#[cfg(windows)]
use gpui_kit::{Context, Window};

actions!(
    easyvocabook,
    [
        Back,
        Down,
        Escape,
        Filter,
        Find,
        New,
        NextSync,
        NextTab,
        NextWord,
        Open,
        PracticeTab,
        PreviousSync,
        PreviousTab,
        PreviousWord,
        Remove,
        RemoveTag,
        Statistics,
        Submit,
        Synchronize,
        Up,
        WordsTab
    ]
);

/// Selects an option of a question, or takes the selection back.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = easyvocabook, no_json)]
struct Choose(usize);

/// Prepares the language, the theme and the keys. Call once before opening a window.
pub fn init(language: Option<&str>, cx: &mut App) {
    gpui_kit::init(cx);
    // The components share this setting, so their own texts follow it.
    rust_i18n::set_locale(text::language(language));
    font::init(cx);
    let app = Some("EasyVocaBook");
    // A button that has the focus gets Enter by itself.
    let list = Some("Words && !Buttons");
    let quiz = Some("Quiz && !Buttons");
    let tags = Some("Tags");
    let card = Some("Card");
    cx.bind_keys([
        KeyBinding::new("alt-left", Back, app),
        KeyBinding::new("ctrl-1", PracticeTab, app),
        KeyBinding::new("ctrl-2", WordsTab, app),
        KeyBinding::new("ctrl-left", PreviousTab, app),
        KeyBinding::new("ctrl-right", NextTab, app),
        KeyBinding::new("ctrl-y", Synchronize, app),
        KeyBinding::new("ctrl-shift-down", NextSync, app),
        KeyBinding::new("ctrl-shift-up", PreviousSync, app),
        KeyBinding::new("ctrl-g", Statistics, app),
        KeyBinding::new("ctrl-n", New, app),
        KeyBinding::new("ctrl-f", Find, app),
        KeyBinding::new("ctrl-e", Filter, app),
        KeyBinding::new("escape", Escape, app),
        KeyBinding::new("up", Up, list),
        KeyBinding::new("down", Down, list),
        KeyBinding::new("enter", Open, list),
        KeyBinding::new("delete", Remove, list),
        KeyBinding::new("enter", Submit, quiz),
        KeyBinding::new("backspace", RemoveTag, tags),
        KeyBinding::new("left", PreviousWord, card),
        KeyBinding::new("right", NextWord, card),
    ]);
    // Only while there is no field to write into.
    let options = Some("Options");
    let keys = ["1", "2", "3", "4", "5", "6", "7", "8", "9"].into_iter();
    let keys = keys.enumerate();
    cx.bind_keys(keys.map(|(i, key)| KeyBinding::new(key, Choose(i), options)));
}

/// For X11. Windows takes the icon from the program file.
#[cfg(target_os = "linux")]
fn icon() -> Option<std::sync::Arc<image::RgbaImage>> {
    let png = include_bytes!("../../linux/easyvocabook.png");
    Some(image::load_from_memory(png).ok()?.into_rgba8().into())
}

#[cfg(windows)]
fn keep_icons_sharp(window: &mut Window, cx: &mut Context<AppView>) {
    taskbar::set_icons(window);
    let mut scale = window.scale_factor();
    cx.observe_window_bounds(window, move |_, window, _| {
        if window.scale_factor() != scale {
            scale = window.scale_factor();
            taskbar::set_icons(window);
        }
    })
    .detach();
}

/// The language chosen in the settings, or the closest to the one of the system when it is empty.
pub fn language(chosen: &str) -> &'static str {
    let system = sys_locale::get_locale();
    let chosen = Some(chosen).filter(|l| !l.is_empty());
    text::language(chosen.or(system.as_deref()))
}

pub fn run() {
    crate::sync::register_clients();
    let Some(paths) = Paths::of_user() else {
        eprintln!("cannot find the folders of the user");
        std::process::exit(1);
    };
    let settings = crate::settings::Settings::load(&paths);
    gpui_kit::application().with_assets(Assets).run(move |cx| {
        init(Some(language(&settings.language)), cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = WindowBounds::centered(None, size(px(1000.), px(680.)), cx);
        let options = WindowOptions {
            window_bounds: Some(bounds),
            window_min_size: Some(size(px(360.), px(420.))),
            // The name of the `.desktop` file, which has the icon for Wayland.
            app_id: Some("easyvocabook".into()),
            #[cfg(target_os = "linux")]
            icon: icon(),
            ..TitleBar::window_options()
        };
        let appearance = settings.appearance;
        gpui_kit::open_window(options, cx, move |window, cx| {
            dialogs::look::apply(appearance, window, cx);
            cx.new(|cx| {
                #[cfg(windows)]
                keep_icons_sharp(window, cx);
                AppView::new(paths, window, cx)
            })
        })
        .detach_and_log_err(cx);
    });
}
