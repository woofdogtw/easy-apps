// Release builds must not open a console window on Windows.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    easyvocabook::ui::run();
}
