#![cfg(windows)]

use crate::diagnostics;
use crate::error::{CoreError, Result};
use crate::registry::{CursorRegistry, RegStringKind, RegStringValue};
use crate::slots::{cursor_target_for_role, SlotDef};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyCursor, LoadImageW, SendMessageTimeoutW, SetSystemCursor, SystemParametersInfoW,
    HCURSOR, HWND_BROADCAST, IMAGE_CURSOR, LR_DEFAULTSIZE, LR_LOADFROMFILE, SMTO_ABORTIFHUNG,
    SMTO_NOTIMEOUTIFNOTHUNG, SPI_SETCURSORS, SPIF_UPDATEINIFILE, WM_SETTINGCHANGE,
};

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn reg_error(operation: &str, status: u32) -> CoreError {
    CoreError::with_code(
        status,
        format!("{operation} failed with Windows error {status}"),
    )
}

struct RegKey(HKEY);

impl Drop for RegKey {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

/// Win32 HKCU implementation of [`CursorRegistry`].
///
/// Uses `RegQueryValueExW` (never expanding `REG_EXPAND_SZ` values) so raw
/// strings and exact value types can be backed up and restored losslessly.
#[derive(Debug, Default)]
pub struct WindowsCursorRegistry {
    log_root: Option<PathBuf>,
}

impl WindowsCursorRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Use an explicit data root for diagnostics (`<root>/logs/paw-cursor.log`).
    /// Production callers pass `%LOCALAPPDATA%\PawCursor`; tests must pass a
    /// temporary directory.
    pub fn with_data_root(root: &Path) -> Self {
        Self {
            log_root: Some(root.to_path_buf()),
        }
    }

    fn log_failure(
        &self,
        op: &str,
        step: &str,
        error: &str,
        last_error: Option<u32>,
        spi_return: &str,
        extra: &str,
    ) {
        let root = self
            .log_root
            .clone()
            .unwrap_or_else(diagnostics::default_data_root);
        diagnostics::log_failure(&root, op, step, error, last_error, spi_return, extra);
    }

    fn log_event(
        &self,
        op: &str,
        phase: &str,
        step: &str,
        status: &str,
        error: &str,
        last_error: Option<u32>,
        spi_return: &str,
        extra: &str,
    ) {
        let root = self
            .log_root
            .clone()
            .unwrap_or_else(diagnostics::default_data_root);
        diagnostics::log_event(
            &root, op, phase, step, status, error, last_error, spi_return, extra,
        );
    }

    fn log_status_failure(&self, op: &str, step: &str, error: &str, status: u32, extra: &str) {
        let root = self
            .log_root
            .clone()
            .unwrap_or_else(diagnostics::default_data_root);
        diagnostics::log_status_failure(&root, op, step, error, status, "not_called", extra);
    }

