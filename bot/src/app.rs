use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use crate::{session::Session, shell::ShellConfig};

pub const SESSION_TTL: Duration = Duration::from_secs(30 * 60);

pub struct App {
    pub admin_id: i64,
    password: String,
    pub session: Session,
    pub session_ttl: Duration,
    pub shell: ShellConfig,
    busy: AtomicBool,
}

impl App {
    pub fn new(admin_id: i64, password: String, session_ttl: Duration, shell: ShellConfig) -> Self {
        Self {
            admin_id,
            password,
            session: Session::default(),
            session_ttl,
            shell,
            busy: AtomicBool::new(false),
        }
    }

    pub fn unlocked(&self, now: Instant) -> bool {
        self.session.is_unlocked(now, self.session_ttl)
    }

    /// Compare every byte of both strings; the loop length depends only on the
    /// stored and supplied lengths, not on the first differing byte.
    pub fn authenticate(&self, candidate: &str) -> bool {
        let supplied = candidate.as_bytes();
        let expected = self.password.as_bytes();
        let mut difference = usize::from(supplied.len() != expected.len());
        let length = supplied.len().max(expected.len());

        for index in 0..length {
            let left = supplied.get(index).copied().unwrap_or(0);
            let right = expected.get(index).copied().unwrap_or(0);
            difference |= usize::from(left ^ right);
        }

        difference == 0
    }

    pub fn try_busy(self: &Arc<Self>) -> Option<BusyGuard> {
        self.busy
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| BusyGuard {
                app: Arc::clone(self),
            })
    }

    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Acquire)
    }
}

pub struct BusyGuard {
    app: Arc<App>,
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.app.busy.store(false, Ordering::Release);
    }
}
