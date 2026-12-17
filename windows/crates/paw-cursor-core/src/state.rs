use crate::pathutil::strip_verbatim_prefix;
use crate::registry::{CursorRegistry, RegStringKind};
use crate::error::Result;

pub const SCALE_DEBOUNCE_MS: u64 = 150;
pub const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
pub const RUN_VALUE_NAME: &str = "PawCursor";

/// Read the current autostart command. A missing `Run` key or value is a
/// normal "not enabled" state, not an error.
pub fn read_autostart_command(registry: &dyn CursorRegistry) -> Result<Option<String>> {
    Ok(registry
        .query_string(RUN_SUBKEY, RUN_VALUE_NAME)?
        .map(|value| value.value))
}

/// Enable or disable launch-at-login via the per-user `Run` value.
pub fn update_autostart(
    registry: &mut dyn CursorRegistry,
    enable: bool,
    exe_path: &str,
) -> Result<()> {
    if enable {
        registry.write_string(
            RUN_SUBKEY,
            RUN_VALUE_NAME,
            RegStringKind::RegSz,
            &format_run_command(exe_path),
        )
    } else {
        registry.delete_value(RUN_SUBKEY, RUN_VALUE_NAME)
    }
}

/// Show the first-run tray hint only once, after the tray icon was added.
pub fn should_show_tray_hint(tray_added: bool, already_shown: bool) -> bool {
    tray_added && !already_shown
}

/// Monotonic operation generation used to serialize background cursor updates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OpGen(u64);

impl OpGen {
    pub fn new(initial: u64) -> Self {
        Self(initial)
    }

    pub fn current(&self) -> u64 {
        self.0
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(1);
        self.0
    }

    pub fn invalidate(&mut self) -> u64 {
        self.next()
    }

    pub fn is_current(&self, ticket: u64) -> bool {
        self.0 == ticket
    }

    pub fn is_stale(&self, ticket: u64) -> bool {
        self.0 != ticket
    }
}

