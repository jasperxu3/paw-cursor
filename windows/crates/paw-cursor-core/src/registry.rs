use crate::diagnostics;
use crate::error::{CoreError, Result};
use crate::export::export_theme_to_dir;
use crate::fsutil::atomic_write;
use crate::pathutil::{expand_env_vars, strip_verbatim_prefix_path};
use crate::scale::CursorScale;
use crate::slots::{
    ascii_eq_ignore_case, default_system_cursor_path, SlotDef, CURSORS_SUBKEY,
    DEFAULT_VALUE_NAME, SCHEME_SOURCE_VALUE, SLOT_DEFS,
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

    /// Preflight every generated `.cur`/`.ani` file before any registry write.
    /// The Win32 implementation uses `LoadImageW(..., IMAGE_CURSOR, ...)` and
    /// immediately destroys the handle; MockRegistry can simulate failures.
    fn preflight_cursor_files(&mut self, files: &[PathBuf]) -> Result<()>;

    /// Try `SystemParametersInfoW(SPI_SETCURSORS, ...)` only. `Ok(true)` means
    /// the API reported success; `Ok(false)` means it returned FALSE and the
    /// caller must run the per-slot `SetSystemCursor` fallback.
    fn spi_set_cursors(&mut self) -> Result<bool>;

    /// Install one system cursor slot from a file (fallback path).
    /// Win32 implementation: `LoadImageW` + `SetSystemCursor(hcur, OCR_*)`.
    fn install_system_cursor(&mut self, slot: &SlotDef, path: &Path) -> Result<()>;

    /// Whether a fallback cursor file exists on disk. The Win32 implementation
    /// checks the real filesystem; MockRegistry can simulate missing default
    /// files so tests stay platform-independent.
    fn fallback_file_exists(&self, path: &Path) -> bool {
        path.is_file()
    }

    /// Record a skipped fallback slot: it is not a failure, only a warning.
    fn note_fallback_skip(&mut self, root: &Path, slot: &SlotDef, reason: &str) {
        log_fallback_skip(root, slot, reason);
    }

    /// Refresh system cursors. First tries SPI_SETCURSORS; when it returns
    /// FALSE (including the fWinIni=0 retry inside `spi_set_cursors`), falls
    /// back to loading and installing every slot that has a cursor file to
    /// load. Slots whose restored value is empty and which have no Windows
    /// default file (IBeam/crosshair) or whose default file is missing are
    /// skipped with a warning instead of failing. Returning Err keeps the
    /// active backup flag set so restore can be retried safely.
    fn refresh_cursors(&mut self, root: &Path) -> Result<()> {
        if self.spi_set_cursors()? {
            return Ok(());
        }
        let mut failed_slots: Vec<&'static str> = Vec::new();
        let mut first_error: Option<CoreError> = None;
        for slot in SLOT_DEFS {
            let stored = match self.query_string(CURSORS_SUBKEY, slot.role) {
                Ok(value) => value,
                Err(err) => {
                    failed_slots.push(slot.role);
                    if first_error.is_none() {
                        first_error = Some(err);
                    }
                    continue;
                }
            };
            let raw = stored.map(|value| value.value).unwrap_or_default();
            match resolve_fallback_cursor(&slot, &raw) {
                FallbackCursor::Skip(reason) => self.note_fallback_skip(root, &slot, &reason),
                FallbackCursor::Install(path) => {
                    if let Err(err) = self.install_system_cursor(&slot, &path) {
                        failed_slots.push(slot.role);
                        if first_error.is_none() {
                            first_error = Some(err);
                        }
                    }
                }
                FallbackCursor::Default(path) => {
                    if self.fallback_file_exists(&path) {
                        if let Err(err) = self.install_system_cursor(&slot, &path) {
                            failed_slots.push(slot.role);
                            if first_error.is_none() {
                                first_error = Some(err);
                            }
                        }
                    } else {
                        self.note_fallback_skip(
                            root,
                            &slot,
                            &format!(
                                "default file not found ({}), relies on SPI reload / next logon",
                                path.display()
                            ),
                        );
                    }
                }
            }
        }
        if let Some(first) = first_error {
            let code = first.code();
            return Err(CoreError::with_optional_code(
                code,
                format!(
                    "fallback refresh failed for {}/{} slots ({}); first error: {first}",
                    failed_slots.len(),
                    SLOT_DEFS.len(),
                    failed_slots.join(",")
                ),
            ));
        }
        Ok(())
    }
}

