//! Coalesces repaint requests so at most one custom present message is queued.

/// Tracks whether a custom repaint message is already in flight.
///
/// Layered windows updated through `UpdateLayeredWindow` are not guaranteed to
/// receive `WM_PAINT`, so the app posts a custom message instead. Multiple
/// invalidations between message dispatches must collapse into one request.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RepaintGate {
    queued: bool,
}

impl RepaintGate {
    pub const fn new() -> Self {
        Self { queued: false }
    }

    /// Request a repaint. Returns true when the caller should post the message;
    /// returns false when one is already queued and the request was merged.
    pub fn request(&mut self) -> bool {
        if self.queued {
            false
        } else {
            self.queued = true;
            true
        }
    }

    /// Handle the queued message: clear the flag and report whether a request
    /// was pending.
    pub fn clear(&mut self) -> bool {
        let was_queued = self.queued;
        self.queued = false;
        was_queued
    }

    /// Drop a pending request (e.g. when posting the message failed) so a
    /// later invalidation can try again.
    pub fn cancel(&mut self) {
        self.queued = false;
    }

    pub const fn is_queued(&self) -> bool {
        self.queued
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consecutive_requests_coalesce_into_one_queued_message() {
        let mut gate = RepaintGate::new();
        assert!(gate.request(), "first request must post");
        assert!(gate.is_queued());
        for _ in 0..10 {
            assert!(!gate.request(), "subsequent requests must merge");
        }
        assert!(gate.clear(), "handling the message clears the flag");
        assert!(!gate.is_queued());
        assert!(!gate.clear(), "nothing was pending after clear");
        assert!(gate.request(), "a new request posts after handling");
    }

    #[test]
    fn failed_post_can_be_retried() {
        let mut gate = RepaintGate::new();
        assert!(gate.request());
        gate.cancel();
        assert!(!gate.is_queued());
        assert!(gate.request(), "request after cancel posts again");
    }
}
