//! The menu on the left, and the About dialog.

use super::{Form, Work, frame, options};
use crate::ui::{app::AppView, assets::logo, bar::icon};
use gpui_kit::{
    Context, FontWeight, IntoElement, ParentElement as _, Render, Styled as _, Window,
    component::{
        Placement, WindowExt as _,
        button::{Button, ButtonVariant, ButtonVariants as _},
        h_flex, v_flex,
    },
    div, px,
};
use rust_i18n::t;

const WEBSITE: &str = "https://github.com/woofdogtw/easyhealthrecord";
const AUTHOR: &str = "Chien-Hong Chan";
const MAIL: &str = "woofdogtw@hotmail.com";

pub fn open(window: &mut Window, cx: &mut Context<AppView>) {
    let app = cx.weak_entity();
    window.open_sheet_at(Placement::Left, cx, move |sheet, _, _| {
        let app = app.clone();
        let item = |id, name, label: String| {
            Button::new(id)
                .ghost()
                .w_full()
                .accessibility_label(label.clone())
                .child(h_flex().w_full().gap_3().child(icon(name)).child(label))
        };
        let sync = item("menu-sync", "settings", t!("app.sync_options").into_owned()).on_click({
            let app = app.clone();
            move |_, window, cx| {
                window.close_sheet(cx);
                let _ = app.update(cx, |app, cx| options::open(app, window, cx));
            }
        });
        let about = item("menu-about", "info", t!("app.about").into_owned()).on_click(
            move |_, window, cx| {
                window.close_sheet(cx);
                let _ = app.update(cx, |_, cx| {
                    let work = Work::new(cx);
                    super::show(window, cx, |_, _| About { work });
                });
            },
        );
        sheet
            .size(px(260.))
            .title(t!("app.name").into_owned())
            .child(v_flex().gap_1().child(sync).child(about))
    });
}

struct About {
    work: Work,
}

impl Form for About {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        t!("app.about").into_owned()
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        None
    }

    fn submit(&mut self, _: &mut Window, _: &mut Context<Self>) {}
}

impl Render for About {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = t!("app.name");
        let version = t!("app.version", version = env!("CARGO_PKG_VERSION"));
        let website = Button::new("website")
            .link()
            .label(t!("app.website").into_owned())
            .on_click(|_, _, cx| cx.open_url(WEBSITE));
        // The address is visible for those who have no program for mails.
        let mail = Button::new("mail")
            .link()
            .label(t!("app.mail").into_owned())
            .tooltip(MAIL)
            .on_click(|_, _, cx| cx.open_url(&format!("mailto:{MAIL}")));
        let title = div().text_xl().font_weight(FontWeight::BOLD);
        let copyright = v_flex()
            .child(version.into_owned())
            .child(format!("Copyright \u{a9} 2014-2026 {AUTHOR}"));
        let text = v_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(title.child(name.clone().into_owned()))
            .child(copyright)
            .child(t!("app.about_text", name = name).into_owned())
            .child(h_flex().child(website))
            .child(h_flex().child(mail));
        let content = h_flex()
            .items_start()
            .gap_4()
            .child(logo(64., window))
            .child(text);
        frame(self, vec![content.into_any_element()], cx)
    }
}