enum FallbackCursor {
    Install(PathBuf),
    Default(PathBuf),
    Skip(String),
}

fn resolve_fallback_cursor(slot: &SlotDef, raw_registry_value: &str) -> FallbackCursor {
    let trimmed = raw_registry_value.trim().trim_matches('"');
    if !trimmed.is_empty() {
        return FallbackCursor::Install(PathBuf::from(expand_env_vars(trimmed)));
    }
    match default_system_cursor_path(slot.role) {
        Some(path) => FallbackCursor::Default(path),
        None => FallbackCursor::Skip(
            "no default file, relies on SPI reload / next logon".to_string(),
        ),
    }
}

fn log_fallback_skip(root: &Path, slot: &SlotDef, reason: &str) {
    diagnostics::log_warning(
        root,
        "refresh",
        "fallback_skip",
        &format!("slot={} skipped: {reason}", slot.role),
        "",
    );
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
    /// Fail the whole refresh (SPI stage) with a mock error.
    pub fail_refresh: bool,
    /// Simulate SPI_SETCURSORS returning FALSE so the fallback path runs.
    pub spi_fails: bool,
    /// When `spi_fails` is true, simulate the fWinIni=0 retry succeeding.
    pub spi_second_succeeds: bool,
    /// Simulate one fallback slot failure: (slot role, Win32 error code).
    pub fallback_fail_slot: Option<(String, u32)>,
    pub fallback_install_count: usize,
    pub installed_cursors: Vec<(String, String)>,
    /// Default cursor file names that should be treated as missing.
    pub missing_fallback_files: Vec<String>,
    /// Fallback slots skipped (not failures) during refresh.
    pub fallback_skipped_slots: Vec<String>,
    /// Preflight simulation: (file name, Win32 error code).
    pub fail_preflight_file: Option<(String, u32)>,
    pub preflight_count: usize,
    pub preflight_files: Vec<String>,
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

    fn preflight_cursor_files(&mut self, files: &[PathBuf]) -> Result<()> {
        self.preflight_count += 1;
        self.preflight_files = files
            .iter()
            .map(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| path.to_string_lossy().to_string())
            })
            .collect();
        if let Some((name, code)) = &self.fail_preflight_file {
            let failed = files
                .iter()
                .find(|path| path.file_name().and_then(|value| value.to_str()) == Some(name.as_str()))
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_else(|| name.clone());
            return Err(CoreError::with_code(
                *code,
                format!("光标文件加载失败：{failed}（错误 {code}）"),
            ));
        }
        Ok(())
    }

    fn spi_set_cursors(&mut self) -> Result<bool> {
        self.refresh_count += 1;
        if self.fail_refresh {
            Err("mock refresh failure".into())
        } else if self.spi_fails {
            Ok(self.spi_second_succeeds)
        } else {
            Ok(true)
        }
    }

    fn install_system_cursor(&mut self, slot: &SlotDef, path: &Path) -> Result<()> {
        self.fallback_install_count += 1;
        self.installed_cursors
            .push((slot.role.to_string(), path.to_string_lossy().to_string()));
        if let Some((failed_role, code)) = &self.fallback_fail_slot {
            if ascii_eq_ignore_case(failed_role, slot.role) {
                return Err(CoreError::with_code(
                    *code,
                    format!("光标槽位 {} 设置失败：{}（错误 {code}）", slot.role, path.display()),
                ));
            }
        }
        Ok(())
    }

    fn fallback_file_exists(&self, path: &Path) -> bool {
        let path_text = path.to_string_lossy().replace('/', "\\");
        !self.missing_fallback_files.iter().any(|missing| {
            ascii_eq_ignore_case(&path_text, missing)
                || path_text
                    .to_ascii_lowercase()
                    .ends_with(&format!("\\{}", missing.to_ascii_lowercase()))
        })
    }

    fn note_fallback_skip(&mut self, root: &Path, slot: &SlotDef, reason: &str) {
        self.fallback_skipped_slots.push(slot.role.to_string());
        log_fallback_skip(root, slot, reason);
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
/// 2. preflight-load every exported `.cur`/`.ani` (abort before registry);
/// 3. snapshot registry into `backup.json` atomically if no active backup
///    (never overwrite the original snapshot fields of an active backup);
/// 4. write 17 slot paths + `Scheme Source = 0` + `(Default)` display name;
/// 5. refresh cursors;
/// 6. best-effort clean old `gen-*` directories.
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
    diagnostics::append_simple(
        root,
        "apply",
        "start",
        None,
        &format!(
            "theme={} name=\"{}\" scale={}",
            theme.id,
            diagnostics::escape_log_field(&theme.name),
            scale.value()
        ),
    );
    let result = apply_theme_inner(theme, scale, root, registry, options, is_current);
    match &result {
        Ok(outcome) => diagnostics::append_simple(
            root,
            "apply",
            "end",
            Some("ok"),
            &format!(
                "theme={} gen_dir=\"{}\"",
                outcome.theme_id,
                diagnostics::escape_log_field(&outcome.gen_dir.to_string_lossy())
            ),
        ),
        Err(err) => diagnostics::append_simple(
            root,
            "apply",
            "end",
            Some("error"),
            &format!("error=\"{}\"", diagnostics::escape_log_field(&err.to_string())),
        ),
    }
    result
}