pub fn op_is_current(current_gen: u64, ticket: u64) -> bool {
    current_gen == ticket
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaleDebouncer {
    delay_ms: u64,
    pending: Option<f64>,
    deadline_ms: Option<u64>,
}

impl ScaleDebouncer {
    pub fn new(delay_ms: u64) -> Self {
        Self {
            delay_ms,
            pending: None,
            deadline_ms: None,
        }
    }

    pub fn with_default_delay() -> Self {
        Self::new(SCALE_DEBOUNCE_MS)
    }

    pub fn on_change(&mut self, value: f64, now_ms: u64) -> u64 {
        self.pending = Some(value);
        let deadline = now_ms.saturating_add(self.delay_ms);
        self.deadline_ms = Some(deadline);
        deadline
    }

    pub fn poll(&mut self, now_ms: u64) -> Option<f64> {
        match self.deadline_ms {
            Some(deadline) if now_ms >= deadline => {
                self.deadline_ms = None;
                self.pending.take()
            }
            _ => None,
        }
    }

    pub fn flush_now(&mut self) -> Option<f64> {
        self.deadline_ms = None;
        self.pending.take()
    }

    pub fn cancel(&mut self) {
        self.deadline_ms = None;
        self.pending = None;
    }

    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn deadline_ms(&self) -> Option<u64> {
        self.deadline_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitAction {
    KeepCursor,
    RestoreSystemDefault,
}

pub fn quit_action(keep_cursor_on_quit: bool) -> QuitAction {
    if keep_cursor_on_quit {
        QuitAction::KeepCursor
    } else {
        QuitAction::RestoreSystemDefault
    }
}

pub fn should_restore_on_quit(keep_cursor_on_quit: bool) -> bool {
    !keep_cursor_on_quit
}

/// Wrap an executable path in double quotes (and strip verbatim prefix) for the
/// per-user `Run` registry value.
pub fn format_run_command(exe_path: &str) -> String {
    let cleaned = strip_verbatim_prefix(exe_path.trim());
    format!("\"{cleaned}\"")
}

pub fn unquote_executable(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    }
}

/// Compare the existing `Run` value (quoted or not) against the desired exe
/// path, ASCII case-insensitively, ignoring verbatim prefixes.
pub fn run_command_matches(existing: &str, desired_exe: &str) -> bool {
    let existing_clean = strip_verbatim_prefix(unquote_executable(existing));
    let desired_clean = strip_verbatim_prefix(desired_exe.trim());
    existing_clean.eq_ignore_ascii_case(&desired_clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn op_gen_invalidates_older_tickets() {
        let mut ops = OpGen::default();
        assert_eq!(ops.current(), 0);
        let first = ops.next();
        assert_eq!(first, 1);
        assert!(ops.is_current(first));
        let second = ops.next();
        assert!(ops.is_stale(first));
        assert!(ops.is_current(second));
        // Restore/quit invalidates in-flight apply tickets.
        let invalidate = ops.invalidate();
        assert_eq!(invalidate, 3);
        assert!(!op_is_current(ops.current(), second));
        assert!(op_is_current(ops.current(), invalidate));
    }

    #[test]
    fn debouncer_reschedules_and_flushes_after_150ms() {
        let mut debouncer = ScaleDebouncer::with_default_delay();
        assert_eq!(debouncer.on_change(20.0, 1_000), 1_150);
        assert_eq!(debouncer.poll(1_149), None);
        assert_eq!(debouncer.on_change(21.0, 1_100), 1_250);
        assert_eq!(debouncer.deadline_ms(), Some(1_250));
        assert_eq!(debouncer.poll(1_249), None);
        assert_eq!(debouncer.poll(1_250), Some(21.0));
        assert!(!debouncer.is_pending());
        assert_eq!(debouncer.poll(2_000), None);
    }

    #[test]
    fn debouncer_supports_immediate_flush_and_cancel() {
        let mut debouncer = ScaleDebouncer::with_default_delay();
        debouncer.on_change(24.0, 100);
        assert_eq!(debouncer.flush_now(), Some(24.0));
        assert_eq!(debouncer.flush_now(), None);

        debouncer.on_change(25.0, 100);
        debouncer.cancel();
        assert!(!debouncer.is_pending());
        assert_eq!(debouncer.poll(1_000), None);
        assert_eq!(debouncer.flush_now(), None);
    }

    #[test]
    fn quit_keep_decision_defaults_to_keep() {
        assert_eq!(quit_action(true), QuitAction::KeepCursor);
        assert_eq!(quit_action(false), QuitAction::RestoreSystemDefault);
        assert!(!should_restore_on_quit(true));
        assert!(should_restore_on_quit(false));
    }

    #[test]
    fn run_command_is_quoted_and_compared_case_insensitively() {
        assert_eq!(
            format_run_command(r"C:\Users\Cat\PawCursor.exe"),
            r#""C:\Users\Cat\PawCursor.exe""#
        );
        assert_eq!(
            format_run_command(r"\\?\C:\Program Files\PawCursor.exe"),
            r#""C:\Program Files\PawCursor.exe""#
        );
        assert_eq!(
            unquote_executable(r#""C:\Users\Cat\PawCursor.exe""#),
            r"C:\Users\Cat\PawCursor.exe"
        );
        assert_eq!(
            unquote_executable(r"C:\Users\Cat\PawCursor.exe"),
            r"C:\Users\Cat\PawCursor.exe"
        );
        assert!(run_command_matches(
            r#""c:\users\cat\pawcursor.exe""#,
            r"C:\Users\Cat\PawCursor.exe"
        ));
        assert!(run_command_matches(
            r"C:\USERS\CAT\PAWCURSOR.EXE",
            r"C:\Users\Cat\PawCursor.exe"
        ));
        assert!(run_command_matches(
            r#""\\?\C:\Users\Cat\PawCursor.exe""#,
            r"C:\Users\Cat\PawCursor.exe"
        ));
        // Extra arguments must not be treated as a match.
        assert!(!run_command_matches(
            r#""C:\Users\Cat\PawCursor.exe" --tray"#,
            r"C:\Users\Cat\PawCursor.exe"
        ));
        assert!(!run_command_matches(
            r"C:\Users\Cat\Other.exe",
            r"C:\Users\Cat\PawCursor.exe"
        ));
    }

    #[test]
    fn autostart_read_treats_missing_key_or_value_as_disabled() {
        use crate::registry::MockRegistry;

        let mut registry = MockRegistry::new();
        // Empty mock: neither the Run key nor the value exists.
        assert_eq!(read_autostart_command(&registry).unwrap(), None);

        update_autostart(&mut registry, true, r"C:\Paw\PawCursor.exe").unwrap();
        assert_eq!(
            read_autostart_command(&registry).unwrap().as_deref(),
            Some(r#""C:\Paw\PawCursor.exe""#)
        );

        // Key remains but value is absent -> disabled, not an error.
        update_autostart(&mut registry, false, "").unwrap();
        assert_eq!(read_autostart_command(&registry).unwrap(), None);
    }

    #[test]
    fn autostart_write_failure_still_returns_error() {
        use crate::registry::MockRegistry;

        let mut registry = MockRegistry::new();
        registry.fail_writes = true;
        assert!(update_autostart(&mut registry, true, r"C:\Paw\PawCursor.exe").is_err());
    }

    #[test]
    fn tray_hint_shows_once_only_after_successful_add() {
        assert!(!should_show_tray_hint(false, false));
        assert!(should_show_tray_hint(true, false));
        assert!(!should_show_tray_hint(true, true));
    }
}
