//! Pure eight-cell state / preference rules from `ui-redesign-v1` §5.
//!
//! These functions model the cross-platform decisions without touching the
//! registry, disk or Win32 so they can be unit-tested on any host.

use crate::config::Config;

pub const GRID_COLUMNS: usize = 4;
pub const GRID_ROWS: usize = 2;
pub const GRID_CELLS: usize = GRID_COLUMNS * GRID_ROWS;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupState {
    /// Stay on the system cursor and wait for the user to pick a paw.
    SystemDefault,
    /// An active backup session still owns the cursors; resume highlighting it.
    ResumeActiveTheme(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuitPlan {
    /// Keep the paw active with zero background process. If a debounced scale
    /// is pending on an active session it must be flushed before exiting.
    KeepCursor { flush_pending_scale: bool },
    /// Option A: restore the system cursors, clear `selected_theme_id` and the
    /// active session before exiting.
    RestoreAndClearSelection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreferenceKind {
    LaunchAtLogin,
    KeepCursorOnQuit,
    AppearanceMode,
    Language,
    UpdateChannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreferenceEffect {
    /// Preferences are saved only; never re-apply a paw while the desktop is
    /// on the system cursor (rule 5), and never restart an active apply.
    SaveOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScaleEffect {
    /// System cursor state: persist scale + preview only, do not touch cursors.
    SaveOnly,
    /// Active paw session: persist and re-render the system cursors at scale.
    ApplyActive { theme_id: String, scale: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionState {
    pub active: bool,
    pub selected_theme_id: Option<String>,
    pub keep_cursor_on_quit: bool,
}

impl SessionState {
    pub fn new(active: bool, selected_theme_id: Option<String>, keep_cursor_on_quit: bool) -> Self {
        Self {
            active,
            selected_theme_id,
            keep_cursor_on_quit,
        }
    }

    /// Rule 1 / backup resume: an active backup + selected theme only resumes
    /// when both are present. A stale `selected_theme_id` without an active
    /// backup means the desktop is already native.
    pub fn startup(backup_active: bool, selected_theme_id: Option<&str>) -> StartupState {
        match selected_theme_id.map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) if backup_active => StartupState::ResumeActiveTheme(id.to_string()),
            _ => StartupState::SystemDefault,
        }
    }

    pub fn from_config(config: &Config, backup_active: bool) -> Self {
        let selected = config.selected_theme_id.clone();
        let active = backup_active && selected.as_deref().is_some_and(|id| !id.trim().is_empty());
        let selected = if active { selected } else { None };
        Self {
            active,
            selected_theme_id: selected,
            keep_cursor_on_quit: config.keep_cursor_on_quit,
        }
    }

    /// Click a paw tile: starts or switches the active session.
    pub fn select_theme(&mut self, theme_id: &str, scale: f64) -> ScaleEffect {
        let id = theme_id.trim().to_string();
        self.active = true;
        self.selected_theme_id = Some(id.clone());
        ScaleEffect::ApplyActive {
            theme_id: id,
            scale,
        }
    }

    /// Restore system cursors: always allowed while a session is active, even
    /// if the original custom theme directory was deleted (rule 6). Clears the
    /// selection immediately so the next launch stays native (rule 1).
    pub fn restore_system(&mut self) -> bool {
        let had_session = self.active;
        self.active = false;
        self.selected_theme_id = None;
        had_session
    }

    /// Slider change: system state only saves and previews (rule 5); active
    /// session schedules a re-apply.
    pub fn set_scale(&self, scale: f64) -> ScaleEffect {
        match (&self.active, &self.selected_theme_id) {
            (true, Some(theme_id)) => ScaleEffect::ApplyActive {
                theme_id: theme_id.clone(),
                scale,
            },
            _ => ScaleEffect::SaveOnly,
        }
    }

    /// Toggling launch-at-login / keep / appearance / language / channel only
    /// persists preferences and never re-applies the paw.
    pub fn change_preference(&self, _kind: PreferenceKind) -> PreferenceEffect {
        PreferenceEffect::SaveOnly
    }

    /// Rule 3 (option A): with keep-off, save the clear selection and restore,
    /// otherwise keep the active session and flush any pending scale first.
    pub fn plan_quit(&mut self, pending_scale: bool) -> QuitPlan {
        if self.keep_cursor_on_quit {
            QuitPlan::KeepCursor {
                flush_pending_scale: pending_scale && self.active && self.selected_theme_id.is_some(),
            }
        } else {
            self.active = false;
            self.selected_theme_id = None;
            QuitPlan::RestoreAndClearSelection
        }
    }

    /// Right-top restore button only depends on active session state; the
    /// theme catalog may have lost a deleted custom directory (rule 6).
    pub fn can_restore(&self) -> bool {
        self.active
    }

    /// Cards should show a checkmark only when that theme is the active paw.
    pub fn is_theme_selected(&self, theme_id: &str) -> bool {
        self.active && self.selected_theme_id.as_deref() == Some(theme_id)
    }

    pub fn clear_selection_on_quit(config: &mut Config) {
        config.selected_theme_id = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(active_id: Option<&str>, keep: bool) -> Config {
        Config {
            selected_theme_id: active_id.map(str::to_string),
            keep_cursor_on_quit: keep,
            ..Config::default()
        }
    }

    #[test]
    fn rule1_restore_with_launch_at_login_stays_system_on_next_start() {
        let mut session = SessionState::new(true, Some("orange".into()), true);
        assert!(session.can_restore());
        assert!(session.restore_system());
        assert!(!session.active);
        assert_eq!(session.selected_theme_id, None);
        assert_eq!(SessionState::startup(true, None), StartupState::SystemDefault);
        // Even if the backup file is gone/inactive, a stale id stays native.
        assert_eq!(
            SessionState::startup(false, Some("orange")),
            StartupState::SystemDefault
        );
    }

    #[test]
    fn rule2_keep_on_quit_resumes_active_session_without_reapplying() {
        let cfg = config(Some("orange"), true);
        let session = SessionState::from_config(&cfg, true);
        assert!(session.active);
        assert_eq!(
            SessionState::startup(true, cfg.selected_theme_id.as_deref()),
            StartupState::ResumeActiveTheme("orange".into())
        );
        assert!(session.is_theme_selected("orange"));
        assert!(!session.is_theme_selected("black"));
    }

    #[test]
    fn rule3_option_a_restore_clears_selected_theme_on_quit() {
        let mut session = SessionState::new(true, Some("black".into()), false);
        let mut cfg = config(Some("black"), false);
        assert_eq!(session.plan_quit(true), QuitPlan::RestoreAndClearSelection);
        SessionState::clear_selection_on_quit(&mut cfg);
        assert_eq!(cfg.selected_theme_id, None);
        assert!(!session.active);
        assert_eq!(session.selected_theme_id, None);
        assert_eq!(SessionState::startup(false, cfg.selected_theme_id.as_deref()), StartupState::SystemDefault);
    }

    #[test]
    fn rule2_keep_on_quit_flushes_pending_scale_only_when_active() {
        let mut active = SessionState::new(true, Some("orange".into()), true);
        assert_eq!(
            active.plan_quit(true),
            QuitPlan::KeepCursor { flush_pending_scale: true }
        );
        assert_eq!(
            active.plan_quit(false),
            QuitPlan::KeepCursor { flush_pending_scale: false }
        );
        let mut inactive = SessionState::new(false, None, true);
        assert_eq!(
            inactive.plan_quit(true),
            QuitPlan::KeepCursor { flush_pending_scale: false }
        );
    }

    #[test]
    fn rule5_system_state_preferences_and_scale_never_reapply_paw() {
        let session = SessionState::new(false, None, true);
        assert_eq!(session.set_scale(0.75), ScaleEffect::SaveOnly);
        for kind in [
            PreferenceKind::LaunchAtLogin,
            PreferenceKind::KeepCursorOnQuit,
            PreferenceKind::AppearanceMode,
            PreferenceKind::Language,
            PreferenceKind::UpdateChannel,
        ] {
            assert_eq!(session.change_preference(kind), PreferenceEffect::SaveOnly);
        }
        // Active session scale does re-apply.
        let active = SessionState::new(true, Some("orange".into()), true);
        assert_eq!(
            active.set_scale(0.75),
            ScaleEffect::ApplyActive {
                theme_id: "orange".into(),
                scale: 0.75
            }
        );
    }

    #[test]
    fn rule6_restore_is_available_when_custom_theme_disappears() {
        let mut session = SessionState::new(true, Some("deleted-custom".into()), true);
        assert!(session.can_restore());
        assert!(session.is_theme_selected("deleted-custom"));
        // Removing the theme from the catalog would not touch session state;
        // restoring still works and clears both flags.
        assert!(session.restore_system());
        assert!(!session.can_restore());
        assert!(!session.is_theme_selected("deleted-custom"));
    }

    #[test]
    fn startup_ignores_blank_selection_and_grid_is_four_by_two() {
        assert_eq!(SessionState::startup(true, Some("  ")), StartupState::SystemDefault);
        assert_eq!(GRID_COLUMNS, 4);
        assert_eq!(GRID_ROWS, 2);
        assert_eq!(GRID_CELLS, 8);
        let mut session = SessionState::new(false, None, true);
        assert_eq!(
            session.select_theme("calico", 0.75),
            ScaleEffect::ApplyActive {
                theme_id: "calico".into(),
                scale: 0.75
            }
        );
        assert!(session.active);
        assert_eq!(session.selected_theme_id.as_deref(), Some("calico"));
    }
}
