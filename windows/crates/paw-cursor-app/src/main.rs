#![windows_subsystem = "windows"]

#[cfg(windows)]
fn main() {
    paw_cursor_app::win::run();
}

#[cfg(not(windows))]
fn main() {
    // Builds and tests on macOS/Linux only exercise the pure UI/core logic.
    eprintln!("PawCursor.exe is a Windows 10/11 x64 application.");
}
