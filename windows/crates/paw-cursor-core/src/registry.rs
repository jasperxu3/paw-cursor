use crate::error::{CoreError, Result};
use crate::export::export_theme_to_dir;
use crate::fsutil::atomic_write;
use crate::pathutil::strip_verbatim_prefix_path;
use crate::scale::CursorScale;
use crate::slots::{
    ascii_eq_ignore_case, SlotDef, CURSORS_SUBKEY, DEFAULT_VALUE_NAME, SCHEME_SOURCE_VALUE,
    SLOT_DEFS,
};
use crate::theme::Theme;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const BACKUP_FILE_NAME: &str = "backup.json";
pub const ACTIVE_DIR_NAME: &str = "Active";
pub const GEN_PREFIX: &str = "gen-";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegStringKind {
    #[serde(rename = "REG_SZ")]
    RegSz,
    #[serde(rename = "REG_EXPAND_SZ")]
    RegExpandSz,
}

impl RegStringKind {
    pub fn as_reg_type(self) -> u32 {
        match self {
            RegStringKind::RegSz => 1,
            RegStringKind::RegExpandSz => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegStringValue {
    /// Actual stored value name (original casing preserved).
    pub name: String,
    pub kind: RegStringKind,
    /// Raw unexpanded string, exactly as stored.
    pub value: String,
}

/// Registry abstraction shared by CLI/tests and slice 2 GUI.
///
/// Implementations must look up and update value names ASCII
/// case-insensitively while preserving the original stored key casing.
pub trait CursorRegistry {
    fn query_string(&self, subkey: &str, name: &str) -> Result<Option<RegStringValue>>;
    fn query_dword(&self, subkey: &str, name: &str) -> Result<Option<u32>>;
    fn write_string(
        &mut self,
        subkey: &str,
        name: &str,
        kind: RegStringKind,
        value: &str,
    ) -> Result<()>;
    fn write_dword(&mut self, subkey: &str, name: &str, value: u32) -> Result<()>;
    fn delete_value(&mut self, subkey: &str, name: &str) -> Result<()>;
    /// Refresh system cursors (`SPI_SETCURSORS`). Returning Err keeps the
    /// active backup flag set so restore can be retried safely.
    fn refresh_cursors(&mut self) -> Result<()>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MockValue {
    String {
        kind: RegStringKind,
        value: String,
    },
    Dword(u32),
}

#[derive(Debug, Clone, Default)]
pub struct MockRegistry {
    keys: BTreeMap<String, Vec<(String, MockValue)>>,
    pub refresh_count: usize,
    pub fail_refresh: bool,
    pub fail_writes: bool,
    /// Total write/delete calls attempted so far.
    pub write_count: usize,
    /// 1-based write/delete call number that should fail (test helper).
    pub fail_write_at: Option<usize>,
}

impl MockRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    fn entries(&self, subkey: &str) -> &[(String, MockValue)] {
        self.keys.get(subkey).map(|v| v.as_slice()).unwrap_or(&[])
    }

    fn check_write(&mut self) -> Result<()> {
        self.write_count += 1;
        if self.fail_writes || self.fail_write_at == Some(self.write_count) {
            return Err("mock registry write failure".into());
        }
        Ok(())
    }
}

impl CursorRegistry for MockRegistry {
    fn query_string(&self, subkey: &str, name: &str) -> Result<Option<RegStringValue>> {
        for (stored_name, value) in self.entries(subkey) {
            if ascii_eq_ignore_case(stored_name, name) {
                return match value {
                    MockValue::String { kind, value } => Ok(Some(RegStringValue {
                        name: stored_name.clone(),
                        kind: *kind,
                        value: value.clone(),
                    })),
                    MockValue::Dword(_) => Err(CoreError::new(format!(
                        "registry value `{name}` has unexpected DWORD type"
                    ))),
                };
            }
        }
        Ok(None)
    }

    fn query_dword(&self, subkey: &str, name: &str) -> Result<Option<u32>> {
        for (stored_name, value) in self.entries(subkey) {
            if ascii_eq_ignore_case(stored_name, name) {
                return match value {
                    MockValue::Dword(v) => Ok(Some(*v)),
                    MockValue::String { .. } => Err(CoreError::new(format!(
                        "registry value `{name}` has unexpected string type"
                    ))),
                };
            }
        }
        Ok(None)
    }

    fn write_string(
        &mut self,
        subkey: &str,
        name: &str,
        kind: RegStringKind,
        value: &str,
    ) -> Result<()> {
        self.check_write()?;
        let entries = self.keys.entry(subkey.to_string()).or_default();
        if let Some((_, stored)) = entries
            .iter_mut()
            .find(|(stored_name, _)| ascii_eq_ignore_case(stored_name, name))
        {
            *stored = MockValue::String {
                kind,
                value: value.to_string(),
            };
        } else {
            entries.push((
                name.to_string(),
                MockValue::String {
                    kind,
                    value: value.to_string(),
                },
            ));
        }
        Ok(())
    }

    fn write_dword(&mut self, subkey: &str, name: &str, value: u32) -> Result<()> {
        self.check_write()?;
        let entries = self.keys.entry(subkey.to_string()).or_default();
        if let Some((_, stored)) = entries
            .iter_mut()
            .find(|(stored_name, _)| ascii_eq_ignore_case(stored_name, name))
        {
            *stored = MockValue::Dword(value);
        } else {
            entries.push((name.to_string(), MockValue::Dword(value)));
        }
        Ok(())
    }

    fn delete_value(&mut self, subkey: &str, name: &str) -> Result<()> {
        self.check_write()?;
        if let Some(entries) = self.keys.get_mut(subkey) {
            entries.retain(|(stored_name, _)| !ascii_eq_ignore_case(stored_name, name));
        }
        Ok(())
    }

    fn refresh_cursors(&mut self) -> Result<()> {
        self.refresh_count += 1;
        if self.fail_refresh {
            Err("mock refresh failure".into())
        } else {
            Ok(())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemeSourceBackup {
    pub exists: bool,
    pub value: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StringBackup {
    pub exists: bool,
    pub value_type: Option<RegStringKind>,
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotBackup {
    /// Original registry value name (case preserved) or canonical name if absent.
    pub key: String,
    pub exists: bool,
    pub value_type: Option<RegStringKind>,
    pub value: Option<String>,
}

impl SlotBackup {
    fn from_original(key: String, original: Option<RegStringValue>) -> Self {
        match original {
            Some(value) => Self {
                key: value.name,
                exists: true,
                value_type: Some(value.kind),
                value: Some(value.value),
            },
            None => Self {
                key,
                exists: false,
                value_type: None,
                value: None,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    pub active: bool,
    pub active_theme_id: String,
    pub active_theme_name: String,
    pub active_scale: f64,
    pub active_gen_dir: String,
    pub scheme_source: SchemeSourceBackup,
    pub default_scheme: StringBackup,
    pub slots: Vec<SlotBackup>,
}

fn string_backup_from_original(original: Option<RegStringValue>) -> StringBackup {
    match original {
        Some(value) => StringBackup {
            exists: true,
            value_type: Some(value.kind),
            value: Some(value.value),
        },
        None => StringBackup {
            exists: false,
            value_type: None,
            value: None,
        },
    }
}

pub fn backup_path(root: &Path) -> PathBuf {
    root.join(BACKUP_FILE_NAME)
}

pub fn active_dir(root: &Path) -> PathBuf {
    root.join(ACTIVE_DIR_NAME)
}

pub fn load_backup(root: &Path) -> Result<Option<Backup>> {
    let path = backup_path(root);
    match fs::read(&path) {
        Ok(bytes) => {
            let backup: Backup = serde_json::from_slice(&bytes).map_err(|err| {
                CoreError::new(format!("failed to parse {}: {err}", path.display()))
            })?;
            Ok(Some(backup))
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.into()),
    }
}

pub fn save_backup(root: &Path, backup: &Backup) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(backup)?;
    atomic_write(&backup_path(root), &bytes)
}

pub fn snapshot_registry(
    registry: &dyn CursorRegistry,
) -> Result<(SchemeSourceBackup, StringBackup, Vec<SlotBackup>)> {
    let scheme_dword = registry.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE)?;
    let scheme_source = SchemeSourceBackup {
        exists: scheme_dword.is_some(),
        value: scheme_dword,
    };
    let default_original = registry.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME)?;
    let default_scheme = string_backup_from_original(default_original);
    let mut slots = Vec::with_capacity(SLOT_DEFS.len());
    for slot in SLOT_DEFS {
        let original = registry.query_string(CURSORS_SUBKEY, slot.role)?;
        slots.push(SlotBackup::from_original(slot.role.to_string(), original));
    }
    Ok((scheme_source, default_scheme, slots))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplyOptions {
    pub now_ms: u64,
    pub pid: u32,
    pub seq: u64,
}

static GEN_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn next_gen_seq() -> u64 {
    GEN_SEQ.fetch_add(1, Ordering::Relaxed)
}

impl Default for ApplyOptions {
    fn default() -> Self {
        Self {
            now_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
            pid: std::process::id(),
            seq: next_gen_seq(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ApplyOutcome {
    pub theme_id: String,
    pub theme_name: String,
    pub scale: f64,
    pub gen_dir: PathBuf,
    pub backup_path: PathBuf,
    pub exported_files: Vec<String>,
}

pub fn cleanup_generation_dirs(root: &Path, keep: Option<&Path>) {
    let dir = active_dir(root);
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with(GEN_PREFIX) || !path.is_dir() {
            continue;
        }
        if let Some(keep_path) = keep {
            if path == keep_path {
                continue;
            }
        }
        // Best effort: locked files are ignored and swept up later.
        let _ = fs::remove_dir_all(path);
    }
}

fn create_generation_dir(
    root: &Path,
    options: ApplyOptions,
) -> Result<PathBuf> {
    let active = active_dir(root);
    fs::create_dir_all(&active)?;
    let mut seq = options.seq;
    loop {
        let candidate = active.join(format!(
            "{GEN_PREFIX}{}-{}-{}",
            options.now_ms, options.pid, seq
        ));
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                seq = seq
                    .checked_add(1)
                    .ok_or_else(|| CoreError::new("generation sequence overflow"))?;
            }
            Err(err) => return Err(err.into()),
        }
    }
}

/// Apply a theme with the mandatory order:
/// 1. export files to a collision-free `Active/gen-<ms>-<pid>-<seq>/`;
/// 2. snapshot registry into `backup.json` atomically if no active backup
///    (never overwrite the original snapshot fields of an active backup);
/// 3. write 17 slot paths + `Scheme Source = 0` + `(Default)` display name;
/// 4. refresh cursors;
/// 5. best-effort clean old `gen-*` directories.
pub fn apply_theme(
    theme: &Theme,
    scale: CursorScale,
    root: &Path,
    registry: &mut dyn CursorRegistry,
    options: ApplyOptions,
) -> Result<ApplyOutcome> {
    apply_theme_checked(theme, scale, root, registry, options, &|| true)
}

/// Apply a theme with an extra cancellation check (used by the tray app's
/// `op_gen` serial executor). `is_current` is re-checked after exporting and
/// immediately before writing the registry so a newer operation cancels stale
/// registry mutations without leaving a bogus active backup behind.
pub fn apply_theme_checked(
    theme: &Theme,
    scale: CursorScale,
    root: &Path,
    registry: &mut dyn CursorRegistry,
    options: ApplyOptions,
    is_current: &dyn Fn() -> bool,
) -> Result<ApplyOutcome> {
    let stale = || CoreError::new("cursor operation superseded");
    let gen_dir = create_generation_dir(root, options)?;
    let exported = match export_theme_to_dir(theme, scale, &gen_dir) {
        Ok(files) => files,
        Err(err) => {
            let _ = fs::remove_dir_all(&gen_dir);
            return Err(err);
        }
    };
    let exported_files: Vec<String> = exported.into_iter().map(|file| file.name).collect();

    if !is_current() {
        let _ = fs::remove_dir_all(&gen_dir);
        return Err(stale());
    }

    let gen_dir_string = strip_verbatim_prefix_path(&gen_dir);
    let existing = match load_backup(root) {
        Ok(value) => value,
        Err(err) => {
            let _ = fs::remove_dir_all(&gen_dir);
            return Err(err);
        }
    };
    let previous_backup = existing.clone();
    let backup = match existing {
        Some(mut previous) if previous.active => {
            if previous.slots.len() != SLOT_DEFS.len() {
                let _ = fs::remove_dir_all(&gen_dir);
                return Err(CoreError::new(
                    "active backup.json is missing original slot snapshots",
                ));
            }
            previous.active_theme_id = theme.id.clone();
            previous.active_theme_name = theme.name.clone();
            previous.active_scale = scale.value();
            previous.active_gen_dir = gen_dir_string.clone();
            previous
        }
        _ => {
            let (scheme_source, default_scheme, slots) = match snapshot_registry(registry) {
                Ok(snapshot) => snapshot,
                Err(err) => {
                    let _ = fs::remove_dir_all(&gen_dir);
                    return Err(err);
                }
            };
            Backup {
                active: true,
                active_theme_id: theme.id.clone(),
                active_theme_name: theme.name.clone(),
                active_scale: scale.value(),
                active_gen_dir: gen_dir_string.clone(),
                scheme_source,
                default_scheme,
                slots,
            }
        }
    };
    if !is_current() {
        let _ = fs::remove_dir_all(&gen_dir);
        return Err(stale());
    }
    if let Err(err) = save_backup(root, &backup) {
        let _ = fs::remove_dir_all(&gen_dir);
        return Err(err);
    }
    if !is_current() {
        let _ = fs::remove_dir_all(&gen_dir);
        match previous_backup {
            Some(prev) => {
                let _ = save_backup(root, &prev);
            }
            None => {
                let mut inactive = backup;
                inactive.active = false;
                let _ = save_backup(root, &inactive);
            }
        }
        return Err(stale());
    }

    for slot in SLOT_DEFS {
        let file_path = strip_verbatim_prefix_path(&gen_dir.join(slot.file));
        registry.write_string(
            CURSORS_SUBKEY,
            slot.role,
            RegStringKind::RegSz,
            &file_path,
        )?;
    }
    registry.write_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE, 0)?;
    registry.write_string(
        CURSORS_SUBKEY,
        DEFAULT_VALUE_NAME,
        RegStringKind::RegSz,
        &theme.name,
    )?;
    if let Err(refresh_err) = registry.refresh_cursors() {
        // Registry writes already happened, so restore the state that both the
        // active backup and the UI rollback expect: either the previously
        // active paw generation or the original system snapshot.
        let mut rollback_err: Option<CoreError> = None;
        match previous_backup.as_ref().filter(|previous| previous.active) {
            Some(previous) => {
                record_rollback_error(
                    &mut rollback_err,
                    write_active_theme_state(
                        registry,
                        &previous.active_gen_dir,
                        &previous.active_theme_name,
                    ),
                );
                record_rollback_error(&mut rollback_err, save_backup(root, previous));
            }
            None => {
                record_rollback_error(
                    &mut rollback_err,
                    write_snapshot_state(
                        registry,
                        &backup.scheme_source,
                        &backup.default_scheme,
                        &backup.slots,
                    ),
                );
                let mut inactive = backup.clone();
                inactive.active = false;
                record_rollback_error(&mut rollback_err, save_backup(root, &inactive));
            }
        }
        // Best effort: align the on-screen cursor with the rolled-back registry.
        let _ = registry.refresh_cursors();
        let _ = fs::remove_dir_all(&gen_dir);
        return Err(with_rollback_error(refresh_err, rollback_err));
    }

    cleanup_generation_dirs(root, Some(&gen_dir));
    Ok(ApplyOutcome {
        theme_id: theme.id.clone(),
        theme_name: theme.name.clone(),
        scale: scale.value(),
        gen_dir,
        backup_path: backup_path(root),
        exported_files,
    })
}

fn restore_string_value(
    registry: &mut dyn CursorRegistry,
    name: &str,
    backup: &StringBackup,
) -> Result<()> {
    if backup.exists {
        let kind = backup
            .value_type
            .ok_or_else(|| CoreError::new(format!("backup for `{name}` is missing value type")))?;
        let value = backup
            .value
            .as_deref()
            .ok_or_else(|| CoreError::new(format!("backup for `{name}` is missing value")))?;
        registry.write_string(CURSORS_SUBKEY, name, kind, value)
    } else {
        registry.delete_value(CURSORS_SUBKEY, name)
    }
}

fn record_rollback_error(slot: &mut Option<CoreError>, result: Result<()>) {
    if let Err(err) = result {
        if slot.is_none() {
            *slot = Some(err);
        }
    }
}

fn with_rollback_error(original: CoreError, rollback: Option<CoreError>) -> CoreError {
    match rollback {
        Some(rollback_err) => {
            CoreError::new(format!("{original}；回滚也失败：{rollback_err}"))
        }
        None => original,
    }
}

/// Write a snapshot of the pre-apply registry state back to `HKCU\Control Panel\Cursors`.
fn write_snapshot_state(
    registry: &mut dyn CursorRegistry,
    scheme_source: &SchemeSourceBackup,
    default_scheme: &StringBackup,
    slots: &[SlotBackup],
) -> Result<()> {
    if scheme_source.exists {
        let value = scheme_source
            .value
            .ok_or_else(|| CoreError::new("backup Scheme Source is missing its value"))?;
        registry.write_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE, value)?;
    } else {
        registry.delete_value(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE)?;
    }

    restore_string_value(registry, DEFAULT_VALUE_NAME, default_scheme)?;

    for slot in slots {
        if slot.exists {
            let kind = slot.value_type.ok_or_else(|| {
                CoreError::new(format!("backup slot `{}` is missing value type", slot.key))
            })?;
            let value = slot.value.as_deref().ok_or_else(|| {
                CoreError::new(format!("backup slot `{}` is missing value", slot.key))
            })?;
            registry.write_string(CURSORS_SUBKEY, &slot.key, kind, value)?;
        } else {
            registry.delete_value(CURSORS_SUBKEY, &slot.key)?;
        }
    }
    Ok(())
}

/// Point all 17 cursor slots (and the scheme display name) at an active
/// generation directory, matching the state written by `apply_theme_checked`.
fn write_active_theme_state(
    registry: &mut dyn CursorRegistry,
    gen_dir: &str,
    theme_name: &str,
) -> Result<()> {
    let gen_path = Path::new(gen_dir);
    for slot in SLOT_DEFS {
        let file_path = strip_verbatim_prefix_path(&gen_path.join(slot.file));
        registry.write_string(
            CURSORS_SUBKEY,
            slot.role,
            RegStringKind::RegSz,
            &file_path,
        )?;
    }
    registry.write_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE, 0)?;
    registry.write_string(
        CURSORS_SUBKEY,
        DEFAULT_VALUE_NAME,
        RegStringKind::RegSz,
        theme_name,
    )?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct RestoreOutcome {
    pub restored_theme_id: String,
    pub restored_theme_name: String,
    pub backup_path: PathBuf,
}

/// Restore the original registry state using the exact original value names,
/// value types and raw unexpanded strings. Only clears `active` after
/// `refresh_cursors` succeeds; then best-effort removes generated directories.
pub fn restore_theme(root: &Path, registry: &mut dyn CursorRegistry) -> Result<RestoreOutcome> {
    let mut backup = match load_backup(root)? {
        Some(backup) if backup.active => backup,
        Some(_) => return Err("no active cursor session to restore".into()),
        None => return Err("no backup.json found; nothing to restore".into()),
    };
    if backup.slots.len() != SLOT_DEFS.len() {
        return Err(CoreError::new(format!(
            "backup.json has {} slot entries, expected {}",
            backup.slots.len(),
            SLOT_DEFS.len()
        )));
    }

    if let Err(write_err) = write_snapshot_state(
        registry,
        &backup.scheme_source,
        &backup.default_scheme,
        &backup.slots,
    ) {
        // A partial snapshot write leaves the registry mixed; point it back at
        // the active generation, keep `active=true` and return the write error.
        let rollback_err = write_active_theme_state(
            registry,
            &backup.active_gen_dir,
            &backup.active_theme_name,
        )
        .err();
        let _ = registry.refresh_cursors();
        return Err(with_rollback_error(write_err, rollback_err));
    }

    if let Err(refresh_err) = registry.refresh_cursors() {
        // Keep registry, active backup flag and the App's reverted session in
        // agreement by restoring the active paw pointers until restore retries.
        let rollback_err = write_active_theme_state(
            registry,
            &backup.active_gen_dir,
            &backup.active_theme_name,
        )
        .err();
        // Best effort: align the on-screen cursor with the rolled-back registry.
        let _ = registry.refresh_cursors();
        return Err(with_rollback_error(refresh_err, rollback_err));
    }

    backup.active = false;
    save_backup(root, &backup)?;
    cleanup_generation_dirs(root, None);

    Ok(RestoreOutcome {
        restored_theme_id: backup.active_theme_id,
        restored_theme_name: backup.active_theme_name,
        backup_path: backup_path(root),
    })
}

pub fn current_slot_file(slot: &SlotDef) -> &'static str {
    slot.file
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cur::verify_cur;
    use crate::ani::verify_ani;
    use crate::theme::Theme;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(name: &str) -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "paw-cursor-core-registry-{name}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn seeded_registry() -> MockRegistry {
        let mut reg = MockRegistry::new();
        reg.write_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE, 1)
            .unwrap();
        reg.write_string(
            CURSORS_SUBKEY,
            DEFAULT_VALUE_NAME,
            RegStringKind::RegExpandSz,
            r"%LOCALAPPDATA%\Microsoft\Windows\Cursors\Windows Default",
        )
        .unwrap();
        // Deliberately non-canonical casing to verify ASCII case-insensitive
        // update and original key casing preservation.
        reg.write_string(
            CURSORS_SUBKEY,
            "arrow",
            RegStringKind::RegExpandSz,
            r"%SystemRoot%\cursors\aero_arrow.cur",
        )
        .unwrap();
        reg.write_string(
            CURSORS_SUBKEY,
            "Help",
            RegStringKind::RegSz,
            r"C:\CustomCursors\help.cur",
        )
        .unwrap();
        reg.write_string(
            CURSORS_SUBKEY,
            "crosshair",
            RegStringKind::RegExpandSz,
            r"%SystemRoot%\cursors\aero_cross.cur",
        )
        .unwrap();
        reg.write_string(
            CURSORS_SUBKEY,
            "ibeam",
            RegStringKind::RegSz,
            r"C:\CustomCursors\ibeam.cur",
        )
        .unwrap();
        reg
    }

    fn orange_theme() -> Theme {
        Theme::builtin_themes()
            .unwrap()
            .into_iter()
            .find(|t| t.id == "orange")
            .unwrap()
    }

    fn black_theme() -> Theme {
        Theme::builtin_themes()
            .unwrap()
            .into_iter()
            .find(|t| t.id == "black")
            .unwrap()
    }

    #[test]
    fn apply_snapshots_backup_before_writes_and_preserves_case() {
        let root = temp_root("apply");
        let mut reg = seeded_registry();
        let theme = orange_theme();
        let scale = CursorScale::new_clamped(0.75);
        let options = ApplyOptions {
            now_ms: 1_700_000_000_123,
            pid: 4321,
            seq: 7,
        };
        let outcome = apply_theme(&theme, scale, &root, &mut reg, options).unwrap();

        assert_eq!(outcome.theme_id, "orange");
        assert_eq!(outcome.theme_name, "橘猫爪");
        assert_eq!(outcome.scale, 0.75);
        assert_eq!(outcome.exported_files.len(), 12);
        assert!(outcome.gen_dir.ends_with("Active/gen-1700000000123-4321-7"));
        assert_eq!(outcome.backup_path, root.join("backup.json"));

        // All 12 generated files exist and pass structural verification.
        for state in crate::theme::STATIC_STATES {
            let path = outcome.gen_dir.join(format!("{state}.cur"));
            let bytes = fs::read(&path).unwrap();
            let info = verify_cur(&bytes).unwrap();
            assert_eq!(info.entries.len(), 4);
        }
        let ani_bytes = fs::read(outcome.gen_dir.join("wait.ani")).unwrap();
        let ani = verify_ani(&ani_bytes).unwrap();
        assert_eq!(ani.frame_count, 126);
        assert_eq!(ani.default_rate, 2);
        assert_eq!(ani.frames[0].entries.len(), 3);

        // Backup snapshot keeps raw unexpanded strings and original key case.
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(backup.active);
        assert_eq!(backup.active_theme_id, "orange");
        assert_eq!(backup.active_theme_name, "橘猫爪");
        assert_eq!(backup.active_scale, 0.75);
        assert_eq!(
            backup.active_gen_dir,
            outcome.gen_dir.to_string_lossy().to_string()
        );
        assert_eq!(backup.scheme_source, SchemeSourceBackup { exists: true, value: Some(1) });
        assert_eq!(
            backup.default_scheme,
            StringBackup {
                exists: true,
                value_type: Some(RegStringKind::RegExpandSz),
                value: Some(r"%LOCALAPPDATA%\Microsoft\Windows\Cursors\Windows Default".into()),
            }
        );
        assert_eq!(backup.slots.len(), 17);
        let arrow_backup = backup.slots.iter().find(|s| s.key == "arrow").unwrap();
        assert_eq!(
            arrow_backup,
            &SlotBackup {
                key: "arrow".into(),
                exists: true,
                value_type: Some(RegStringKind::RegExpandSz),
                value: Some(r"%SystemRoot%\cursors\aero_arrow.cur".into()),
            }
        );
        let ibeam_backup = backup.slots.iter().find(|s| s.key == "ibeam").unwrap();
        assert_eq!(ibeam_backup.value_type, Some(RegStringKind::RegSz));
        let wait_backup = backup.slots.iter().find(|s| s.key == "Wait").unwrap();
        assert!(!wait_backup.exists);
        assert_eq!(wait_backup.value_type, None);
        assert_eq!(wait_backup.value, None);

        // Raw JSON field contract.
        let raw: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("backup.json")).unwrap()).unwrap();
        for field in [
            "active",
            "active_theme_id",
            "active_theme_name",
            "active_scale",
            "active_gen_dir",
            "scheme_source",
            "default_scheme",
            "slots",
        ] {
            assert!(raw.get(field).is_some(), "missing backup field {field}");
        }
        assert_eq!(raw["default_scheme"]["value_type"], "REG_EXPAND_SZ");
        assert_eq!(raw["scheme_source"]["value"], 1);

        // Registry now points to the new generated files with REG_SZ, while
        // existing value key casing is preserved ("arrow", "ibeam").
        assert_eq!(reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(), Some(0));
        let default_now = reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap().unwrap();
        assert_eq!(default_now.kind, RegStringKind::RegSz);
        assert_eq!(default_now.value, "橘猫爪");
        for slot in SLOT_DEFS {
            let stored = reg.query_string(CURSORS_SUBKEY, slot.role).unwrap().unwrap();
            assert_eq!(stored.kind, RegStringKind::RegSz, "slot {}", slot.role);
            assert!(!stored.value.contains(r"\\?\"));
            assert!(
                stored.value.ends_with(slot.file),
                "slot {} -> {}",
                slot.role,
                stored.value
            );
            assert!(Path::new(&stored.value).is_file(), "missing {}", stored.value);
        }
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, "arrow").unwrap().unwrap().name,
            "arrow"
        );
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, "IBeam").unwrap().unwrap().name,
            "ibeam"
        );
        assert_eq!(reg.refresh_count, 1);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn repeat_apply_never_overwrites_original_snapshot_and_cleans_old_gen() {
        let root = temp_root("reapply");
        let mut reg = seeded_registry();
        let first = apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 1000, pid: 11, seq: 1 },
        )
        .unwrap();
        let original_backup = load_backup(&root).unwrap().unwrap();

        let second = apply_theme(
            &black_theme(),
            CursorScale::new_clamped(0.5),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 2000, pid: 11, seq: 2 },
        )
        .unwrap();
        assert_ne!(first.gen_dir, second.gen_dir);
        assert!(!first.gen_dir.exists(), "old generation dir should be swept");
        assert!(second.gen_dir.exists());

