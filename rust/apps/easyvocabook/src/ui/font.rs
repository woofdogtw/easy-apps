//! The font for Japanese. Chinese and Japanese share characters whose shapes differ, and the font
//! of the system would show those of the language of the user.

use crate::vocab::Language;
use gpui_kit::{App, Global, SharedString, Styled};

/// The usual ones of Windows, then those of Linux. The first one that is there is used.
const JAPANESE: [&str; 10] = [
    "Yu Gothic UI",
    "Meiryo UI",
    "Meiryo",
    "MS UI Gothic",
    "Noto Sans CJK JP",
    "Noto Sans JP",
    "Source Han Sans JP",
    "IPAexGothic",
    "IPAGothic",
    "TakaoGothic",
];

struct Japanese(Option<SharedString>);

impl Global for Japanese {}

pub fn init(cx: &mut App) {
    let names = cx.text_system().all_font_names();
    let found = JAPANESE.into_iter().find(|f| names.iter().any(|n| n == f));
    cx.set_global(Japanese(found.map(Into::into)));
}

pub trait Native: Styled {
    /// Shows text in the language of the book.
    fn native(self, language: Language, cx: &App) -> Self {
        match &cx.global::<Japanese>().0 {
            Some(font) if language == Language::Japanese => self.font_family(font.clone()),
            _ => self,
        }
    }
}

impl<T: Styled> Native for T {}
