//! The licenses of what the program is built from, which those licenses ask to show. The list is
//! `licenses/licenses.json` of the workspace, see the README there; `build.rs` packs it in.

use flate2::read::GzDecoder;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle, Window,
    base::TestSupportExt as _,
    component::{
        ActiveTheme as _, WindowExt as _,
        button::{Button, ButtonVariants as _},
        dialog::DialogId,
        h_flex,
        scroll::ScrollableElement as _,
        v_flex,
    },
    div, px, uniform_list,
};
use rust_i18n::t;
use serde::Deserialize;
use std::{io::Read as _, ops::Range};

const DATA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/licenses.json.gz"));
const ROW_HEIGHT: f32 = 48.;

#[derive(Deserialize)]
struct Data {
    crates: Vec<Crate>,
    texts: Vec<String>,
}

#[derive(Deserialize)]
struct Crate {
    name: String,
    version: String,
    /// Where its source is. Some licenses ask to tell that.
    url: String,
    licenses: Vec<License>,
    /// The programs and systems that have it, like `easyvocabook/linux`.
    #[serde(rename = "in")]
    used_in: Vec<String>,
}

#[derive(Deserialize)]
struct License {
    name: String,
    /// In `texts`.
    text: usize,
}

fn json() -> Vec<u8> {
    let mut json = Vec::new();
    GzDecoder::new(DATA)
        .read_to_end(&mut json)
        .expect("packed by build.rs");
    json
}

/// What this program on this system is built from.
fn load() -> Data {
    let mut data: Data = serde_json::from_slice(&json()).expect("written by tools/licenses.py");
    let system = if cfg!(windows) { "windows" } else { "linux" };
    let here = format!("{}/{system}", env!("CARGO_PKG_NAME"));
    data.crates.retain(|c| c.used_in.contains(&here));
    data
}

struct Licenses {
    data: Data,
    dialog: Option<DialogId>,
    list: UniformListScrollHandle,
    /// The crate whose licenses are shown instead of the list, in `data.crates`.
    shown: Option<usize>,
    texts: ScrollHandle,
}

pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|_| Licenses {
        data: load(),
        dialog: None,
        list: UniformListScrollHandle::new(),
        shown: None,
        texts: ScrollHandle::new(),
    });
    let dialog = view.clone();
    let id = window.open_dialog(cx, move |dialog_box, _, cx| {
        let back = dialog.clone();
        dialog_box
            .title(dialog.read(cx).title())
            .w(px(600.))
            .overlay_closable(false)
            .close_button(false)
            .child(dialog.clone())
            // Escape goes back to the list first.
            .on_cancel(move |_, _, cx| !back.update(cx, |view, cx| view.back(cx)))
    });
    view.update(cx, |view, _| view.dialog = Some(id));
}

impl Licenses {
    fn title(&self) -> String {
        match self.shown {
            Some(i) => {
                let shown = &self.data.crates[i];
                format!("{} {}", shown.name, shown.version)
            }
            None => t!("app.licenses").into_owned(),
        }
    }

    fn show(&mut self, i: usize, cx: &mut Context<Self>) {
        self.shown = Some(i);
        self.texts.set_offset(Default::default());
        cx.notify();
    }

    /// Returns whether there was a list to go back to.
    fn back(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        self.shown.take().is_some()
    }

    fn render_list(&self, room: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let render = cx.processor(|view: &mut Self, range: Range<usize>, _, cx| {
            range.map(|i| view.render_row(i, cx)).collect::<Vec<_>>()
        });
        let rows = uniform_list("licenses", self.data.crates.len(), render);
        div()
            .w_full()
            .h(room)
            .child(rows.track_scroll(&self.list).size_full())
            .vertical_scrollbar(&self.list)
            .into_any_element()
    }