        let backup = load_backup(&root).unwrap().unwrap();
        assert_eq!(backup.active_theme_id, "black");
        assert_eq!(backup.active_scale, 0.5);
        assert_eq!(
            backup.active_gen_dir,
            second.gen_dir.to_string_lossy().to_string()
        );
        // Snapshot fields untouched by the second apply.
        assert_eq!(backup.scheme_source, original_backup.scheme_source);
        assert_eq!(backup.default_scheme, original_backup.default_scheme);
        assert_eq!(backup.slots, original_backup.slots);
        assert!(backup.active);
        assert_eq!(reg.refresh_count, 2);

        // All slot paths point at the new generation directory.
        for slot in SLOT_DEFS {
            let stored = reg.query_string(CURSORS_SUBKEY, slot.role).unwrap().unwrap();
            assert!(stored.value.contains("gen-2000-11-2"));
            assert!(Path::new(&stored.value).is_file());
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn apply_avoids_generation_directory_collisions() {
        let root = temp_root("collision");
        let mut reg = MockRegistry::new();
        let active = active_dir(&root);
        fs::create_dir_all(active.join("gen-5000-99-3")).unwrap();
        let outcome = apply_theme(
            &orange_theme(),
            CursorScale::default(),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 5000, pid: 99, seq: 3 },
        )
        .unwrap();
        assert!(outcome.gen_dir.ends_with("gen-5000-99-4"));
        assert!(outcome.gen_dir.is_dir());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn restore_writes_exact_types_raw_strings_keys_and_deletes_absent_slots() {
        let root = temp_root("restore");
        let mut reg = seeded_registry();
        let original_default = reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap();
        let original_arrow = reg.query_string(CURSORS_SUBKEY, "arrow").unwrap();
        let original_help = reg.query_string(CURSORS_SUBKEY, "Help").unwrap();
        let original_ibeam = reg.query_string(CURSORS_SUBKEY, "ibeam").unwrap();
        let original_cross = reg.query_string(CURSORS_SUBKEY, "crosshair").unwrap();

        let outcome = apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 9000, pid: 7, seq: 1 },
        )
        .unwrap();
        assert!(outcome.gen_dir.exists());

