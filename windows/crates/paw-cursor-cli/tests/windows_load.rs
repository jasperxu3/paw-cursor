#![cfg(windows)]

use paw_cursor_core::{export_theme_to_dir, verify_ani, CursorScale, ThemeCatalog};
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Graphics::Gdi::DeleteObject;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyCursor, GetIconInfo, LoadCursorFromFileW, LoadImageW, ICONINFO, IMAGE_CURSOR,
    LR_LOADFROMFILE,
};

fn temp_dir(name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "paw-cursor-cli-winload-{name}-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn is_no_desktop_error(code: u32) -> bool {
    // Access denied / invalid handle / GDI resource / not supported / invalid
    // window handle: seen when tests run without an interactive desktop.
    matches!(code, 5 | 6 | 8 | 50 | 1400 | 1406)
}

fn destroy_icon_info(info: &ICONINFO) {
    unsafe {
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
    }
}

fn verify_loadable(path: &Path, expected_hotspots: &[u32], expect_cursor: bool) {
    let path_w = wide(&path.to_string_lossy());
    let handle = unsafe { LoadImageW(null_mut(), path_w.as_ptr(), IMAGE_CURSOR, 0, 0, LR_LOADFROMFILE) };
    let handle = if handle.is_null() {
        let err = unsafe { GetLastError() };
        if path.extension().and_then(|e| e.to_str()) == Some("ani") {
            // LoadImageW may reject .ani on some systems; LoadCursorFromFileW
            // is the documented loader for animated cursors. Try it before
            // declaring the file invalid.
            let fallback = unsafe { LoadCursorFromFileW(path_w.as_ptr()) };
            if !fallback.is_null() {
                println!(
                    "note: LoadImageW returned error {err} for {}, LoadCursorFromFileW accepted it",
                    path.display()
                );
                fallback
            } else {
                let fallback_err = unsafe { GetLastError() };
                if is_no_desktop_error(err) || is_no_desktop_error(fallback_err) {
                    println!(
                        "note: skipping {} load check without an interactive desktop (LoadImageW error {err}, LoadCursorFromFileW error {fallback_err})",
                        path.display()
                    );
                    return;
                }
                panic!(
                    "LoadImageW/LoadCursorFromFileW failed for {}: LoadImageW error {err}, fallback error {fallback_err}",
                    path.display()
                );
            }
        } else if is_no_desktop_error(err) {
            println!(
                "note: skipping {} load check without an interactive desktop (LoadImageW error {err})",
                path.display()
            );
            return;
        } else {
            panic!(
                "LoadImageW failed for {} with Windows error {err}",
                path.display()
            );
        }
    } else {
        handle
    };

    let mut info: ICONINFO = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetIconInfo(handle, &mut info) };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        unsafe {
            DestroyCursor(handle);
        }
        if is_no_desktop_error(err) {
            println!(
                "note: skipping GetIconInfo check for {} without an interactive desktop (error {err})",
                path.display()
            );
            return;
        }
        panic!("GetIconInfo failed for {} with error {err}", path.display());
    }
    assert_eq!(info.fIcon, if expect_cursor { 0 } else { 1 });
    assert!(
        expected_hotspots.contains(&info.xHotspot) && expected_hotspots.contains(&info.yHotspot),
        "unexpected hotspot ({}, {}) for {}; expected one of {:?}",
        info.xHotspot,
        info.yHotspot,
        path.display(),
        expected_hotspots
    );
    destroy_icon_info(&info);
    unsafe {
        DestroyCursor(handle);
    }
}

#[test]
fn exported_cursors_and_ani_load_via_win32_without_touching_registry() {
    let out = temp_dir("orange");
    let theme = ThemeCatalog::builtin()
        .find("orange")
        .expect("orange builtin")
        .clone();
    export_theme_to_dir(&theme, CursorScale::default(), &out).unwrap();
    let wait_info = verify_ani(&fs::read(out.join("wait.ani")).unwrap()).unwrap();
    assert_eq!(wait_info.frame_count, 24);
    assert_eq!(wait_info.default_rate, 3);

    // Orange arrow hotspot is (10, 10) on the 32-point grid. Depending on the
    // selected system cursor size LoadImage may pick 32/48/64/96 px entries.
    verify_loadable(
        &out.join("arrow.cur"),
        &[10, 15, 20, 30],
        true,
    );
    // Wait hotspot is (16, 16), ANI frames hold 32/48/64 px entries.
    verify_loadable(&out.join("wait.ani"), &[16, 24, 32], true);
    let _ = fs::remove_dir_all(out);
}
