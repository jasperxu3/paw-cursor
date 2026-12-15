//! WinHTTP-only GitHub Releases check (no external HTTP/TLS crates).

use paw_cursor_core::{parse_releases_json, ReleaseInfo, RELEASES_API_URL};
use std::ptr::null_mut;
use windows_sys::Win32::Networking::WinHttp::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct Handle(*mut core::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
}

/// Blocking GET on a background thread. Returns parsed release entries or a
/// short human-readable error. Never touches UI state directly.
pub fn fetch_releases() -> Result<Vec<ReleaseInfo>, String> {
    let path = RELEASES_API_URL
        .strip_prefix("https://api.github.com")
        .unwrap_or("/repos/jasperxu3/paw-cursor/releases?per_page=20");
    let agent = wide("PawCursor/1.4.0 (Windows)");
    let host = wide("api.github.com");
    let verb = wide("GET");
    let object = wide(path);
    let headers = wide(
        "User-Agent: PawCursor/1.4.0\r\nAccept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n",
    );
    unsafe {
        let session = Handle(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null_mut(),
            null_mut(),
            0,
        ));
        if session.0.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        WinHttpSetTimeouts(session.0, 2500, 2500, 3000, 4000);
        let connect = Handle(WinHttpConnect(
            session.0,
            host.as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ));
        if connect.0.is_null() {
            return Err("WinHttpConnect failed".into());
        }
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            verb.as_ptr(),
            object.as_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            WINHTTP_FLAG_SECURE,
        ));
        if request.0.is_null() {
            return Err("WinHttpOpenRequest failed".into());
        }
        let header_len = (headers.len().saturating_sub(1)) as u32;
        if WinHttpSendRequest(
            request.0,
            headers.as_ptr(),
            header_len,
            null_mut(),
            0,
            0,
            0,
        ) == 0
        {
            return Err("No network or WinHttpSendRequest failed".into());
        }
        if WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err("WinHttpReceiveResponse failed".into());
        }
        let mut status: u32 = 0;
        let mut status_len = 4u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null_mut(),
            &mut status as *mut u32 as *mut core::ffi::c_void,
            &mut status_len,
            null_mut(),
        );
        if status != 0 && status != 200 {
            return Err(format!("GitHub API HTTP {status}"));
        }
        let mut body = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            let mut read: u32 = 0;
            if WinHttpReadData(
                request.0,
                buffer.as_mut_ptr() as *mut core::ffi::c_void,
                buffer.len() as u32,
                &mut read,
            ) == 0
            {
                return Err("WinHttpReadData failed".into());
            }
            if read == 0 {
                break;
            }
            body.extend_from_slice(&buffer[..read as usize]);
            if body.len() > 512 * 1024 {
                return Err("release response too large".into());
            }
        }
        if body.is_empty() {
            return Err("empty release response".into());
        }
        parse_releases_json(&body).map_err(|err| err.to_string())
    }
}
