//! Append-only diagnostic log for apply/restore failures.
//!
//! Path: `<data_root>/logs/paw-cursor.log`
//! (`%LOCALAPPDATA%\PawCursor\logs\paw-cursor.log` in production).
//! When the next line would push the file past 256 KiB it is rotated to
//! `paw-cursor.log.1`; only one old file is kept. Logging is strictly
//! best-effort and never affects cursor operations.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const LOG_DIR_NAME: &str = "logs";
pub const LOG_FILE_NAME: &str = "paw-cursor.log";
pub const LOG_MAX_BYTES: u64 = 256 * 1024;

pub fn default_data_root() -> PathBuf {
    if let Ok(value) = std::env::var("PAW_CURSOR_DATA_DIR") {
        if !value.trim().is_empty() {
            return PathBuf::from(value);
        }
    }
    if let Ok(value) = std::env::var("LOCALAPPDATA") {
        if !value.trim().is_empty() {
            return PathBuf::from(value).join("PawCursor");
        }
    }
    std::env::temp_dir().join("PawCursor")
}

pub fn log_path(root: &Path) -> PathBuf {
    root.join(LOG_DIR_NAME).join(LOG_FILE_NAME)
}

pub fn rotated_log_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".1");
    PathBuf::from(name)
}

/// Append one line to `<root>/logs/paw-cursor.log`, ignoring all I/O errors.
pub fn append_log(root: &Path, line: &str) {
    let path = log_path(root);
    let _ = append_log_at(&path, line);
}

pub fn append_log_at(path: &Path, line: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let payload = format!(
        "{} {}\n",
        timestamp_utc_now(),
        line.trim_end_matches(['\r', '\n'])
    )
    .into_bytes();
    if let Ok(meta) = fs::metadata(path) {
        if meta.len() > 0 && meta.len().saturating_add(payload.len() as u64) > LOG_MAX_BYTES {
            let rotated = rotated_log_path(path);
            let _ = fs::remove_file(&rotated);
            let _ = fs::rename(path, &rotated);
        }
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(&payload)?;
    Ok(())
}

pub fn escape_log_field(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

pub fn append_simple(root: &Path, op: &str, phase: &str, status: Option<&str>, extra: &str) {
    let status_part = match status {
        Some(value) => format!(" status={value}"),
        None => String::new(),
    };
    let extra_part = if extra.is_empty() {
        String::new()
    } else {
        format!(" {extra}")
    };
    append_log(
        root,
        &format!("op={op} phase={phase}{status_part}{extra_part}"),
    );
}

/// Log a failed step with every diagnostic field required by the acceptance
/// checklist: full error text, GetLastError + FormatMessageW text, Windows
/// build, current DPI and the SPI_SETCURSORS return value.
pub fn log_event(
    root: &Path,
    op: &str,
    phase: &str,
    step: &str,
    status: &str,
    error: &str,
    last_error: Option<u32>,
    spi_return: &str,
    extra: &str,
) {
    let (last_error_field, system_message) = match last_error {
        Some(code) => (code.to_string(), format_message_w(code)),
        None => ("n/a".to_string(), String::new()),
    };
    let build = windows_build();
    let dpi = current_dpi()
        .map(|value| value.to_string())
        .unwrap_or_else(|| "n/a".to_string());
    let extra_part = if extra.is_empty() {
        String::new()
    } else {
        format!(" {extra}")
    };
    append_log(
        root,
        &format!(
            "op={op} phase={phase} step={step} status={status} error=\"{}\" last_error={} system_message=\"{}\" windows_build={} dpi={} spi_return={}{}",
            escape_log_field(error),
            last_error_field,
            escape_log_field(&system_message),
            build,
            dpi,
            spi_return,
            extra_part
        ),
    );
}

/// Log a failed step.
pub fn log_failure(
    root: &Path,
    op: &str,
    step: &str,
    error: &str,
    last_error: Option<u32>,
    spi_return: &str,
    extra: &str,
) {
    log_event(
        root, op, "error", step, "error", error, last_error, spi_return, extra,
    );
}

/// Log a failure from an API that reports its status through the return value
/// (for example `RegOpenKeyExW`, `RegQueryValueExW`). These APIs do not set
/// last error, so record the returned `status` instead of a meaningless
/// `last_error`.
pub fn log_status_failure(
    root: &Path,
    op: &str,
    step: &str,
    error: &str,
    status: u32,
    spi_return: &str,
    extra: &str,
) {
    let system_message = format_message_w(status);
    let build = windows_build();
    let dpi = current_dpi()
        .map(|value| value.to_string())
        .unwrap_or_else(|| "n/a".to_string());
    let extra_part = if extra.is_empty() {
        String::new()
    } else {
        format!(" {extra}")
    };
    append_log(
        root,
        &format!(
            "op={op} phase=error step={step} status={status} error=\"{}\" system_message=\"{}\" windows_build={} dpi={} spi_return={}{}",
            escape_log_field(error),
            escape_log_field(&system_message),
            build,
            dpi,
            spi_return,
            extra_part
        ),
    );
}

/// Log a non-fatal warning (for example a fallback cursor slot that is
/// skipped because the system default scheme registers no file for it).
pub fn log_warning(root: &Path, op: &str, step: &str, message: &str, extra: &str) {
    let build = windows_build();
    let dpi = current_dpi()
        .map(|value| value.to_string())
        .unwrap_or_else(|| "n/a".to_string());
    let extra_part = if extra.is_empty() {
        String::new()
    } else {
        format!(" {extra}")
    };
    append_log(
        root,
        &format!(
            "op={op} phase=warning step={step} status=skipped error=\"{}\" windows_build={} dpi={}{}",
            escape_log_field(message),
            build,
            dpi,
            extra_part
        ),
    );
}

pub fn timestamp_utc_now() -> String {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let total_secs = duration.as_secs();
    let millis = duration.subsec_millis();
    let days = (total_secs / 86_400) as i64;
    let secs_of_day = total_secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// Howard Hinnant's civil_from_days algorithm (days since 1970-01-01).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as u32, d as u32)
}

#[cfg(windows)]
pub fn format_message_w(code: u32) -> String {
    use windows_sys::Win32::System::Diagnostics::Debug::{
        FormatMessageW, FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS,
    };
    let mut buffer = [0u16; 1024];
    let len = unsafe {
        FormatMessageW(
            FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS,
            std::ptr::null(),
            code,
            0,
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            std::ptr::null(),
        )
    };
    if len == 0 {
        return String::new();
    }
    let mut message = String::from_utf16_lossy(&buffer[..len as usize]);
    while message.ends_with(['\r', '\n', ' ']) {
        message.pop();
    }
    message
}

#[cfg(not(windows))]
pub fn format_message_w(_code: u32) -> String {
    String::new()
}

#[cfg(windows)]
pub fn current_dpi() -> Option<u32> {
    let dpi = unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForSystem() };
    if dpi > 0 {
        Some(dpi)
    } else {
        None
    }
}

#[cfg(not(windows))]
pub fn current_dpi() -> Option<u32> {
    None
}

#[cfg(windows)]
pub fn windows_build() -> String {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE,
    };
    let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let value_name: Vec<u16> = "CurrentBuild"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        )
    };
    if status != ERROR_SUCCESS || hkey.is_null() {
        return "unknown".to_string();
    }
    let mut value_type = 0u32;
    let mut buffer = [0u16; 64];
    let mut byte_len = (buffer.len() * 2) as u32;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null(),
            &mut value_type,
            buffer.as_mut_ptr() as *mut u8,
            &mut byte_len,
        )
    };
    unsafe {
        RegCloseKey(hkey);
    }
    if status != ERROR_SUCCESS || byte_len < 2 {
        return "unknown".to_string();
    }
    let units = (byte_len as usize / 2).min(buffer.len());
    let mut slice = &buffer[..units];
    while slice.last() == Some(&0) {
        slice = &slice[..slice.len() - 1];
    }
    let build = String::from_utf16_lossy(slice);
    if build.is_empty() {
        "unknown".to_string()
    } else {
        build
    }
}

