//! The commands, and the bar at the bottom of each pane that offers them.

use super::{Statistics, app::AppView, list::SORTS, text::text};
use gpui_kit::{
    Action, Anchor, AnyElement, App, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, WeakEntity, Window,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};

pub const BAR_HEIGHT: f32 = 46.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    SelectFiles,
    CreateFile,
    Restore,
    DeleteFiles,
    RenameFile,
    EditDescript,
    Backup,
    CancelSelection,
    Create,
    Index,
    Find,
    Practice,
    Sync,
    Sort,
    Import,
    SaveAs,
    ExportCsv,
    Stats,
    CreateAs,
    Delete,
    Modify,
    View,
    Skip,
    Kinds,
    PracticeWeakest,
    ClearPractice,
}

impl Command {
    #[cfg(test)]
    pub const ALL: [Self; 26] = [
        Self::SelectFiles,
        Self::CreateFile,
        Self::Restore,
        Self::DeleteFiles,
        Self::RenameFile,
        Self::EditDescript,
        Self::Backup,
        Self::CancelSelection,
        Self::Create,
        Self::Index,
        Self::Find,
        Self::Practice,
        Self::Sync,
        Self::Sort,
        Self::Import,
        Self::SaveAs,
        Self::ExportCsv,
        Self::Stats,
        Self::CreateAs,
        Self::Delete,
        Self::Modify,
        Self::View,
        Self::Skip,
        Self::Kinds,
        Self::PracticeWeakest,
        Self::ClearPractice,
    ];

    #[cfg(test)]
    pub fn icon_name(self) -> &'static str {
        self.names().1
    }

    /// The key of the texts, and the name of the icon.
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::SelectFiles => ("select_files", "list-checks"),
            Self::CreateFile => ("create_file", "plus"),
            Self::Restore => ("restore", "archive-restore"),
            Self::DeleteFiles => ("delete_files", "trash"),
            Self::RenameFile => ("rename_file", "text-cursor-input"),
            Self::EditDescript => ("edit_descript", "pencil"),
            Self::Backup => ("backup", "save"),
            Self::CancelSelection => ("cancel_selection", "x"),
            Self::Create => ("create", "plus"),
            Self::Index => ("index", "layout-grid"),
            Self::Find => ("find", "search"),
            Self::Practice => ("practice", "graduation-cap"),
            Self::Sync => ("sync", "refresh-cw"),
            Self::Sort => ("sort", "arrow-up-down"),
            Self::Import => ("import", "import"),
            Self::SaveAs => ("save_as", "save"),
            Self::ExportCsv => ("export_csv", "file-text"),
            Self::Stats => ("stats", "chart-column"),
            Self::CreateAs => ("create_as", "copy-plus"),
            Self::Delete => ("delete", "trash"),
            Self::Modify => ("modify", "pencil"),
            Self::View => ("view", "book-open-text"),
            Self::Skip => ("skip", "skip-forward"),
            Self::Kinds => ("kinds", "sliders-horizontal"),
            Self::PracticeWeakest => ("practice_weakest", "graduation-cap"),
            Self::ClearPractice => ("clear_practice", "eraser"),
        }
    }

    pub fn id(self) -> &'static str {
        self.names().0
    }

    pub fn icon(self) -> Icon {
        icon(self.names().1)
    }

    pub fn label(self) -> SharedString {
        text("command", self.names().0).into()
    }

    fn tooltip(self) -> SharedString {
        text("tip", self.names().0).into()
    }
}

/// The menu shows the key of this.
fn action(command: Command) -> Option<Box<dyn Action>> {
    match command {
        Command::Stats => Some(Box::new(Statistics)),
        _ => None,
    }
}

/// An icon of the bundled Lucide set.
pub fn icon(name: &str) -> Icon {
    Icon::empty().path(format!("icons/{name}.svg"))
}

/// A command with the reason why it cannot be used now, if there is one.
#[derive(Debug, Clone)]
pub struct Item {
    pub command: Command,
    pub reason: Option<SharedString>,
}

impl Item {
    pub fn new(command: Command, reason: Option<String>) -> Self {
        Self {
            command,
            reason: reason.map(Into::into),
        }
    }
}

/// The commands of one bar. Those in `more` are only in the menu.
#[derive(Debug, Clone, Default)]
pub struct Items {
    pub main: Vec<Item>,
    pub more: Vec<Item>,
}