    fn render_row(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let item = &self.data.crates[i];
        // A crate can have many files under the same license with other copyrights.
        let mut names: Vec<&str> = Vec::new();
        for license in &item.licenses {
            if !names.contains(&license.name.as_str()) {
                names.push(&license.name);
            }
        }
        let (muted, hover) = (cx.theme().muted_foreground, cx.theme().secondary_hover);
        let name = div()
            .min_w_0()
            .truncate()
            .font_weight(FontWeight::SEMIBOLD)
            .child(item.name.clone());
        let version = div()
            .flex_none()
            .text_color(muted)
            .child(item.version.clone());
        v_flex()
            .id(("crate", i))
            .test_support()
            .w_full()
            .h(px(ROW_HEIGHT))
            .px_2()
            .mr(px(14.))
            .justify_center()
            .border_b_1()
            .border_color(cx.theme().border)
            .cursor_pointer()
            .hover(move |this| this.bg(hover))
            .on_click(cx.listener(move |view, _, _, cx| view.show(i, cx)))
            .child(h_flex().gap_2().child(name).child(version))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .truncate()
                    .child(names.join(", ")),
            )
            .into_any_element()
    }

    fn render_texts(&self, i: usize, room: Pixels) -> AnyElement {
        let item = &self.data.crates[i];
        let link = (!item.url.is_empty()).then(|| {
            let url = item.url.clone();
            let button = Button::new("crate-url")
                .link()
                .label(url.clone())
                .on_click(move |_, _, cx| cx.open_url(&url));
            h_flex().child(button)
        });
        let texts = item.licenses.iter().map(|license| {
            v_flex()
                .gap_2()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(license.name.clone()),
                )
                .child(div().text_xs().child(self.data.texts[license.text].clone()))
        });
        div()
            .w_full()
            .child(
                div()
                    .id("license-texts")
                    .max_h(room)
                    .overflow_y_scroll()
                    .track_scroll(&self.texts)
                    .child(v_flex().pr(px(14.)).gap_4().children(link).children(texts)),
            )
            .vertical_scrollbar(&self.texts)
            .into_any_element()
    }
}

impl Render for Licenses {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The title, the buttons, and the space around the dialog.
        let room = (window.viewport_size().height - px(200.)).max(px(120.));
        let body = match self.shown {
            Some(i) => self.render_texts(i, room),
            None => self.render_list(room, cx),
        };
        let back = self.shown.map(|_| {
            Button::new("licenses-back")
                .label(t!("button.back").into_owned())
                .on_click(cx.listener(|view, _, _, cx| {
                    view.back(cx);
                }))
        });
        let close = Button::new("licenses-close")
            .label(t!("button.close").into_owned())
            .on_click(cx.listener(|view, _, window, cx| {
                if let Some(id) = view.dialog {
                    window.close_dialog_by_id(id, cx);
                }
            }));
        v_flex().w_full().gap_3().text_sm().child(body).child(
            h_flex()
                .w_full()
                .pt_1()
                .gap_2()
                .justify_end()
                .children(back)
                .child(close),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest as _, Sha256};
    use std::fs;

    /// The same as `lock_fingerprint` of tools/licenses.py.
    fn lock_fingerprint() -> String {
        let lock =
            fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock")).unwrap();
        let mut lines: Vec<_> = lock
            .split("[[package]]")
            .skip(1)
            .filter(|block| block.lines().any(|l| l.starts_with("source = ")))
            .map(|block| {
                let field = |key: &str| {
                    let prefix = format!("{key} = \"");
                    let line = block.lines().find_map(|l| l.strip_prefix(&prefix)).unwrap();
                    line.trim_end_matches('"').to_owned()
                };
                format!("{} {}", field("name"), field("version"))
            })
            .collect();
        lines.sort();
        let digest = Sha256::digest(lines.join("\n"));
        digest.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn is_up_to_date() {
        let data: serde_json::Value = serde_json::from_slice(&json()).unwrap();
        assert_eq!(
            data["lock"].as_str().unwrap(),
            lock_fingerprint(),
            "the crates have changed: run tools/licenses.py, see licenses/README.md"
        );
    }

    #[test]
    fn has_every_text() {
        let data = load();
        assert!(data.crates.iter().any(|c| c.name == "gpui"));
        assert!(data.crates.iter().any(|c| c.name == "Lucide"));
        for item in &data.crates {
            assert!(!item.licenses.is_empty(), "{}", item.name);
            for license in &item.licenses {
                assert!(!data.texts[license.text].is_empty(), "{}", item.name);
            }
        }
    }
}
