//! The icons in the program: those of the components, our own choice from the same set, and the
//! picture of the program itself.

use gpui_kit::{AssetSource, Img, Result, SharedString, Styled as _, Window, assets, img, px};
use std::borrow::Cow;

assets::icon_assets!(
    Extra,
    [
        ArchiveRestore,
        ArrowDown,
        ArrowUp,
        ArrowUpDown,
        BookOpenText,
        ChartColumn,
        ChevronLeft,
        ChevronRight,
        CircleCheck,
        CircleX,
        CopyPlus,
        Eraser,
        FileText,
        GraduationCap,
        Import,
        LayoutGrid,
        ListChecks,
        ListFilter,
        Palette,
        Pencil,
        Plus,
        RefreshCw,
        Save,
        Search,
        SkipForward,
        SlidersHorizontal,
        TextCursorInput,
        Trash,
        WandSparkles,
        X,
    ]
);

macro_rules! logos {
    ($($size:literal),*) => {
        [$(($size, include_bytes!(concat!("../../images/icon-", $size, ".png")))),*]
    };
}

/// The picture of the program in pixels. The small ones are drawn to fit their size, so they only
/// look sharp if nothing scales them.
const LOGOS: [(u16, &[u8]); 12] = logos![16, 20, 24, 28, 32, 40, 48, 64, 80, 96, 112, 128];

/// The picture of the program, `size` wide before the scale of the window is applied.
pub fn logo(size: f32, window: &Window) -> Img {
    let pixels = (size * window.scale_factor()).round() as u16;
    let (fitting, _) = LOGOS
        .into_iter()
        .find(|(size, _)| *size >= pixels)
        .unwrap_or(LOGOS[LOGOS.len() - 1]);
    img(format!("{LOGO}{fitting}")).size(px(size)).flex_none()
}

const LOGO: &str = "logo/";

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(size) = path.strip_prefix(LOGO) {
            let logo = LOGOS.into_iter().find(|(s, _)| s.to_string() == size);
            return Ok(logo.map(|(_, png)| png.into()));
        }
        match Extra.load(path)? {
            Some(icon) => Ok(Some(icon)),
            None => assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        assets::Assets.list(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::bar::Command;

    #[test]
    fn has_every_icon() {
        let others = [
            "arrow-down",
            "arrow-left",
            "arrow-up",
            "book-open-text",
            "chevron-left",
            "chevron-right",
            "circle-check",
            "circle-x",
            "ellipsis",
            "graduation-cap",
            "info",
            "list-filter",
            "menu",
            "palette",
            "settings",
            "triangle-alert",
            "wand-sparkles",
        ];
        for name in Command::ALL.map(Command::icon_name).iter().chain(&others) {
            let icon = Assets.load(&format!("icons/{name}.svg"));
            assert!(matches!(icon, Ok(Some(_))), "{name}");
        }
        for (size, _) in LOGOS {
            assert!(
                matches!(Assets.load(&format!("{LOGO}{size}")), Ok(Some(_))),
                "{size}"
            );
        }
    }
}