        let restored = restore_theme(&root, &mut reg).unwrap();
        assert_eq!(restored.restored_theme_id, "orange");
        assert_eq!(reg.refresh_count, 2);

        assert_eq!(reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(), Some(1));
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap(),
            original_default
        );
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, "Arrow").unwrap(),
            original_arrow
        );
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, "help").unwrap(),
            original_help
        );
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, "IBeam").unwrap(),
            original_ibeam
        );
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, "crosshair").unwrap(),
            original_cross
        );
        // Original key casing is preserved in the restored registry.
        assert_eq!(original_arrow.unwrap().name, "arrow");
        assert_eq!(original_help.unwrap().name, "Help");
        assert_eq!(original_ibeam.unwrap().name, "ibeam");

        // Slots that did not exist originally were deleted.
        for absent in ["Wait", "AppStarting", "No", "SizeNS", "SizeWE", "Person"] {
            assert_eq!(
                reg.query_string(CURSORS_SUBKEY, absent).unwrap(),
                None,
                "slot {absent} should be removed"
            );
        }

        let backup = load_backup(&root).unwrap().unwrap();
        assert!(!backup.active);
        assert!(!outcome.gen_dir.exists(), "gen dir should be cleaned");
        // Second restore has no active session.
        assert!(restore_theme(&root, &mut reg).is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn restore_clears_slots_when_original_scheme_had_no_values() {
        let root = temp_root("restore-empty");
        let mut reg = MockRegistry::new();
        apply_theme(
            &orange_theme(),
            CursorScale::default(),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 1, pid: 1, seq: 1 },
        )
        .unwrap();
        restore_theme(&root, &mut reg).unwrap();
        assert_eq!(reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(), None);
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap(),
            None
        );
        for slot in SLOT_DEFS {
            assert_eq!(reg.query_string(CURSORS_SUBKEY, slot.role).unwrap(), None);
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn refresh_failure_keeps_active_flag_for_retry() {
        let root = temp_root("refresh-fail");
        let mut reg = seeded_registry();
        apply_theme(
            &orange_theme(),
            CursorScale::default(),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 100, pid: 5, seq: 1 },
        )
        .unwrap();
        reg.fail_refresh = true;
        assert!(restore_theme(&root, &mut reg).is_err());
        assert!(load_backup(&root).unwrap().unwrap().active);
        // Apply refresh + failed restore refresh + best-effort rollback refresh.
        assert_eq!(reg.refresh_count, 3);

        reg.fail_refresh = false;
        restore_theme(&root, &mut reg).unwrap();
        assert!(!load_backup(&root).unwrap().unwrap().active);
        assert_eq!(reg.refresh_count, 4);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn apply_refresh_failure_rolls_back_registry_and_backup_to_system_state() {
        let root = temp_root("apply-refresh-fail-system");
        let mut reg = seeded_registry();
        let original_scheme = reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap();
        let original_default = reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap();
        let original_arrow = reg.query_string(CURSORS_SUBKEY, "arrow").unwrap();
        let original_help = reg.query_string(CURSORS_SUBKEY, "Help").unwrap();
        reg.fail_refresh = true;

        let err = apply_theme(
            &orange_theme(),
            CursorScale::default(),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 100, pid: 5, seq: 1 },
        )
        .unwrap_err();
        assert!(err.to_string().contains("refresh"));
        // Failed refresh followed by one best-effort refresh of the rollback.
        assert_eq!(reg.refresh_count, 2);

        // Registry is back to the original snapshot and no stale active backup
        // suggests a paw is applied.
        assert_eq!(reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(), original_scheme);
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap(),
            original_default
        );
        assert_eq!(reg.query_string(CURSORS_SUBKEY, "arrow").unwrap(), original_arrow);
        assert_eq!(reg.query_string(CURSORS_SUBKEY, "Help").unwrap(), original_help);
        for absent in ["Wait", "AppStarting", "No", "Person"] {
            assert_eq!(reg.query_string(CURSORS_SUBKEY, absent).unwrap(), None);
        }
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(!backup.active);
        assert!(!root.join("Active").join("gen-100-5-1").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn switch_theme_refresh_failure_keeps_previous_active_theme_consistent() {
        let root = temp_root("apply-refresh-fail-switch");
        let mut reg = seeded_registry();
        let first = apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 1000, pid: 5, seq: 1 },
        )
        .unwrap();
        assert_eq!(reg.refresh_count, 1);
        let original_snapshot = load_backup(&root).unwrap().unwrap();
        reg.fail_refresh = true;

        let err = apply_theme(
            &black_theme(),
            CursorScale::new_clamped(0.5),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 2000, pid: 5, seq: 2 },
        )
        .unwrap_err();
        assert!(err.to_string().contains("refresh"));
        // First apply + failed switch refresh + rollback refresh.
        assert_eq!(reg.refresh_count, 3);

        // Backup metadata and registry pointers both stay on the previous
        // active orange generation so UI rollback and relaunch agree.
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(backup.active);
        assert_eq!(backup.active_theme_id, "orange");
        assert_eq!(backup.active_theme_name, "橘猫爪");
        assert_eq!(backup.active_scale, 0.75);
        assert_eq!(
            backup.active_gen_dir,
            first.gen_dir.to_string_lossy().to_string()
        );
        assert_eq!(reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(), Some(0));
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap().unwrap().value,
            "橘猫爪"
        );
        for slot in SLOT_DEFS {
            let stored = reg.query_string(CURSORS_SUBKEY, slot.role).unwrap().unwrap();
            assert_eq!(stored.kind, RegStringKind::RegSz, "slot {}", slot.role);
            assert!(
                stored.value.contains("gen-1000-5-1"),
                "slot {} -> {}",
                slot.role,
                stored.value
            );
            assert!(Path::new(&stored.value).is_file(), "missing {}", stored.value);
        }
        assert!(first.gen_dir.exists(), "previous active generation must remain");
        assert!(!root.join("Active").join("gen-2000-5-2").exists());
        assert_eq!(backup.scheme_source, original_snapshot.scheme_source);
        assert_eq!(backup.default_scheme, original_snapshot.default_scheme);
        assert_eq!(backup.slots, original_snapshot.slots);

        // Once refresh works again, switching themes succeeds normally.
        reg.fail_refresh = false;
        let second = apply_theme(
            &black_theme(),
            CursorScale::new_clamped(0.5),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 3000, pid: 5, seq: 3 },
        )
        .unwrap();
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(backup.active);
        assert_eq!(backup.active_theme_id, "black");
        assert_eq!(backup.active_scale, 0.5);
        assert_eq!(
            backup.active_gen_dir,
            second.gen_dir.to_string_lossy().to_string()
        );
        assert!(!first.gen_dir.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn restore_refresh_failure_restores_active_registry_state_for_retry() {
        let root = temp_root("restore-refresh-fail-consistent");
        let mut reg = seeded_registry();
        let original_default = reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap();
        let applied = apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 4000, pid: 9, seq: 1 },
        )
        .unwrap();
        reg.fail_refresh = true;

        assert!(restore_theme(&root, &mut reg).is_err());
        // Apply refresh + failed restore refresh + rollback refresh.
        assert_eq!(reg.refresh_count, 3);
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(backup.active);
        assert_eq!(backup.active_gen_dir, applied.gen_dir.to_string_lossy().to_string());
        // Registry still matches the active paw generation, not the system
        // snapshot that the failed restore had written before refreshing.
        assert_eq!(reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(), Some(0));
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap().unwrap().value,
            "橘猫爪"
        );
        for slot in SLOT_DEFS {
            let stored = reg.query_string(CURSORS_SUBKEY, slot.role).unwrap().unwrap();
            assert_eq!(stored.kind, RegStringKind::RegSz, "slot {}", slot.role);
            assert!(stored.value.ends_with(slot.file), "slot {} -> {}", slot.role, stored.value);
            assert!(Path::new(&stored.value).is_file(), "missing {}", stored.value);
        }
        assert!(applied.gen_dir.exists());

        // Retrying restore with a working refresh clears the active flag and
        // restores the original snapshot.
        reg.fail_refresh = false;
        restore_theme(&root, &mut reg).unwrap();
        assert_eq!(reg.refresh_count, 4);
        assert!(!load_backup(&root).unwrap().unwrap().active);
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap(),
            original_default
        );
        assert!(!applied.gen_dir.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn restore_partial_snapshot_write_failure_rolls_back_to_active_state() {
        let root = temp_root("restore-write-fail");
        let mut reg = seeded_registry();
        let applied = apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 4100, pid: 9, seq: 1 },
        )
        .unwrap();
        assert_eq!(reg.refresh_count, 1);

        // Let the first snapshot write (Scheme Source) succeed and fail the
        // second ((Default)), leaving the registry half restored.
        reg.fail_write_at = Some(reg.write_count + 2);
        let err = restore_theme(&root, &mut reg).unwrap_err();
        assert!(err.to_string().contains("mock registry write failure"));
        // No initial refresh happened (the write failed first); the rollback
        // performs the one best-effort refresh.
        assert_eq!(reg.refresh_count, 2);

        let backup = load_backup(&root).unwrap().unwrap();
        assert!(backup.active);
        assert_eq!(backup.active_gen_dir, applied.gen_dir.to_string_lossy().to_string());
        assert_eq!(reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(), Some(0));
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, DEFAULT_VALUE_NAME).unwrap().unwrap().value,
            "橘猫爪"
        );
        for slot in SLOT_DEFS {
            let stored = reg.query_string(CURSORS_SUBKEY, slot.role).unwrap().unwrap();
            assert_eq!(stored.kind, RegStringKind::RegSz, "slot {}", slot.role);
            assert!(stored.value.ends_with(slot.file), "slot {} -> {}", slot.role, stored.value);
            assert!(Path::new(&stored.value).is_file(), "missing {}", stored.value);
        }
        assert!(applied.gen_dir.exists());

        // A later retry succeeds normally.
        reg.fail_write_at = None;
        restore_theme(&root, &mut reg).unwrap();
        assert_eq!(reg.refresh_count, 3);
        assert!(!load_backup(&root).unwrap().unwrap().active);
        assert!(!applied.gen_dir.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn rollback_failure_is_included_in_returned_error() {
        let root = temp_root("rollback-fail");
        let mut reg = seeded_registry();
        reg.fail_refresh = true;
        // Apply performs 17 slot writes + Scheme Source + (Default) = 19
        // writes; fail the first rollback write right after the refresh fails.
        reg.fail_write_at = Some(reg.write_count + 20);
        let err = apply_theme(
            &orange_theme(),
            CursorScale::default(),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 500, pid: 5, seq: 1 },
        )
        .unwrap_err();
        let message = err.to_string();
        assert!(message.contains("mock refresh failure"), "{message}");
        assert!(message.contains("回滚也失败"), "{message}");
        assert!(message.contains("mock registry write failure"), "{message}");
        assert_eq!(reg.refresh_count, 2);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn apply_writes_backup_before_registry_mutations() {
        let root = temp_root("order");
        let mut reg = seeded_registry();
        reg.fail_writes = true;
        let err = apply_theme(
            &orange_theme(),
            CursorScale::default(),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 123, pid: 4, seq: 1 },
        );
        assert!(err.is_err());
        // Backup snapshot was atomically persisted before the failed write,
        // with the original registry values intact.
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(backup.active);
        assert_eq!(backup.scheme_source, SchemeSourceBackup { exists: true, value: Some(1) });
        assert_eq!(reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(), Some(1));
        // Registry write failed, so the generated files are still present for
        // a retry/restore cycle.
        assert!(root.join("Active").is_dir());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn checked_apply_aborts_when_generation_becomes_stale() {
        let root = temp_root("stale");
        let mut reg = seeded_registry();
        let snapshot = reg.clone();
        // Stale before backup/registry writes: clean gen dir and leave backup inactive.
        let err = apply_theme_checked(
            &orange_theme(),
            CursorScale::default(),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 1, pid: 1, seq: 1 },
            &|| false,
        );
        assert!(err.is_err());
        assert_eq!(reg.refresh_count, 0);
        assert_eq!(reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(), Some(1));
        let backup = load_backup(&root).unwrap();
        assert!(backup.map(|b| !b.active).unwrap_or(true));
        assert_eq!(fs::read_dir(active_dir(&root)).unwrap().count(), 0);

        // Fresh apply still works with a live guard.
        let outcome = apply_theme_checked(
            &orange_theme(),
            CursorScale::default(),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 2, pid: 1, seq: 2 },
            &|| true,
        )
        .unwrap();
        assert_eq!(outcome.theme_id, "orange");
        let _ = snapshot;
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn mock_registry_updates_case_insensitively_and_preserves_name() {
        let mut reg = MockRegistry::new();
        reg.write_string(CURSORS_SUBKEY, "arrow", RegStringKind::RegSz, "old")
            .unwrap();
        reg.write_string(CURSORS_SUBKEY, "ARROW", RegStringKind::RegExpandSz, "new")
            .unwrap();
        let stored = reg.query_string(CURSORS_SUBKEY, "Arrow").unwrap().unwrap();
        assert_eq!(stored.name, "arrow");
        assert_eq!(stored.kind, RegStringKind::RegExpandSz);
        assert_eq!(stored.value, "new");
        reg.delete_value(CURSORS_SUBKEY, "aRrOw").unwrap();
        assert!(reg.query_string(CURSORS_SUBKEY, "Arrow").unwrap().is_none());
    }
}