fn log_step_failure(
    root: &Path,
    op: &str,
    step: &str,
    err: &CoreError,
    extra: &str,
) {
    diagnostics::log_failure(
        root,
        op,
        step,
        &err.to_string(),
        err.code(),
        "not_called",
        extra,
    );
}

fn apply_theme_inner(
    theme: &Theme,
    scale: CursorScale,
    root: &Path,
    registry: &mut dyn CursorRegistry,
    options: ApplyOptions,
    is_current: &dyn Fn() -> bool,
) -> Result<ApplyOutcome> {
    let stale = || CoreError::new("cursor operation superseded");
    let gen_dir = match create_generation_dir(root, options) {
        Ok(dir) => dir,
        Err(err) => {
            log_step_failure(root, "apply", "create_generation_dir", &err, "");
            return Err(err);
        }
    };
    let exported = match export_theme_to_dir(theme, scale, &gen_dir) {
        Ok(files) => files,
        Err(err) => {
            log_step_failure(root, "apply", "export_theme", &err, "");
            let _ = fs::remove_dir_all(&gen_dir);
            return Err(err);
        }
    };
    let exported_files: Vec<String> = exported.into_iter().map(|file| file.name).collect();

    if !is_current() {
        let err = stale();
        log_step_failure(root, "apply", "stale_before_preflight", &err, "");
        let _ = fs::remove_dir_all(&gen_dir);
        return Err(err);
    }

    // Preflight-load every exported cursor file before touching backup or the
    // registry. Any unloadable file aborts the apply with no registry writes.
    let preflight_files: Vec<PathBuf> = exported_files
        .iter()
        .map(|name| PathBuf::from(strip_verbatim_prefix_path(&gen_dir.join(name))))
        .collect();
    if let Err(err) = registry.preflight_cursor_files(&preflight_files) {
        log_step_failure(root, "apply", "preflight_cursor_files", &err, "");
        let _ = fs::remove_dir_all(&gen_dir);
        return Err(err);
    }

    let gen_dir_string = strip_verbatim_prefix_path(&gen_dir);
    let existing = match load_backup(root) {
        Ok(value) => value,
        Err(err) => {
            log_step_failure(root, "apply", "load_backup", &err, "");
            let _ = fs::remove_dir_all(&gen_dir);
            return Err(err);
        }
    };
    let previous_backup = existing.clone();
    let backup = match existing {
        Some(mut previous) if previous.active => {
            if previous.slots.len() != SLOT_DEFS.len() {
                let err = CoreError::new(
                    "active backup.json is missing original slot snapshots",
                );
                log_step_failure(root, "apply", "validate_backup", &err, "");
                let _ = fs::remove_dir_all(&gen_dir);
                return Err(err);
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
                    log_step_failure(root, "apply", "snapshot_registry", &err, "");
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
        let err = stale();
        log_step_failure(root, "apply", "stale_before_save_backup", &err, "");
        let _ = fs::remove_dir_all(&gen_dir);
        return Err(err);
    }
    if let Err(err) = save_backup(root, &backup) {
        log_step_failure(root, "apply", "save_backup", &err, "");
        let _ = fs::remove_dir_all(&gen_dir);
        return Err(err);
    }
    if !is_current() {
        let err = stale();
        log_step_failure(root, "apply", "stale_after_save_backup", &err, "");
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
        return Err(err);
    }

    for slot in SLOT_DEFS {
        let file_path = strip_verbatim_prefix_path(&gen_dir.join(slot.file));
        if let Err(err) = registry.write_string(
            CURSORS_SUBKEY,
            slot.role,
            RegStringKind::RegSz,
            &file_path,
        ) {
            log_step_failure(
                root,
                "apply",
                "write_registry_slot",
                &err,
                &format!("slot={}", slot.role),
            );
            return Err(err);
        }
    }
    if let Err(err) = registry.write_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE, 0) {
        log_step_failure(root, "apply", "write_scheme_source", &err, "");
        return Err(err);
    }
    if let Err(err) = registry.write_string(
        CURSORS_SUBKEY,
        DEFAULT_VALUE_NAME,
        RegStringKind::RegSz,
        &theme.name,
    ) {
        log_step_failure(root, "apply", "write_default_name", &err, "");
        return Err(err);
    }
    if let Err(refresh_err) = registry.refresh_cursors(root) {
        log_step_failure(root, "apply", "refresh_cursors", &refresh_err, "");
        // Registry writes already happened, so restore the state that both the
        // active backup and the UI rollback expect: either the previously
        // active paw generation or the original system snapshot.
        let mut rollback_err: Option<CoreError> = None;
        match previous_backup.as_ref().filter(|previous| previous.active) {
            Some(previous) => {
                let result = write_active_theme_state(
                    registry,
                    &previous.active_gen_dir,
                    &previous.active_theme_name,
                );
                record_rollback_error(root, "apply", &mut rollback_err, result);
                let result = save_backup(root, previous);
                record_rollback_error(root, "apply", &mut rollback_err, result);
            }
            None => {
                let result = write_snapshot_state(
                    registry,
                    &backup.scheme_source,
                    &backup.default_scheme,
                    &backup.slots,
                );
                record_rollback_error(root, "apply", &mut rollback_err, result);
                let mut inactive = backup.clone();
                inactive.active = false;
                let result = save_backup(root, &inactive);
                record_rollback_error(root, "apply", &mut rollback_err, result);
            }
        }
        // Best effort: align the on-screen cursor with the rolled-back registry.
        if let Err(err) = registry.refresh_cursors(root) {
            log_step_failure(root, "apply", "rollback_refresh", &err, "");
        }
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

fn record_rollback_error(
    root: &Path,
    op: &str,
    slot: &mut Option<CoreError>,
    result: Result<()>,
) {
    if let Err(err) = result {
        log_step_failure(root, op, "rollback", &err, "");
        if slot.is_none() {
            *slot = Some(err);
        }
    }
}

fn with_rollback_error(original: CoreError, rollback: Option<CoreError>) -> CoreError {
    match rollback {
        Some(rollback_err) => {
            let code = original
                .code()
                .or_else(|| rollback_err.code());
            CoreError::with_optional_code(
                code,
                format!("{original}；回滚也失败：{rollback_err}"),
            )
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
    diagnostics::append_simple(
        root,
        "restore",
        "start",
        None,
        &format!("root=\"{}\"", diagnostics::escape_log_field(&root.to_string_lossy())),
    );
    let result = restore_theme_inner(root, registry);
    match &result {
        Ok(outcome) => diagnostics::append_simple(
            root,
            "restore",
            "end",
            Some("ok"),
            &format!(
                "theme={} name=\"{}\"",
                outcome.restored_theme_id,
                diagnostics::escape_log_field(&outcome.restored_theme_name)
            ),
        ),
        Err(err) => diagnostics::append_simple(
            root,
            "restore",
            "end",
            Some("error"),
            &format!("error=\"{}\"", diagnostics::escape_log_field(&err.to_string())),
        ),
    }
    result
}

fn restore_theme_inner(root: &Path, registry: &mut dyn CursorRegistry) -> Result<RestoreOutcome> {
    let mut backup = match load_backup(root) {
        Ok(value) => value,
        Err(err) => {
            log_step_failure(root, "restore", "load_backup", &err, "");
            return Err(err);
        }
    };
    let mut backup = match backup.take() {
        Some(backup) if backup.active => backup,
        Some(_) => {
            let err = CoreError::from("no active cursor session to restore");
            log_step_failure(root, "restore", "validate_backup", &err, "");
            return Err(err);
        }
        None => {
            let err = CoreError::from("no backup.json found; nothing to restore");
            log_step_failure(root, "restore", "load_backup", &err, "");
            return Err(err);
        }
    };
    if backup.slots.len() != SLOT_DEFS.len() {
        let err = CoreError::new(format!(
            "backup.json has {} slot entries, expected {}",
            backup.slots.len(),
            SLOT_DEFS.len()
        ));
        log_step_failure(root, "restore", "validate_backup", &err, "");
        return Err(err);
    }

    if let Err(write_err) = write_snapshot_state(
        registry,
        &backup.scheme_source,
        &backup.default_scheme,
        &backup.slots,
    ) {
        log_step_failure(root, "restore", "restore_registry", &write_err, "");
        // A partial snapshot write leaves the registry mixed; point it back at
        // the active generation, keep `active=true` and return the write error.
        let rollback_err = write_active_theme_state(
            registry,
            &backup.active_gen_dir,
            &backup.active_theme_name,
        )
        .err();
        let mut rollback_slot = None;
        if let Some(err) = rollback_err {
            log_step_failure(root, "restore", "rollback", &err, "");
            rollback_slot = Some(err);
        }
        if let Err(err) = registry.refresh_cursors(root) {
            log_step_failure(root, "restore", "rollback_refresh", &err, "");
        }
        return Err(with_rollback_error(write_err, rollback_slot));
    }

    if let Err(refresh_err) = registry.refresh_cursors(root) {
        log_step_failure(root, "restore", "refresh_cursors", &refresh_err, "");
        // Keep registry, active backup flag and the App's reverted session in
        // agreement by restoring the active paw pointers until restore retries.
        let mut rollback_slot = None;
        if let Err(err) = write_active_theme_state(
            registry,
            &backup.active_gen_dir,
            &backup.active_theme_name,
        ) {
            log_step_failure(root, "restore", "rollback", &err, "");
            rollback_slot = Some(err);
        }
        // Best effort: align the on-screen cursor with the rolled-back registry.
        if let Err(err) = registry.refresh_cursors(root) {
            log_step_failure(root, "restore", "rollback_refresh", &err, "");
        }
        return Err(with_rollback_error(refresh_err, rollback_slot));
    }

    backup.active = false;
    if let Err(err) = save_backup(root, &backup) {
        log_step_failure(root, "restore", "save_backup", &err, "");
        return Err(err);
    }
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

    #[test]
    fn apply_preflight_failure_aborts_before_backup_and_registry_writes() {
        let root = temp_root("preflight-fail");
        let mut reg = seeded_registry();
        let writes_before = reg.write_count;
        reg.fail_preflight_file = Some(("text.cur".into(), 87));

        let err = apply_theme(
            &orange_theme(),
            CursorScale::default(),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 100, pid: 5, seq: 1 },
        )
        .unwrap_err();
        assert_eq!(err.code(), Some(87));
        let message = err.to_string();
        assert!(message.contains("text.cur"), "{message}");
        assert!(message.contains("87"), "{message}");

        assert_eq!(reg.preflight_count, 1);
        assert_eq!(reg.preflight_files.len(), 12, "all exported files checked");
        assert!(reg.preflight_files.contains(&"text.cur".to_string()));
        assert!(reg.preflight_files.contains(&"wait.ani".to_string()));
        assert_eq!(reg.write_count, writes_before, "no registry writes");
        assert_eq!(
            reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(),
            Some(1)
        );
        assert_eq!(reg.refresh_count, 0);
        assert!(load_backup(&root).unwrap().is_none());
        assert_eq!(fs::read_dir(active_dir(&root)).unwrap().count(), 0);

        let log = fs::read_to_string(diagnostics::log_path(&root)).unwrap();
        assert!(log.contains("op=apply phase=start"), "{log}");
        assert!(log.contains("op=apply phase=end status=error"), "{log}");
        assert!(log.contains("step=preflight_cursor_files"), "{log}");
        assert!(log.contains("text.cur"), "{log}");
        assert!(log.contains("last_error=87"), "{log}");
        assert!(log.contains("system_message="), "{log}");
        assert!(log.contains("windows_build="), "{log}");
        assert!(log.contains("dpi="), "{log}");
        assert!(log.contains("spi_return=not_called"), "{log}");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn apply_preflight_failure_preserves_previous_active_backup_and_registry() {
        let root = temp_root("preflight-preserve");
        let mut reg = seeded_registry();
        let first = apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 1000, pid: 5, seq: 1 },
        )
        .unwrap();
        let backup_before = fs::read(root.join("backup.json")).unwrap();
        let writes_before = reg.write_count;
        reg.fail_preflight_file = Some(("wait.ani".into(), 2));

        let err = apply_theme(
            &black_theme(),
            CursorScale::new_clamped(0.5),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 2000, pid: 5, seq: 2 },
        )
        .unwrap_err();
        assert!(err.to_string().contains("wait.ani"), "{err}");
        assert_eq!(err.code(), Some(2));
        assert_eq!(reg.write_count, writes_before);
        assert_eq!(fs::read(root.join("backup.json")).unwrap(), backup_before);
        assert!(first.gen_dir.exists());
        assert_eq!(fs::read_dir(active_dir(&root)).unwrap().count(), 1);
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(backup.active);
        assert_eq!(backup.active_theme_id, "orange");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn apply_fallback_succeeds_when_spi_returns_false_and_installs_all_17_slots() {
        let root = temp_root("fallback-ok");
        let mut reg = seeded_registry();
        reg.spi_fails = true;

        let outcome = apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 300, pid: 5, seq: 1 },
        )
        .unwrap();
        assert!(outcome.gen_dir.is_dir());
        assert_eq!(reg.refresh_count, 1);
        assert_eq!(reg.fallback_install_count, 17);
        assert_eq!(reg.installed_cursors.len(), 17);
        for slot in SLOT_DEFS {
            let installed = reg
                .installed_cursors
                .iter()
                .find(|(role, _)| ascii_eq_ignore_case(role, slot.role))
                .unwrap_or_else(|| panic!("slot {} was not installed", slot.role));
            assert!(installed.1.ends_with(slot.file), "{} -> {}", slot.role, installed.1);
        }
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(backup.active);
        assert_eq!(backup.active_theme_id, "orange");
        let log = fs::read_to_string(diagnostics::log_path(&root)).unwrap();
        assert!(log.contains("op=apply phase=end status=ok"), "{log}");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn apply_fallback_single_slot_failure_fails_and_rolls_back() {
        let root = temp_root("fallback-fail-apply");
        let mut reg = seeded_registry();
        reg.spi_fails = true;
        reg.fallback_fail_slot = Some(("Wait".into(), 87));

        let err = apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 400, pid: 5, seq: 1 },
        )
        .unwrap_err();
        assert!(err.to_string().contains("fallback refresh failed"), "{err}");
        assert!(err.to_string().contains("Wait"), "{err}");
        assert_eq!(err.code(), Some(87));
        // Failed refresh + best-effort refresh of the rollback, both all-slot.
        assert_eq!(reg.refresh_count, 2);
        assert_eq!(reg.fallback_install_count, 34);

        assert_eq!(
            reg.query_dword(CURSORS_SUBKEY, SCHEME_SOURCE_VALUE).unwrap(),
            Some(1)
        );
        assert_eq!(
            reg.query_string(CURSORS_SUBKEY, "arrow").unwrap().unwrap().value,
            r"%SystemRoot%\cursors\aero_arrow.cur"
        );
        for absent in ["Wait", "AppStarting", "No", "Person"] {
            assert!(reg.query_string(CURSORS_SUBKEY, absent).unwrap().is_none());
        }
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(!backup.active);
        assert_eq!(fs::read_dir(active_dir(&root)).unwrap().count(), 0);
        let log = fs::read_to_string(diagnostics::log_path(&root)).unwrap();
        assert!(log.contains("step=refresh_cursors"), "{log}");
        assert!(log.contains("last_error=87"), "{log}");
        assert!(log.contains("spi_return=not_called"), "{log}");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn restore_fallback_uses_registry_paths_and_defaults_for_empty_slots() {
        let root = temp_root("fallback-restore-ok");
        let mut reg = seeded_registry();
        apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 500, pid: 5, seq: 1 },
        )
        .unwrap();
        assert_eq!(reg.fallback_install_count, 0);
        reg.spi_fails = true;
        reg.installed_cursors.clear();

        restore_theme(&root, &mut reg).unwrap();
        assert_eq!(reg.refresh_count, 2);
        assert_eq!(reg.fallback_install_count, 17);
        let installed: BTreeMap<&str, &str> = reg
            .installed_cursors
            .iter()
            .map(|(role, path)| (role.as_str(), path.as_str()))
            .collect();
        assert_eq!(installed.len(), 17);
        // Existing registry paths are used verbatim (expanded when needed).
        assert!(installed["Arrow"].ends_with("aero_arrow.cur"), "{:?}", installed["Arrow"]);
        assert!(installed["Help"].ends_with("CustomCursors\\help.cur"), "{:?}", installed["Help"]);
        assert!(installed["IBeam"].ends_with("CustomCursors\\ibeam.cur"), "{:?}", installed["IBeam"]);
        assert!(installed["crosshair"].ends_with("aero_cross.cur"), "{:?}", installed["crosshair"]);
        // Absent slots fall back to %SystemRoot%\Cursors\aero_* defaults.
        assert!(installed["Wait"].ends_with("aero_busy.ani"), "{:?}", installed["Wait"]);
        assert!(installed["AppStarting"].ends_with("aero_working.ani"), "{:?}", installed["AppStarting"]);
        assert!(installed["No"].ends_with("aero_unavail.cur"), "{:?}", installed["No"]);
        assert!(installed["SizeNS"].ends_with("aero_ns.cur"), "{:?}", installed["SizeNS"]);
        assert!(installed["Person"].ends_with("aero_person.cur"), "{:?}", installed["Person"]);
        assert!(!load_backup(&root).unwrap().unwrap().active);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn restore_fallback_skips_empty_ibeam_and_crosshair_without_failing() {
        let root = temp_root("fallback-restore-skip-builtin");
        let mut reg = seeded_registry();
        // The default Windows scheme registers empty values for these two
        // slots and uses built-in cursors, so restore must skip them.
        reg.delete_value(CURSORS_SUBKEY, "crosshair").unwrap();
        reg.delete_value(CURSORS_SUBKEY, "ibeam").unwrap();
        apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 510, pid: 5, seq: 1 },
        )
        .unwrap();
        reg.spi_fails = true;
        reg.installed_cursors.clear();

        restore_theme(&root, &mut reg).unwrap();
        assert_eq!(reg.refresh_count, 2);
        assert_eq!(reg.fallback_install_count, 15);
        assert_eq!(
            reg.fallback_skipped_slots,
            vec!["crosshair".to_string(), "IBeam".to_string()]
        );
        assert!(reg
            .installed_cursors
            .iter()
            .all(|(role, _)| !ascii_eq_ignore_case(role, "IBeam")
                && !ascii_eq_ignore_case(role, "crosshair")));
        // Slots with a default file still use the corrected default table.
        let installed: BTreeMap<&str, &str> = reg
            .installed_cursors
            .iter()
            .map(|(role, path)| (role.as_str(), path.as_str()))
            .collect();
        assert!(
            installed["SizeWE"].ends_with(r"\Cursors\aero_ew.cur"),
            "SizeWE -> {}",
            installed["SizeWE"]
        );
        assert!(!load_backup(&root).unwrap().unwrap().active);
        let log = fs::read_to_string(diagnostics::log_path(&root)).unwrap();
        assert!(log.contains("phase=warning"), "{log}");
        assert!(
            log.contains(
                "slot=IBeam skipped: no default file, relies on SPI reload / next logon"
            ),
            "{log}"
        );
        assert!(
            log.contains(
                "slot=crosshair skipped: no default file, relies on SPI reload / next logon"
            ),
            "{log}"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn restore_fallback_skips_missing_default_file_without_failing() {
        let root = temp_root("fallback-restore-skip-missing");
        let mut reg = seeded_registry();
        apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 520, pid: 5, seq: 1 },
        )
        .unwrap();
        reg.spi_fails = true;
        reg.installed_cursors.clear();
        reg.missing_fallback_files = vec!["aero_busy.ani".to_string()];

        restore_theme(&root, &mut reg).unwrap();
        assert_eq!(reg.fallback_install_count, 16);
        assert_eq!(reg.fallback_skipped_slots, vec!["Wait".to_string()]);
        assert!(reg
            .installed_cursors
            .iter()
            .all(|(role, _)| !ascii_eq_ignore_case(role, "Wait")));
        assert!(!load_backup(&root).unwrap().unwrap().active);
        let log = fs::read_to_string(diagnostics::log_path(&root)).unwrap();
        assert!(log.contains("slot=Wait skipped: default file not found"), "{log}");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn second_spi_retry_success_does_not_run_fallback() {
        let root = temp_root("spi-retry-ok");
        let mut reg = seeded_registry();
        reg.spi_fails = true;
        reg.spi_second_succeeds = true;

        let outcome = apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 530, pid: 5, seq: 1 },
        )
        .unwrap();
        assert!(outcome.gen_dir.is_dir());
        assert_eq!(reg.refresh_count, 1);
        assert_eq!(reg.fallback_install_count, 0);
        assert!(reg.installed_cursors.is_empty());
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(backup.active);
        assert_eq!(backup.active_theme_id, "orange");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn restore_fallback_failure_rolls_back_to_active_state_and_retries() {
        let root = temp_root("fallback-fail-restore");
        let mut reg = seeded_registry();
        let applied = apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 600, pid: 5, seq: 1 },
        )
        .unwrap();
        reg.spi_fails = true;
        reg.fallback_fail_slot = Some(("Help".into(), 5));

        let err = restore_theme(&root, &mut reg).unwrap_err();
        assert!(err.to_string().contains("fallback refresh failed"), "{err}");
        assert!(err.to_string().contains("Help"), "{err}");
        assert_eq!(err.code(), Some(5));
        assert_eq!(reg.refresh_count, 3);
        assert_eq!(reg.fallback_install_count, 34);
        let backup = load_backup(&root).unwrap().unwrap();
        assert!(backup.active);
        assert_eq!(backup.active_gen_dir, applied.gen_dir.to_string_lossy());
        assert!(applied.gen_dir.exists());
        for slot in SLOT_DEFS {
            let stored = reg.query_string(CURSORS_SUBKEY, slot.role).unwrap().unwrap();
            assert!(stored.value.ends_with(slot.file), "{} -> {}", slot.role, stored.value);
        }

        reg.spi_fails = false;
        reg.fallback_fail_slot = None;
        restore_theme(&root, &mut reg).unwrap();
        assert_eq!(reg.refresh_count, 4);
        assert!(!load_backup(&root).unwrap().unwrap().active);
        assert!(!applied.gen_dir.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn apply_and_restore_write_start_and_end_log_lines() {
        let root = temp_root("log-start-end");
        let mut reg = seeded_registry();
        apply_theme(
            &orange_theme(),
            CursorScale::new_clamped(0.75),
            &root,
            &mut reg,
            ApplyOptions { now_ms: 700, pid: 5, seq: 1 },
        )
        .unwrap();
        restore_theme(&root, &mut reg).unwrap();
        let log = fs::read_to_string(diagnostics::log_path(&root)).unwrap();
        let lines: Vec<&str> = log.lines().collect();
        assert!(lines.iter().any(|line| line.contains("op=apply phase=start")), "{log}");
        assert!(lines.iter().any(|line| line.contains("op=apply phase=end status=ok")), "{log}");
        assert!(lines.iter().any(|line| line.contains("op=restore phase=start")), "{log}");
        assert!(lines.iter().any(|line| line.contains("op=restore phase=end status=ok")), "{log}");
        // Every line is one timestamped single-line record.
        for line in lines {
            assert!(line.starts_with("20"), "{line}");
        }
        let _ = fs::remove_dir_all(root);
    }
}