    fn open_key(&self, root: HKEY, subkey: &str, operation: &str) -> Result<RegKey> {
        let subkey_w = wide(subkey);
        let mut hkey: HKEY = null_mut();
        let status = unsafe {
            RegOpenKeyExW(
                root,
                subkey_w.as_ptr(),
                0,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if status != ERROR_SUCCESS || hkey.is_null() {
            let err = reg_error(operation, status);
            self.log_status_failure(
                "registry",
                "open_key",
                &err.to_string(),
                status,
                &format!("subkey=\"{}\"", diagnostics::escape_log_field(subkey)),
            );
            return Err(err);
        }
        Ok(RegKey(hkey))
    }

    /// Enumerate value names to recover the original stored casing. Windows
    /// registry value names are ASCII case-insensitive, but backup/restore
    /// must preserve the author's original key name spelling.
    fn find_actual_value_name(&self, key: &RegKey, requested: &str) -> Result<Option<String>> {
        let mut capacity = 256usize;
        let mut index: u32 = 0;
        loop {
            let mut buffer = vec![0u16; capacity];
            let mut len = capacity as u32;
            let status = unsafe {
                RegEnumValueW(
                    key.0,
                    index,
                    buffer.as_mut_ptr(),
                    &mut len,
                    null(),
                    null_mut(),
                    null_mut(),
                    null_mut(),
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                return Ok(None);
            }
            if status == ERROR_MORE_DATA {
                capacity = capacity.saturating_mul(2);
                if capacity > 65536 {
                    let err = CoreError::new("registry value name is too long");
                    self.log_failure("registry", "enum_value", &err.to_string(), None, "not_called", "");
                    return Err(err);
                }
                continue;
            }
            if status != ERROR_SUCCESS {
                let err = reg_error("RegEnumValueW", status);
                self.log_status_failure(
                    "registry",
                    "enum_value",
                    &err.to_string(),
                    status,
                    &format!("requested=\"{}\"", diagnostics::escape_log_field(requested)),
                );
                return Err(err);
            }
            let stored = String::from_utf16_lossy(&buffer[..len as usize]);
            if stored.eq_ignore_ascii_case(requested) {
                return Ok(Some(stored));
            }
            index += 1;
        }
    }

    fn preflight_one(&self, path: &Path) -> Result<()> {
        let path_w = wide(&path.to_string_lossy());
        let handle = unsafe {
            LoadImageW(
                null_mut(),
                path_w.as_ptr(),
                IMAGE_CURSOR,
                0,
                0,
                LR_LOADFROMFILE | LR_DEFAULTSIZE,
            )
        };
        if handle.is_null() {
            let code = unsafe { GetLastError() };
            let system_message = diagnostics::format_message_w(code);
            let full = format!(
                "LoadImageW(IMAGE_CURSOR, LR_LOADFROMFILE | LR_DEFAULTSIZE) failed for {} (Windows error {code}: {system_message})",
                path.display()
            );
            self.log_failure(
                "apply",
                "preflight_load_cursor",
                &full,
                Some(code),
                "not_called",
                &format!("file=\"{}\"", diagnostics::escape_log_field(&path.to_string_lossy())),
            );
            return Err(CoreError::with_code(
                code,
                format!(
                    "光标文件加载失败：{}（错误 {code}：{system_message}）",
                    path.display()
                ),
            ));
        }
        unsafe {
            DestroyCursor(handle as HCURSOR);
        }
        Ok(())
    }

    fn broadcast_setting_change(&self) {
        let mut result: usize = 0;
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                SPI_SETCURSORS as usize,
                0,
                SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG,
                1000,
                &mut result,
            );
        }
    }
}

impl CursorRegistry for WindowsCursorRegistry {
    fn query_string(&self, subkey: &str, name: &str) -> Result<Option<RegStringValue>> {
        let key = self.open_key(HKEY_CURRENT_USER, subkey, "RegOpenKeyExW(HKCU)")?;
        let Some(actual_name) = self.find_actual_value_name(&key, name)? else {
            return Ok(None);
        };
        let name_w = wide(&actual_name);
        let mut value_type: u32 = 0;
        let mut byte_len: u32 = 0;
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                name_w.as_ptr(),
                null(),
                &mut value_type,
                null_mut(),
                &mut byte_len,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            let err = reg_error("RegQueryValueExW(size)", status);
            self.log_status_failure(
                "registry",
                "query_size",
                &err.to_string(),
                status,
                &format!("name=\"{}\"", diagnostics::escape_log_field(&actual_name)),
            );
            return Err(err);
        }
        let kind = match value_type {
            REG_SZ => RegStringKind::RegSz,
            REG_EXPAND_SZ => RegStringKind::RegExpandSz,
            other => {
                let err = CoreError::new(format!(
                    "registry value `{name}` has unsupported type {other}"
                ));
                self.log_failure(
                    "registry",
                    "query_type",
                    &err.to_string(),
                    None,
                    "not_called",
                    &format!("name=\"{}\" value_type={other}", diagnostics::escape_log_field(&actual_name)),
                );
                return Err(err);
            }
        };

