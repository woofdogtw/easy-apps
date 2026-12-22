//! Asks where to keep passwords when the system has no place for them.

use super::{Form, Work, frame, note, notify_error, notify_success, options::radios, start};
use crate::{
    sync::secret::{Failure, Place, Secrets},
    ui::app::AppView,
};
use gpui_kit::{
    ClipboardItem, Context, IntoElement, ParentElement as _, Render, Styled as _, Window,
    component::{ActiveTheme as _, alert::Alert, button::Button, button::ButtonVariant, h_flex},
    div,
};
use rust_i18n::t;
use std::fs;

const PLACES: [Place; 3] = [Place::System, Place::File, Place::Session];

struct Keyring {
    work: Work,
    secrets: Secrets,
    place: Place,
    command: Option<&'static str>,
    /// The user wants another place, as opposed to the program not finding the keyring.
    changing: bool,
}

pub fn open(app: &AppView, window: &mut Window, cx: &mut Context<AppView>) {
    let (secrets, place) = (app.secrets.clone(), app.settings.sync.secrets);
    let work = Work::new(cx);
    super::show(window, cx, |_, _| Keyring {
        work,
        secrets,
        place,
        changing: place != Place::System,
        command: install_command(&fs::read_to_string("/etc/os-release").unwrap_or_default()),
    });
}

/// Changes the saved passwords in the background, and asks what to do if there is no place for
/// them.
pub fn keep(
    app: &AppView,
    window: &mut Window,
    cx: &mut Context<AppView>,
    job: impl FnOnce(&Secrets, Place) -> Result<(), Failure> + Send + 'static,
    done: impl FnOnce(&mut AppView, &mut Window, &mut Context<AppView>) + 'static,
) {
    let (secrets, place) = (app.secrets.clone(), app.settings.sync.secrets);
    let saving = cx
        .background_executor()
        .spawn(async move { job(&secrets, place) });
    cx.spawn_in(window, async move |app, cx| {
        let result = saving.await;
        let _ = app.update_in(cx, |app, window, cx| match result {
            Ok(()) => done(app, window, cx),
            Err(Failure::Missing(_)) => open(app, window, cx),
            Err(Failure::Refused(e)) => {
                let message = t!("options.secret_failed", error = e);
                notify_error(message.into_owned(), window, cx);
            }
        });
    })
    .detach();
}

/// How to install a keyring on this distribution.
fn install_command(os_release: &str) -> Option<&'static str> {
    let value = |key: &str| {
        let mut lines = os_release.lines();
        let value = lines.find_map(|l| l.strip_prefix(key)?.strip_prefix('='))?;
        Some(value.trim_matches(['"', '\'']))
    };
    // Derived distributions name the ones that they are based on.
    let names = [value("ID"), value("ID_LIKE")].into_iter().flatten();
    names
        .flat_map(str::split_whitespace)
        .find_map(|name| match name {
            "debian" | "ubuntu" => Some("sudo apt install gnome-keyring"),
            "fedora" | "rhel" => Some("sudo dnf install gnome-keyring"),
            "arch" => Some("sudo pacman -S gnome-keyring"),
            _ => None,
        })
}

impl Form for Keyring {
    fn work(&self) -> &Work {
        &self.work
    }

    fn work_mut(&mut self) -> &mut Work {
        &mut self.work
    }

    fn title(&self) -> String {
        if self.changing {
            t!("keyring.title_change").into_owned()
        } else {
            t!("keyring.title").into_owned()
        }
    }

    fn button(&self) -> Option<(String, ButtonVariant)> {
        let label = match self.place {
            Place::System => t!("book.retry"),
            Place::File | Place::Session => t!("button.ok"),
        };
        Some((label.into_owned(), ButtonVariant::Primary))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (place, secrets) = (self.place, self.secrets.clone());
        let job = move |_: &_, _: &_| Ok(secrets.move_to(place));
        start(self, 0, window, cx, job, move |form, result, window, cx| {
            match result {
                Ok(()) => {}
                Err(Failure::Missing(_)) => {
                    form.work.error = Some(t!("keyring.still_missing").into_owned());
                    return;
                }
                Err(Failure::Refused(e)) => {
                    form.work.error = Some(t!("options.secret_failed", error = e).into_owned());
                    return;
                }
            }
            let _ = form.work.app.update(cx, |app, cx| {
                app.settings.sync.secrets = place;
                app.save_settings(window, cx);
            });
            form.work.close(window, cx);
            let message = match place {
                Place::System => t!("keyring.in_system"),
                Place::File => t!("keyring.in_file"),
                Place::Session => t!("keyring.in_session"),
            };
            notify_success(message.into_owned(), window, cx);
        });
    }
}

impl Render for Keyring {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let labels = [
            t!("keyring.install"),
            t!("keyring.file"),
            t!("keyring.session"),
        ];
        let choice = radios("keyring", labels.map(|l| l.into_owned()).into())
            .selected_index(PLACES.iter().position(|p| *p == self.place))
            .disabled(self.work.is_running())
            .on_change(cx.listener(|form, i: &usize, _, cx| {
                form.place = PLACES[*i];
                form.work.error = None;
                cx.notify();
            }));
        let mut fields = vec![choice.into_any_element()];
        if !self.changing {
            let text = t!("keyring.text").into_owned();
            fields.insert(0, div().child(text).into_any_element());
        }
        match (self.place, self.command) {
            (Place::System, Some(command)) => {
                let copy = Button::new("keyring-copy")
                    .label(t!("keyring.copy").into_owned())
                    .on_click(|_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(command.into()));
                    });
                let font = cx.theme().mono_font_family.clone();
                fields.push(note(t!("keyring.run").into_owned(), cx));
                fields.push(
                    h_flex()
                        .w_full()
                        .gap_2()
                        .child(div().flex_1().font_family(font).child(command))
                        .child(copy)
                        .into_any_element(),
                );
                fields.push(note(t!("keyring.then").into_owned(), cx));
            }
            (Place::System, None) => {
                fields.push(note(t!("keyring.other").into_owned(), cx));
            }
            (Place::File, _) => {
                let warning = t!("keyring.file_warning").into_owned();
                fields.push(Alert::warning("keyring-warning", warning).into_any_element());
            }
            (Place::Session, _) => {}
        }
        frame(self, fields, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_common_distributions() {
        let command = |text| install_command(text).unwrap_or("-");
        assert!(command("NAME=Ubuntu\nID=ubuntu\nID_LIKE=debian").contains("apt"));
        assert!(command("ID=linuxmint\nID_LIKE=\"ubuntu debian\"").contains("apt"));
        assert!(command("ID=\"fedora\"").contains("dnf"));
        assert!(command("ID=manjaro\nID_LIKE=arch").contains("pacman"));
        assert_eq!(command("ID=nixos"), "-");
        assert_eq!(command(""), "-");
    }
}
