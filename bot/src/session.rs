use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

/// In-memory unlock state. A new instance (or a service restart) is locked.
#[derive(Debug, Default)]
pub struct Session {
    unlocked_at: Mutex<Option<Instant>>,
}

impl Session {
    pub fn login(&self, now: Instant) {
        *self.unlocked_at.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
    }

    pub fn lock(&self) {
        *self.unlocked_at.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// The TTL starts at login and is not extended by later activity.
    pub fn is_unlocked(&self, now: Instant, ttl: Duration) -> bool {
        let unlocked_at = *self.unlocked_at.lock().unwrap_or_else(|e| e.into_inner());
        unlocked_at.is_some_and(|start| {
            now.checked_duration_since(start)
                .is_some_and(|elapsed| elapsed < ttl)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TTL: Duration = Duration::from_secs(30 * 60);

    #[test]
    fn starts_locked() {
        let session = Session::default();
        assert!(!session.is_unlocked(Instant::now(), TTL));
    }

    #[test]
    fn expires_at_exactly_ttl() {
        let start = Instant::now();
        let session = Session::default();
        session.login(start);

        assert!(session.is_unlocked(start + TTL - Duration::from_nanos(1), TTL));
        assert!(!session.is_unlocked(start + TTL, TTL));
    }

    #[test]
    fn activity_does_not_extend_the_ttl() {
        let start = Instant::now();
        let session = Session::default();
        session.login(start);

        assert!(session.is_unlocked(start + Duration::from_secs(29 * 60), TTL));
        assert!(!session.is_unlocked(start + TTL, TTL));
    }

    #[test]
    fn login_restarts_the_interval_and_lock_clears_it() {
        let start = Instant::now();
        let session = Session::default();
        session.login(start);

        let relogin = start + Duration::from_secs(20 * 60);
        session.login(relogin);
        assert!(session.is_unlocked(start + TTL + Duration::from_secs(1), TTL));
        assert!(!session.is_unlocked(relogin + TTL, TTL));

        session.lock();
        assert!(!session.is_unlocked(relogin, TTL));
    }
}
