//! Pure retry policy for adding the tray icon when Explorer is not ready yet
//! (e.g. launch-at-login races Explorer startup).

pub const TRAY_RETRY_INTERVAL_MS: u32 = 2_000;
pub const TRAY_RETRY_MAX_ATTEMPTS: u32 = 30;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrayRetryState {
    attempts: u32,
}

impl TrayRetryState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether we may still schedule another retry timer.
    pub fn can_schedule(&self) -> bool {
        self.attempts < TRAY_RETRY_MAX_ATTEMPTS
    }

    /// Called on each retry timer tick. Returns `true` when another `NIM_ADD`
    /// attempt should run now, `false` once the ~60 s budget is exhausted.
    pub fn on_timer_tick(&mut self) -> bool {
        if !self.can_schedule() {
            return false;
        }
        self.attempts += 1;
        true
    }

    /// Reset after the tray icon was added successfully (or Explorer
    /// re-broadcast `TaskbarCreated`).
    pub fn reset(&mut self) {
        self.attempts = 0;
    }

    pub fn attempts(&self) -> u32 {
        self.attempts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_every_two_seconds_for_about_sixty_seconds() {
        let mut state = TrayRetryState::new();
        assert_eq!(state.attempts(), 0);
        let mut ticks = 0;
        while state.on_timer_tick() {
            ticks += 1;
        }
        assert_eq!(ticks, TRAY_RETRY_MAX_ATTEMPTS);
        assert_eq!(state.attempts(), TRAY_RETRY_MAX_ATTEMPTS);
        assert!(!state.can_schedule());
        let total_ms = ticks * TRAY_RETRY_INTERVAL_MS;
        assert!((58_000..=62_000).contains(&total_ms), "total {total_ms} ms");
    }

    #[test]
    fn success_resets_attempt_budget() {
        let mut state = TrayRetryState::new();
        for _ in 0..5 {
            assert!(state.on_timer_tick());
        }
        assert_eq!(state.attempts(), 5);
        state.reset();
        assert_eq!(state.attempts(), 0);
        assert!(state.can_schedule());
    }
}
