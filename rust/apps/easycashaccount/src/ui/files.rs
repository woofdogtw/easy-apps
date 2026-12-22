//! The pane on the left: the database files.

use super::{
    app::AppView,
    bar::{Bar, Command, Item, Items, command_bar, icon},
    text,
};
use crate::ledger::{
    Access,
    files::{self, DbFile},
};
use gpui_kit::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window,
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        checkbox::Checkbox,
        h_flex,
        menu::ContextMenuExt as _,
        notification::Notification,
        progress::Progress,
        scroll::ScrollableElement as _,
        v_flex,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};
use rust_i18n::t;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

/// How often the numbers of running work are refreshed.
pub const TICK: Duration = Duration::from_millis(100);

#[derive(Default)]
pub struct Files {
    /// `None` until everything has been read for the first time.
    pub rows: Option<Vec<DbFile>>,
    /// The files picked while several can be selected.
    pub picked: Option<BTreeSet<PathBuf>>,
    /// Where a range selected with Shift starts.
    anchor: Option<PathBuf>,
    done: Arc<AtomicUsize>,
    total: Arc<AtomicUsize>,
    scroll: ScrollHandle,
}

impl Files {
    pub fn rows(&self) -> &[DbFile] {
        self.rows.as_deref().unwrap_or_default()
    }

    pub fn get(&self, path: &Path) -> Option<&DbFile> {
        self.rows().iter().find(|f| f.path == path)
    }
}

impl AppView {
    /// Reads the folder again. `select` is opened afterwards.
    pub fn reload_files(
        &mut self,
        select: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = self.paths.databases.clone();
        let (done, total) = (self.files.done.clone(), self.files.total.clone());
        let work = cx.background_executor().spawn(async move {
            files::list(&folder, |n, all| {
                done.store(n, Ordering::Relaxed);
                total.store(all, Ordering::Relaxed);
            })
        });
        cx.spawn(async move |app, cx| {
            let loading = |app: &mut Self, cx: &mut Context<Self>| {
                cx.notify();
                app.files.rows.is_none()
            };
            while app.update(cx, loading).unwrap_or_default() {
                cx.background_executor().timer(TICK).await;
            }
        })
        .detach();
        cx.spawn_in(window, async move |app, cx| {
            let result = work.await;
            let _ = app.update_in(cx, |app, window, cx| {
                let listing = result.unwrap_or_else(|e| {
                    let message = t!("files.list_failed", error = text::error(&e));
                    window.push_notification(Notification::error(message.into_owned()), cx);
                    files::Listing::default()
                });
                for (name, error) in &listing.failed {
                    let message = t!("files.failed", name = name, error = text::error(error));
                    window.push_notification(
                        Notification::error(message.into_owned()).autohide(false),
                        cx,
                    );
                }
                app.show_files(listing.files, select, window, cx);
            });
        })
        .detach();
    }

    fn show_files(
        &mut self,
        rows: Vec<DbFile>,
        select: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.files.rows = Some(rows);
        if let Some(picked) = &mut self.files.picked {
            let rows = self.files.rows.as_deref().unwrap_or_default();
            picked.retain(|p| rows.iter().any(|f| f.path == *p));
        }
        let open = self.book.as_ref().map(|b| b.file.path.clone());
        match (select, open) {
            (Some(path), _) => self.open_file(&path, window, cx),
            (None, Some(path)) => match self.files.get(&path).cloned() {
                Some(file) => self.refresh_book_file(file),
                None => self.close_book(window, cx),
            },
            (None, None) => {}
        }
        cx.notify();
    }

    /// The files that a command applies to: the picked ones, or the open one.
    pub fn target_files(&self) -> Vec<DbFile> {
        match (&self.files.picked, &self.book) {
            (Some(picked), _) => picked
                .iter()
                .filter_map(|p| self.files.get(p).cloned())
                .collect(),
            (None, Some(book)) => vec![book.file.clone()],
            (None, None) => Vec::new(),
        }
    }

    fn click_file(
        &mut self,
        path: &Path,
        event: &ClickEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = event.modifiers();
        let open = self.book.as_ref().map(|b| b.file.path.clone());
        if (keys.secondary(cx) || keys.shift) && self.files.picked.is_none() {
            // Like everywhere else, the open file is part of the selection.
            self.files.picked = Some(open.clone().into_iter().collect());
            self.files.anchor = open;
        }
        let Files {
            rows: Some(rows),
            picked: Some(picked),
            anchor,
            ..
        } = &mut self.files
        else {
            return self.open_file(path, w, cx);
        };
        let place = |path: &Path| rows.iter().position(|f| f.path == path);
        let from = anchor.as_deref().and_then(place);
        match (keys.shift, from, place(path)) {
            (true, Some(from), Some(to)) => {
                let range = from.min(to)..=from.max(to);
                *picked = rows[range].iter().map(|f| f.path.clone()).collect();
            }
            _ => {
                if !picked.remove(path) {
                    picked.insert(path.into());
                }
                *anchor = Some(path.into());
            }
        }
        cx.notify();
    }

    pub fn pick_files(&mut self, on: bool, cx: &mut Context<Self>) {
        self.files.picked = on.then(BTreeSet::new);
        self.files.anchor = None;
        cx.notify();
    }

