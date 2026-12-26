//! The menu on the left, and the panel on the right that tells about the program.

use super::{licenses, look, options};
use crate::ui::{app::AppView, assets::logo, bar::icon};
use gpui_kit::{
    AppContext as _, Context, FontWeight, IntoElement, ParentElement as _, Render, Styled as _,
    Window,
    component::{
        Placement, WindowExt as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    div, px,
};
use rust_i18n::t;

const WEBSITE: &str = "https://woofdogtw.github.io/easy-apps/";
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
        let look = item("menu-look", "palette", t!("app.look").into_owned()).on_click({
            let app = app.clone();
            move |_, window, cx| {
                window.close_sheet(cx);
                let _ = app.update(cx, |_, cx| look::open(window, cx));
            }
        });
        let about = item("menu-about", "info", t!("app.about").into_owned()).on_click(
            move |_, window, cx| {
                window.close_sheet(cx);
                let view = cx.new(|_| About);
                window.open_sheet_at(Placement::Right, cx, move |sheet, _, _| {
                    sheet
                        .size(px(350.))
                        .title(t!("app.about").into_owned())
                        .child(view.clone())
                });
            },
        );
        sheet
            .size(px(260.))
            .title(t!("app.name").into_owned())
            .child(v_flex().gap_1().child(sync).child(look).child(about))
    });
}

struct About;

impl Render for About {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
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
        // Those of the crates and icons, which their licenses ask to show.
        let licenses = Button::new("licenses")
            .link()
            .label(t!("app.licenses").into_owned())
            .on_click(|_, window, cx| {
                window.close_sheet(cx);
                licenses::open(window, cx);
            });
        let title = div().text_xl().font_weight(FontWeight::BOLD);
        let copyright = v_flex()
            .child(version.into_owned())
            .child(format!("Copyright \u{a9} 2014-2026 {AUTHOR}"));
        v_flex()
            .w_full()
            .gap_2()
            .pb_4()
            .child(logo(64., window))
            .child(title.child(name.clone().into_owned()))
            .child(copyright)
            .child(t!("app.about_text", name = name).into_owned())
            .child(h_flex().child(website))
            .child(h_flex().child(mail))
            .child(h_flex().child(licenses))
    }
}
