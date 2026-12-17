//! Pure generation-ticket reconciliation for async worker completion events.
//! Kept cross-platform so it can be unit tested on any build host.

use paw_cursor_core::{Config, SessionState};

#[derive(Debug, Default)]
pub struct PendingOps {
    pending_revert: Option<(u64, Config, SessionState)>,
    pending_restore_prev: Option<(u64, Config, SessionState)>,
}

#[derive(Debug, PartialEq)]
pub enum ApplyResult {
    Stale,
    Ok,
    Failed {
        reverted: Option<(Config, SessionState)>,
    },
}

#[derive(Debug, PartialEq)]
pub enum RestoreResult {
    Stale,
    Ok,
    Failed {
        reverted: Option<(Config, SessionState)>,
    },
}

impl PendingOps {
    /// A new theme selection supersedes any in-flight restore and records the
    /// snapshot to roll back to if this apply fails.
    pub fn begin_select(
        &mut self,
        ticket: u64,
        previous_config: Config,
        previous_session: SessionState,
    ) {
        self.pending_restore_prev = None;
        self.pending_revert = Some((ticket, previous_config, previous_session));
    }

    /// Restore starts a new op generation and clears any pending apply rollback.
    pub fn begin_restore(
        &mut self,
        ticket: u64,
        previous_config: Config,
        previous_session: SessionState,
    ) {
        self.pending_revert = None;
        self.pending_restore_prev = Some((ticket, previous_config, previous_session));
    }

    pub fn apply_result(&mut self, current_gen: u64, ticket: u64, success: bool) -> ApplyResult {
        if ticket != current_gen {
            return ApplyResult::Stale;
        }
        if success {
            if self
                .pending_revert
                .as_ref()
                .is_some_and(|(pending_ticket, _, _)| *pending_ticket == ticket)
            {
                self.pending_revert = None;
            }
            ApplyResult::Ok
        } else {
            let reverted = if self
                .pending_revert
                .as_ref()
                .is_some_and(|(pending_ticket, _, _)| *pending_ticket == ticket)
            {
                self.pending_revert
                    .take()
                    .map(|(_, config, session)| (config, session))
            } else {
                None
            };
            ApplyResult::Failed { reverted }
        }
    }

    pub fn restore_result(&mut self, current_gen: u64, ticket: u64, success: bool) -> RestoreResult {
        if ticket != current_gen {
            return RestoreResult::Stale;
        }
        if success {
            if self
                .pending_restore_prev
                .as_ref()
                .is_some_and(|(pending_ticket, _, _)| *pending_ticket == ticket)
            {
                self.pending_restore_prev = None;
            }
            RestoreResult::Ok
        } else {
            let reverted = if self
                .pending_restore_prev
                .as_ref()
                .is_some_and(|(pending_ticket, _, _)| *pending_ticket == ticket)
            {
                self.pending_restore_prev
                    .take()
                    .map(|(_, config, session)| (config, session))
            } else {
                None
            };
            RestoreResult::Failed { reverted }
        }
    }

    #[cfg(test)]
    fn has_pending_revert(&self) -> bool {
        self.pending_revert.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(theme: Option<&str>, scale: f64) -> Config {
        Config {
            selected_theme_id: theme.map(str::to_string),
            cursor_scale: scale,
            ..Config::default()
        }
    }

    fn session(theme: Option<&str>) -> SessionState {
        SessionState::new(theme.is_some(), theme.map(str::to_string), false)
    }

    #[test]
    fn stale_apply_done_is_ignored_after_rapid_theme_switch() {
        let mut ops = PendingOps::default();
        ops.begin_select(1, config(Some("system"), 1.0), session(None));
        ops.begin_select(2, config(Some("orange"), 1.1), session(Some("orange")));

        // Late completion from the superseded apply (ticket 1) must neither
        // clear the new rollback snapshot nor surface the stale error.
        assert_eq!(ops.apply_result(2, 1, false), ApplyResult::Stale);
        assert_eq!(ops.apply_result(2, 1, true), ApplyResult::Stale);
        assert!(ops.has_pending_revert());

        // The current apply failing still rolls back to the newer snapshot.
        assert_eq!(
            ops.apply_result(2, 2, false),
            ApplyResult::Failed {
                reverted: Some((config(Some("orange"), 1.1), session(Some("orange"))))
            }
        );
        assert!(!ops.has_pending_revert());
    }

    #[test]
    fn stale_apply_success_does_not_clear_newer_pending_revert() {
        let mut ops = PendingOps::default();
        ops.begin_select(1, config(None, 1.0), session(None));
        ops.begin_select(2, config(Some("orange"), 1.0), session(Some("orange")));
        assert_eq!(ops.apply_result(2, 1, true), ApplyResult::Stale);
        assert!(ops.has_pending_revert());
        assert!(matches!(
            ops.apply_result(2, 2, false),
            ApplyResult::Failed { reverted: Some(_) }
        ));
    }

    #[test]
    fn restore_done_after_immediate_theme_switch_is_stale() {
        let mut ops = PendingOps::default();
        ops.begin_restore(1, config(Some("orange"), 1.0), session(Some("orange")));
        // User clicks a new paw immediately after restoring.
        ops.begin_select(2, config(None, 1.0), session(None));
        assert!(ops.has_pending_revert());

        // Late RestoreDone (success or failure) from ticket 1 must be dropped
        // and must not overwrite the newly selected theme.
        assert_eq!(ops.restore_result(2, 1, true), RestoreResult::Stale);
        assert_eq!(ops.restore_result(2, 1, false), RestoreResult::Stale);
        assert!(ops.has_pending_revert());

        // Current apply failing rolls back to pre-select, not pre-restore.
        assert_eq!(
            ops.apply_result(2, 2, false),
            ApplyResult::Failed {
                reverted: Some((config(None, 1.0), session(None)))
            }
        );
    }

    #[test]
    fn matching_restore_failure_restores_previous_session() {
        let mut ops = PendingOps::default();
        ops.begin_restore(3, config(Some("orange"), 1.0), session(Some("orange")));
        assert_eq!(
            ops.restore_result(3, 3, false),
            RestoreResult::Failed {
                reverted: Some((config(Some("orange"), 1.0), session(Some("orange"))))
            }
        );
        assert_eq!(ops.restore_result(3, 3, true), RestoreResult::Ok);
    }
}