#[cfg(not(windows))]
pub fn windows_build() -> String {
    "n/a".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "paw-cursor-core-log-{name}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir.join("paw-cursor.log")
    }

    #[test]
    fn append_log_creates_parent_dir_and_keeps_existing_lines() {
        let root = temp_file("create").parent().unwrap().to_path_buf();
        append_log(&root, "op=apply phase=start theme=orange");
        append_log(&root, "op=apply phase=end status=ok");
        let text = fs::read_to_string(log_path(&root)).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with("op=apply phase=start theme=orange"));
        assert!(lines[1].ends_with("op=apply phase=end status=ok"));
        assert!(lines[0].starts_with("20"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn log_rotates_past_256kb_and_keeps_only_one_old_file() {
        let path = temp_file("rotate");
        let line = "x".repeat(1000);
        // Write just over the threshold over several appends.
        for _ in 0..(LOG_MAX_BYTES / 1000 + 3) {
            append_log_at(&path, &line).unwrap();
        }
        let rotated = rotated_log_path(&path);
        assert!(rotated.is_file(), "expected rotated .1 file");
        assert!(fs::metadata(&path).unwrap().len() <= LOG_MAX_BYTES);
        // Rotate again; .1 is replaced and no .2 appears.
        for _ in 0..(LOG_MAX_BYTES / 1000 + 3) {
            append_log_at(&path, &line).unwrap();
        }
        assert!(rotated.is_file());
        let mut names: Vec<String> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        assert_eq!(names, vec!["paw-cursor.log".to_string(), "paw-cursor.log.1".to_string()]);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn log_write_failures_are_ignored() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "paw-cursor-core-log-fail-{}-{nonce}",
            std::process::id()
        ));
        fs::write(&root, b"not a directory").unwrap();
        append_log(&root, "op=apply phase=start");
        let _ = fs::remove_file(root);
    }
}