    fn file_items(&self) -> Items {
        let loading = || Some(t!("reason.loading").into_owned());
        let Some(rows) = &self.files.rows else {
            let commands = [Command::SelectFiles, Command::CreateFile, Command::Restore];
            return Items {
                main: commands.map(|c| Item::new(c, loading())).into(),
                more: Vec::new(),
            };
        };
        if let Some(picked) = &self.files.picked {
            let reason = || {
                picked
                    .is_empty()
                    .then(|| t!("reason.nothing_picked").into_owned())
            };
            return Items {
                main: vec![
                    Item::new(Command::DeleteFiles, reason()),
                    Item::new(Command::Backup, reason()),
                    Item::new(Command::CancelSelection, None),
                ],
                more: Vec::new(),
            };
        }
        let none = rows.is_empty().then(|| t!("reason.no_files").into_owned());
        Items {
            main: vec![
                Item::new(Command::SelectFiles, none),
                Item::new(Command::CreateFile, None),
                Item::new(Command::Restore, None),
            ],
            more: self.open_file_items(),
        }
    }

    /// The commands for the open file.
    fn open_file_items(&self) -> Vec<Item> {
        let Some(book) = &self.book else {
            return Vec::new();
        };
        let read_only = (book.file.info.access() != Access::ReadWrite)
            .then(|| t!("reason.read_only").into_owned());
        vec![
            Item::new(Command::DeleteFiles, None),
            Item::new(Command::RenameFile, None),
            Item::new(Command::EditDescript, read_only),
            Item::new(Command::Backup, None),
        ]
    }

    pub fn render_files(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let items = self.file_items();
        let body = match &self.files.rows {
            None => self.render_files_loading(cx),
            Some(rows) if rows.is_empty() => render_no_files(cx),
            Some(rows) => {
                let rows: Vec<_> = rows.iter().map(|f| self.render_file(f, cx)).collect();
                div()
                    .id("files")
                    .role(Role::ListBox)
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.files.scroll)
                    .children(rows)
                    .into_any_element()
            }
        };
        let lead = self.files.picked.as_ref().map(|picked| {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .pl_1()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .child(t!("files.picked", count = picked.len()).into_owned())
                .into_any_element()
        });
        let expanded = self.is_expanded(Bar::Files);
        v_flex()
            .size_full()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(body)
                    .vertical_scrollbar(&self.files.scroll),
            )
            .child(command_bar(Bar::Files, lead, items, expanded, cx))
            .into_any_element()
    }

    fn render_files_loading(&self, cx: &Context<Self>) -> AnyElement {
        let done = self.files.done.load(Ordering::Relaxed);
        let total = self.files.total.load(Ordering::Relaxed);
        v_flex()
            .child(Progress::new("files-loading").loading(true).h(px(3.)))
            .child(
                div()
                    .p_3()
                    .text_color(cx.theme().muted_foreground)
                    .child(t!("files.loading", done = done, total = total).into_owned()),
            )
            .into_any_element()
    }

    fn render_file(&self, file: &DbFile, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let access = file.info.access();
        let picked = self.files.picked.as_ref().map(|p| p.contains(&file.path));
        let open = self.book.as_ref().is_some_and(|b| b.file.path == file.path);
        // The column fills the window when it is narrow, and then no file is open.
        let active = picked.unwrap_or(open);
        let (title, note) = if access == Access::TooNew {
            (file.name.clone(), t!("files.needs_update").into_owned())
        } else {
            (text::descript(&file.info.descript), file.name.clone())
        };
        let mark = match access {
            Access::ReadWrite => None,
            Access::ReadOnly => Some(icon("lock")),
            Access::TooNew => Some(icon("triangle-alert").text_color(theme.warning)),
        };
        let hover = theme.list_hover;
        let app = cx.entity();
        let path = file.path.clone();
        let menu_path = file.path.clone();
        h_flex()
            .id(SharedString::from(format!("file:{}", file.name)))
            .test_support()
            .role(Role::ListBoxOption)
            .aria_label(title.clone())
            .aria_selected(active)
            .w_full()
            .gap_2()
            .px(px(10.))
            .py(px(6.))
            .border_l_3()
            .cursor_pointer()
            .map(|this| {
                if active {
                    this.bg(theme.list_active)
                        .border_color(theme.list_active_border)
                } else {
                    this.hover(move |this| this.bg(hover))
                }
            })
            .when_some(picked, |this, picked| {
                // The row handles the click; the box only shows the state.
                this.child(Checkbox::new("picked").checked(picked).tab_stop(false))
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        h_flex()
                            .gap_1()
                            .text_base()
                            .children(mark)
                            .child(div().min_w_0().truncate().child(title)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(theme.muted_foreground)
                            .child(note),
                    ),
            )
            .on_click(
                cx.listener(move |app, event, window, cx| app.click_file(&path, event, window, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |app, _, window, cx| {
                    if app.files.picked.is_none() && app.wide {
                        app.open_file(&menu_path, window, cx);
                    }
                }),
            )
            .context_menu(move |menu, _, cx| {
                let view = app.read(cx);
                let items = match &view.files.picked {
                    Some(_) => view.file_items().main,
                    None => view.open_file_items(),
                };
                Items::menu_for(&items, menu, app.downgrade())
            })
            .into_any_element()
    }
}

fn render_no_files(cx: &mut Context<AppView>) -> AnyElement {
    let button = |id: &'static str, command: Command| {
        Button::new(id)
            .label(command.label())
            .icon(command.icon())
            .on_click(cx.listener(move |app, _, window, cx| app.run(command, window, cx)))
    };
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_3()
        .p_4()
        .child(icon("database").size_8())
        .child(div().text_base().child(t!("files.empty").into_owned()))
        .child(
            div()
                .text_center()
                .text_color(cx.theme().muted_foreground)
                .child(t!("files.empty_hint").into_owned()),
        )
        .child(
            h_flex()
                .gap_2()
                .child(button("empty-create", Command::CreateFile).primary())
                .child(button("empty-restore", Command::Restore)),
        )
        .into_any_element()
}
