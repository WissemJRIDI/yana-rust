//! YANA Rust — clean-room Rust reimplementation of a notch Dynamic Island.
//! Fixed-size transparent overlay window; only the inner notch rect
//! animates (spring), so there is no window-resize flicker. All geometry
//! in egui logical points (DPI-correct). Background pollers feed the UI
//! over a channel; the UI thread never shells out.

#![cfg_attr(windows, windows_subsystem = "windows")]
mod app;
mod i18n;
mod model;
mod platform;
mod settings;
#[cfg(any(windows, target_os = "macos"))]
mod tray;
#[cfg(not(any(windows, target_os = "macos")))]
mod tray {
    pub enum TrayAction {
        Open,
        Settings,
        Quit,
    }
    pub struct Tray;
    impl Tray {
        pub fn new() -> Option<Self> {
            None
        }
        pub fn poll(&self) -> Option<TrayAction> {
            None
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("YANA Rust")
            .with_inner_size([780.0, 560.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_taskbar(false),
        ..Default::default()
    };
    eframe::run_native(
        "YANA Rust",
        options,
        Box::new(|_cc| Ok(Box::new(app::YanaApp::new()))),
    )
}
