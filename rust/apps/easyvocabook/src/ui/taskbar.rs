//! The icon of the window on Windows.
//!
//! GPUI loads only the picture of 32 pixels, and Windows shrinks that one for the task bar, which
//! blurs it. Here the window gets the pictures that were made for the sizes in use.

use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, PostMessageW, WM_SETICON,
    },
};

/// The number of the icon in `windows/app.rc`.
const ICON: usize = 1;

/// Call again after the scale of the window has changed.
pub fn set_icons(window: &Window) {
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    // The task bar shows the big one with 24 pixels, at a scale of 100%.
    for (kind, size) in [(ICON_SMALL, 16.), (ICON_BIG, 24.)] {
        let size = (size * window.scale_factor()).round() as i32;
        // SAFETY: the name is a number, which is allowed. The icon is never destroyed, so the
        // window can always use it; there are only two for each scale.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            let name = ICON as *const u16;
            let icon = LoadImageW(module, name, IMAGE_ICON, size, size, LR_DEFAULTCOLOR);
            if !icon.is_null() {
                // Posted, as GPUI may be in the middle of something.
                PostMessageW(handle.hwnd.get() as _, WM_SETICON, kind as _, icon as _);
            }
        }
    }
}
