//! Cross-platform pure UI/layout logic for PawCursor.
//! All Win32 + GDI+ code lives behind `cfg(windows)` in `src/win`.

pub mod op_events;
pub mod palette;
pub mod preview_center;
pub mod ui;

#[cfg(windows)]
pub mod win;

pub const APP_VERSION: &str = "v1.4.0";
pub const FEEDBACK_EMAIL: &str = "jasperxu3@gmail.com";
