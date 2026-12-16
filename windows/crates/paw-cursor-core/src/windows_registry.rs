#![cfg(windows)]

use crate::error::{CoreError, Result};
use crate::registry::{CursorRegistry, RegStringKind, RegStringValue};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegEnumValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_DWORD, REG_EXPAND_SZ, REG_SZ,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, SystemParametersInfoW, HWND_BROADCAST, SMTO_ABORTIFHUNG,
    SMTO_NOTIMEOUTIFNOTHUNG, SPI_SETCURSORS, SPIF_UPDATEINIFILE, WM_SETTINGCHANGE,
};

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn reg_error(operation: &str, status: u32) -> CoreError {
    CoreError::new(format!("{operation} failed with Windows error {status}"))
}

struct RegKey(HKEY);

impl RegKey {
    fn open(subkey: &str) -> Result<Self> {
        let subkey_w = wide(subkey);
        let mut hkey: HKEY = null_mut();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                &mut hkey,
            )
        };
        if status != ERROR_SUCCESS || hkey.is_null() {
            return Err(reg_error("RegOpenKeyExW(HKCU)", status));
        }
        Ok(Self(hkey))
    }
}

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
pub struct WindowsCursorRegistry;

impl WindowsCursorRegistry {
    pub fn new() -> Self {
        Self
    }

    /// Enumerate value names to recover the original stored casing. Windows
    /// registry value names are ASCII case-insensitive, but backup/restore
    /// must preserve the author's original key name spelling.
    fn find_actual_value_name(key: &RegKey, requested: &str) -> Result<Option<String>> {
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
                    return Err(CoreError::new("registry value name is too long"));
                }
                continue;
            }
            if status != ERROR_SUCCESS {
                return Err(reg_error("RegEnumValueW", status));
            }
            let stored = String::from_utf16_lossy(&buffer[..len as usize]);
            if stored.eq_ignore_ascii_case(requested) {
                return Ok(Some(stored));
            }
            index += 1;
        }
    }
}

impl CursorRegistry for WindowsCursorRegistry {
    fn query_string(&self, subkey: &str, name: &str) -> Result<Option<RegStringValue>> {
        let key = RegKey::open(subkey)?;
        let Some(actual_name) = Self::find_actual_value_name(&key, name)? else {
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
            return Err(reg_error("RegQueryValueExW(size)", status));
        }
        let kind = match value_type {
            REG_SZ => RegStringKind::RegSz,
            REG_EXPAND_SZ => RegStringKind::RegExpandSz,
            other => {
                return Err(CoreError::new(format!(
                    "registry value `{name}` has unsupported type {other}"
                )))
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
            return Err(CoreError::new(format!(
                "registry string `{name}` has odd byte length {byte_len}"
            )));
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
            return Err(reg_error("RegQueryValueExW(data)", status));
        }
        let mut units = Vec::with_capacity(data_len as usize / 2);
        for chunk in buffer[..data_len as usize].chunks_exact(2) {
            units.push(u16::from_le_bytes([chunk[0], chunk[1]]));
        }
        while units.last() == Some(&0) {
            units.pop();
        }
        let value = String::from_utf16(&units)
            .map_err(|err| CoreError::new(format!("registry string `{name}` is not UTF-16: {err}")))?;
        Ok(Some(RegStringValue {
            name: actual_name,
            kind,
            value,
        }))
    }

    fn query_dword(&self, subkey: &str, name: &str) -> Result<Option<u32>> {
        let key = RegKey::open(subkey)?;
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
            return Err(reg_error("RegQueryValueExW(dword)", status));
        }
        if value_type != REG_DWORD || byte_len != 4 {
            return Err(CoreError::new(format!(
                "registry value `{name}` is not REG_DWORD (type={value_type}, bytes={byte_len})"
            )));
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
        let key = RegKey::open(subkey)?;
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
            return Err(reg_error("RegSetValueExW(string)", status));
        }
        Ok(())
    }

    fn write_dword(&mut self, subkey: &str, name: &str, value: u32) -> Result<()> {
        let key = RegKey::open(subkey)?;
        let actual_name = Self::find_actual_value_name(&key, name)?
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
            return Err(reg_error("RegSetValueExW(dword)", status));
        }
        Ok(())
    }

    fn delete_value(&mut self, subkey: &str, name: &str) -> Result<()> {
        let key = RegKey::open(subkey)?;
        let name_w = wide(name);
        let status = unsafe { RegDeleteValueW(key.0, name_w.as_ptr()) };
        if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(reg_error("RegDeleteValueW", status))
        }
    }

    fn refresh_cursors(&mut self) -> Result<()> {
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_SETCURSORS,
                0,
                null_mut(),
                SPIF_UPDATEINIFILE,
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(CoreError::new(format!(
                "SystemParametersInfoW(SPI_SETCURSORS) failed with Windows error {err}"
            )));
        }
        // Best-effort broadcast: `SPIF_SENDCHANGE` inside SystemParametersInfoW
        // makes the whole call fail when a top-level window is hung or when
        // running on an isolated desktop, even though the cursor reload itself
        // succeeded. Broadcast separately and ignore failures.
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
        Ok(())
    }
}