impl Items {
    /// Adds commands to a menu.
    pub fn menu_for(
        items: &[Item],
        menu: PopupMenu,
        app: &WeakEntity<AppView>,
        window: &mut Window,
        cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        items.iter().fold(menu, |menu, item| {
            let command = item.command;
            if command == Command::Sort {
                let app = app.clone();
                let (icon, label) = (Some(command.icon()), command.label());
                return menu.submenu_with_icon(icon, label, window, cx, move |menu, _, cx| {
                    sort_menu(menu, &app, cx)
                });
            }
            let app = app.clone();
            let entry = PopupMenuItem::new(command.label())
                .icon(command.icon())
                .disabled(item.reason.is_some())
                .on_click(move |_, window, cx| {
                    let _ = app.update(cx, |app, cx| app.run(command, window, cx));
                });
            menu.item(match action(command) {
                Some(action) => entry.action(action),
                None => entry,
            })
        })
    }
}

/// The ways to sort. The current one shows its direction, and turns it when it is selected again.
fn sort_menu(menu: PopupMenu, app: &WeakEntity<AppView>, cx: &App) -> PopupMenu {
    let order = app
        .upgrade()
        .and_then(|app| Some(app.read(cx).list_page()?.order));
    SORTS.into_iter().fold(menu, |menu, by| {
        let app = app.clone();
        let current = order.filter(|o| o.by == by);
        let entry = PopupMenuItem::new(super::text::sort(by)).on_click(move |_, _, cx| {
            let _ = app.update(cx, |app, cx| app.sort(by, cx));
        });
        menu.item(match current {
            Some(order) => entry.icon(icon(order.arrow())),
            None => entry,
        })
    })
}

/// Which bar shows the labels below its icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    Files,
    Book,
}

pub fn command_bar(
    bar: Bar,
    lead: Option<AnyElement>,
    items: Items,
    expanded: bool,
    cx: &mut Context<AppView>,
) -> impl IntoElement + use<> {
    let name = match bar {
        Bar::Files => "files-more",
        Bar::Book => "book-more",
    };
    let app = cx.entity().downgrade();
    let more = items.more;
    let buttons = items.main.into_iter().map(|item| {
        let command = item.command;
        bar_button(
            command.id(),
            command.icon(),
            command.label(),
            expanded,
            item.reason.clone().unwrap_or_else(|| command.tooltip()),
        )
        .disabled(item.reason.is_some())
        .on_click(cx.listener(move |app, _, window, cx| app.run(command, window, cx)))
    });
    let ellipsis = bar_button(
        name,
        icon("ellipsis"),
        text("app", "more").into(),
        false,
        text("app", "more").into(),
    );
    h_flex()
        .flex_none()
        .key_context("Buttons")
        .min_h(px(BAR_HEIGHT))
        .px_1()
        .justify_end()
        .bg(cx.theme().muted)
        .when_some(lead, |this, lead| this.child(lead))
        .children(buttons.collect::<Vec<_>>())
        .child(if more.is_empty() {
            // Nothing to list, but the labels can still be shown.
            ellipsis
                .on_click(cx.listener(move |app, _, _, cx| {
                    let open = !app.is_expanded(bar);
                    app.expand(open.then_some(bar), cx);
                }))
                .into_any_element()
        } else {
            ellipsis
                .dropdown_menu_with_anchor(Anchor::BottomRight, {
                    let app = app.clone();
                    move |menu, window, cx| Items::menu_for(&more, menu, &app, window, cx)
                })
                .on_open_change(move |open, _, cx| {
                    let open = *open;
                    let _ = app.update(cx, |app, cx| app.expand(open.then_some(bar), cx));
                })
                .into_any_element()
        })
}

fn bar_button(
    id: &'static str,
    icon: Icon,
    label: SharedString,
    expanded: bool,
    tooltip: SharedString,
) -> Button {
    Button::new(id)
        .ghost()
        .accessibility_label(label.clone())
        .tooltip(tooltip)
        .h(px(BAR_HEIGHT))
        .min_w(px(if expanded { 58. } else { 46. }))
        .px_1()
        .child(
            v_flex()
                .items_center()
                .gap(px(2.))
                .child(icon.with_size(px(19.)))
                .when(expanded, |this| {
                    this.child(div().text_xs().whitespace_nowrap().child(label))
                }),
        )
}
