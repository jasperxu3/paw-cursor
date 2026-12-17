//! Cross-platform pure UI/layout logic for PawCursor.
//! All Win32 + GDI+ code lives behind `cfg(windows)` in `src/win`.

pub mod op_events;
pub mod palette;
pub mod preview_center;
pub mod repaint;
pub mod shadow_cache;
pub mod tray_icon;
pub mod tray_retry;
pub mod ui;

#[cfg(windows)]
pub mod win;

pub const APP_VERSION: &str = "v1.4.0";
pub const FEEDBACK_EMAIL: &str = "jasperxu3@gmail.com";