        if byte_len == 0 {
            return Ok(Some(RegStringValue {
                name: actual_name,
                kind,
                value: String::new(),
            }));
        }
        if byte_len % 2 != 0 {
            let err = CoreError::new(format!(
                "registry string `{name}` has odd byte length {byte_len}"
            ));
            self.log_failure(
                "registry",
                "query_length",
                &err.to_string(),
                None,
                "not_called",
                &format!("name=\"{}\" byte_len={byte_len}", diagnostics::escape_log_field(&actual_name)),
            );
            return Err(err);
        }
        let mut buffer = vec![0u8; byte_len as usize];
        let mut data_len = byte_len;
        let mut returned_type: u32 = 0;
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                name_w.as_ptr(),
                null(),
                &mut returned_type,
                buffer.as_mut_ptr(),
                &mut data_len,
            )
        };
        if status != ERROR_SUCCESS {
            let err = reg_error("RegQueryValueExW(data)", status);
            self.log_status_failure(
                "registry",
                "query_data",
                &err.to_string(),
                status,
                &format!("name=\"{}\"", diagnostics::escape_log_field(&actual_name)),
            );
            return Err(err);
        }
        let mut units = Vec::with_capacity(data_len as usize / 2);
        for chunk in buffer[..data_len as usize].chunks_exact(2) {
            units.push(u16::from_le_bytes([chunk[0], chunk[1]]));
        }
        while units.last() == Some(&0) {
            units.pop();
        }
        let value = String::from_utf16(&units).map_err(|err| {
            let core = CoreError::new(format!("registry string `{name}` is not UTF-16: {err}"));
            self.log_failure(
                "registry",
                "query_utf16",
                &core.to_string(),
                None,
                "not_called",
                &format!("name=\"{}\"", diagnostics::escape_log_field(&actual_name)),
            );
            core
        })?;
        Ok(Some(RegStringValue {
            name: actual_name,
            kind,
            value,
        }))
    }

    fn query_dword(&self, subkey: &str, name: &str) -> Result<Option<u32>> {
        let key = self.open_key(HKEY_CURRENT_USER, subkey, "RegOpenKeyExW(HKCU)")?;
        let name_w = wide(name);
        let mut value_type: u32 = 0;
        let mut buffer = [0u8; 4];
        let mut byte_len: u32 = 4;
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                name_w.as_ptr(),
                null(),
                &mut value_type,
                buffer.as_mut_ptr(),
                &mut byte_len,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            let err = reg_error("RegQueryValueExW(dword)", status);
            self.log_status_failure(
                "registry",
                "query_dword",
                &err.to_string(),
                status,
                &format!("name=\"{}\"", diagnostics::escape_log_field(name)),
            );
            return Err(err);
        }
        if value_type != REG_DWORD || byte_len != 4 {
            let err = CoreError::new(format!(
                "registry value `{name}` is not REG_DWORD (type={value_type}, bytes={byte_len})"
            ));
            self.log_failure(
                "registry",
                "query_dword_type",
                &err.to_string(),
                None,
                "not_called",
                &format!(
                    "name=\"{}\" value_type={value_type} byte_len={byte_len}",
                    diagnostics::escape_log_field(name)
                ),
            );
            return Err(err);
        }
        Ok(Some(u32::from_le_bytes(buffer)))
    }

    fn write_string(
        &mut self,
        subkey: &str,
        name: &str,
        kind: RegStringKind,
        value: &str,
    ) -> Result<()> {
        // Preserve existing value name casing on ASCII case-insensitive match.
        let actual_name = self
            .query_string(subkey, name)?
            .map(|existing| existing.name)
            .unwrap_or_else(|| name.to_string());
        let key = self.open_key(HKEY_CURRENT_USER, subkey, "RegOpenKeyExW(HKCU)")?;
        let name_w = wide(&actual_name);
        let value_w = wide(value);
        let bytes = unsafe {
            std::slice::from_raw_parts(value_w.as_ptr() as *const u8, value_w.len() * 2)
        };
        let reg_type = match kind {
            RegStringKind::RegSz => REG_SZ,
            RegStringKind::RegExpandSz => REG_EXPAND_SZ,
        };
        let status = unsafe {
            RegSetValueExW(
                key.0,
                name_w.as_ptr(),
                0,
                reg_type,
                bytes.as_ptr(),
                bytes.len() as u32,
            )
        };
        if status != ERROR_SUCCESS {
            let err = reg_error("RegSetValueExW(string)", status);
            self.log_status_failure(
                "registry",
                "write_string",
                &err.to_string(),
                status,
                &format!(
                    "name=\"{}\" kind={:?}",
                    diagnostics::escape_log_field(&actual_name),
                    kind
                ),
            );
            return Err(err);
        }
        Ok(())
    }

    fn write_dword(&mut self, subkey: &str, name: &str, value: u32) -> Result<()> {
        let key = self.open_key(HKEY_CURRENT_USER, subkey, "RegOpenKeyExW(HKCU)")?;
        let actual_name = self
            .find_actual_value_name(&key, name)?
            .unwrap_or_else(|| name.to_string());
        let name_w = wide(&actual_name);
        let bytes = value.to_le_bytes();
        let status = unsafe {
            RegSetValueExW(
                key.0,
                name_w.as_ptr(),
                0,
                REG_DWORD,
                bytes.as_ptr(),
                bytes.len() as u32,
            )
        };
        if status != ERROR_SUCCESS {
            let err = reg_error("RegSetValueExW(dword)", status);
            self.log_status_failure(
                "registry",
                "write_dword",
                &err.to_string(),
                status,
                &format!("name=\"{}\"", diagnostics::escape_log_field(&actual_name)),
            );
            return Err(err);
        }
        Ok(())
    }

    fn delete_value(&mut self, subkey: &str, name: &str) -> Result<()> {
        let key = self.open_key(HKEY_CURRENT_USER, subkey, "RegOpenKeyExW(HKCU)")?;
        let name_w = wide(name);
        let status = unsafe { RegDeleteValueW(key.0, name_w.as_ptr()) };
        if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            let err = reg_error("RegDeleteValueW", status);
            self.log_status_failure(
                "registry",
                "delete_value",
                &err.to_string(),
                status,
                &format!("name=\"{}\"", diagnostics::escape_log_field(name)),
            );
            Err(err)
        }
    }

    fn preflight_cursor_files(&mut self, files: &[PathBuf]) -> Result<()> {
        for path in files {
            self.preflight_one(path)?;
        }
        Ok(())
    }

    fn spi_set_cursors(&mut self) -> Result<bool> {
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_SETCURSORS,
                0,
                null_mut(),
                SPIF_UPDATEINIFILE,
            )
        };
        if ok != 0 {
            // Best-effort broadcast: `SPIF_SENDCHANGE` inside
            // SystemParametersInfoW makes the whole call fail when a top-level
            // window is hung or when running on an isolated desktop, even
            // though the cursor reload itself succeeded. Broadcast separately
            // and ignore failures.
            self.broadcast_setting_change();
            return Ok(true);
        }
        let code = unsafe { GetLastError() };
        let system_message = diagnostics::format_message_w(code);
        let full = format!(
            "SystemParametersInfoW(SPI_SETCURSORS, 0, NULL, SPIF_UPDATEINIFILE) returned FALSE (Windows error {code}: {system_message})"
        );
        self.log_failure(
            "refresh",
            "spi_set_cursors",
            &full,
            Some(code),
            "0",
            &format!("flags={SPIF_UPDATEINIFILE}"),
        );
        // Before running the SetSystemCursor fallback, retry once with
        // fWinIni=0. If that succeeds it counts as a normal refresh; both
        // attempts' return values and GetLastError values are logged.
        let retry_ok = unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0) };
        let retry_error = unsafe { GetLastError() };
        if retry_ok != 0 {
            let retry_message = diagnostics::format_message_w(retry_error);
            let full = format!(
                "SystemParametersInfoW(SPI_SETCURSORS, 0, NULL, 0) returned TRUE (GetLastError {retry_error}: {retry_message}); initial call returned FALSE (GetLastError {code})"
            );
            self.log_event(
                "refresh",
                "info",
                "spi_set_cursors_retry",
                "ok",
                &full,
                Some(retry_error),
                "1",
                "flags=0",
            );
            self.broadcast_setting_change();
            return Ok(true);
        }
        let retry_message = diagnostics::format_message_w(retry_error);
        let full = format!(
            "SystemParametersInfoW(SPI_SETCURSORS, 0, NULL, 0) returned FALSE (Windows error {retry_error}: {retry_message}); initial call returned FALSE (GetLastError {code})"
        );
        self.log_failure(
            "refresh",
            "spi_set_cursors_retry",
            &full,
            Some(retry_error),
            "0",
            "flags=0",
        );
        Ok(false)
    }

    fn install_system_cursor(&mut self, slot: &SlotDef, path: &Path) -> Result<()> {
        let Some(target) = cursor_target_for_role(slot.role) else {
            let err = CoreError::new(format!(
                "no SetSystemCursor OCR id for slot {}",
                slot.role
            ));
            self.log_failure(
                "refresh",
                "fallback_ocr_mapping",
                &err.to_string(),
                None,
                "0",
                &format!("slot={}", slot.role),
            );
            return Err(err);
        };
        let path_w = wide(&path.to_string_lossy());
        let handle = unsafe {
            LoadImageW(
                null_mut(),
                path_w.as_ptr(),
                IMAGE_CURSOR,
                0,
                0,
                LR_LOADFROMFILE | LR_DEFAULTSIZE,
            )
        };
        if handle.is_null() {
            let code = unsafe { GetLastError() };
            let system_message = diagnostics::format_message_w(code);
            let full = format!(
                "fallback LoadImageW failed for slot {} file {} (Windows error {code}: {system_message})",
                slot.role,
                path.display()
            );
            self.log_failure(
                "refresh",
                "fallback_load_cursor",
                &full,
                Some(code),
                "0",
                &format!(
                    "slot={} ocr={} file=\"{}\"",
                    slot.role,
                    target.ocr,
                    diagnostics::escape_log_field(&path.to_string_lossy())
                ),
            );
            return Err(CoreError::with_code(
                code,
                format!(
                    "光标槽位 {} 加载失败：{}（错误 {code}：{system_message}）",
                    slot.role,
                    path.display()
                ),
            ));
        }
        let set_ok = unsafe { SetSystemCursor(handle as HCURSOR, target.ocr) };
        if set_ok == 0 {
            let code = unsafe { GetLastError() };
            let system_message = diagnostics::format_message_w(code);
            // SetSystemCursor only takes ownership on success; on failure we
            // must release the loaded cursor ourselves.
            unsafe {
                DestroyCursor(handle as HCURSOR);
            }
            let full = format!(
                "SetSystemCursor failed for slot {} (ocr={}, file={}) (Windows error {code}: {system_message})",
                slot.role,
                target.ocr,
                path.display()
            );
            self.log_failure(
                "refresh",
                "fallback_set_system_cursor",
                &full,
                Some(code),
                "0",
                &format!(
                    "slot={} ocr={} file=\"{}\"",
                    slot.role,
                    target.ocr,
                    diagnostics::escape_log_field(&path.to_string_lossy())
                ),
            );
            return Err(CoreError::with_code(
                code,
                format!(
                    "光标槽位 {} 设置失败：{}（错误 {code}：{system_message}）",
                    slot.role,
                    path.display()
                ),
            ));
        }
        // On success SetSystemCursor owns and destroys the handle; do NOT call
        // DestroyCursor again.
        Ok(())
    }
}
