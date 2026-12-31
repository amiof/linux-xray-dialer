use std::{
    hash::{BuildHasher, RandomState},
    sync::{Condvar, Mutex},
    time::Duration,
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Phase {
    Idle,
    Starting,
    Running,
    CleanupPending,
}
#[derive(Default)]
pub struct Controller {
    pub(super) logs: super::DirectLogs,
    pub(super) state: Mutex<State>,
    pub(super) changed: Condvar,
    pub(super) config: Mutex<()>,
}
pub(super) struct State {
    pub boot: u64,
    pub generation: u64,
    pub request: Option<u64>,
    seen: std::collections::VecDeque<(bool, u64, u64)>,
    pub phase: Phase,
    pub saved: u64,
    pub active: Option<u64>,
    pub failure: Option<String>,
    pub cleanup: Option<String>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            boot: RandomState::new().hash_one(0u64),
            generation: 0,
            request: None,
            seen: Default::default(),
            phase: Phase::Idle,
            saved: 0,
            active: None,
            failure: None,
            cleanup: None,
        }
    }
}
impl State {
    // Keep only operation IDs. A retry never needs a stored profile.
    fn remember(&mut self, stop: bool, id: Option<u64>, generation: u64) -> Result<(), String> {
        if let Some(id) = id {
            if let Some(&(_, _, old)) = self
                .seen
                .iter()
                .find(|&&(kind, key, _)| kind == stop && key == id)
            {
                return if generation == old {
                    Ok(())
                } else {
                    Err("Superseded".into())
                };
            }
            self.seen.truncate(127);
            self.seen.push_front((stop, id, generation));
        }
        Ok(())
    }
}
impl Controller {
    pub(super) fn reserve(&self, id: Option<u64>) -> Result<(u64, bool), String> {
        let mut s = self.state.lock().unwrap();
        if id.is_some() && s.request == id {
            return Ok((s.generation, false));
        }
        if s.phase != Phase::Idle {
            return Err("Busy: Direct Access reserved".into());
        }
        let next = s.generation + 1;
        s.remember(false, id, next)?;
        s.generation = next;
        s.request = id;
        s.failure = None;
        s.cleanup = None;
        s.phase = Phase::Starting;
        Ok((s.generation, true))
    }
    pub(super) fn transition(&self, g: u64, from: Phase, to: Phase) -> bool {
        let mut s = self.state.lock().unwrap();
        if s.generation != g || s.phase != from {
            return false;
        }
        s.phase = to;
        self.changed.notify_all();
        true
    }
    pub(super) fn cancel(&self) -> u64 {
        self.cancel_request(None).unwrap()
    }
    pub(super) fn cancel_request(&self, id: Option<u64>) -> Result<u64, String> {
        let mut s = self.state.lock().unwrap();
        let current = s.generation;
        s.remember(true, id, current)?;
        if s.phase != Phase::Idle {
            s.phase = Phase::CleanupPending;
            self.changed.notify_all()
        }
        Ok(s.generation)
    }
    pub(super) fn wait(&self, g: u64, stop: bool) -> Result<(), String> {
        let (s, _) = self
            .changed
            .wait_timeout_while(
                self.state.lock().unwrap(),
                Duration::from_secs(if stop { 4 } else { 26 }),
                |s| {
                    s.generation == g
                        && (s.phase == Phase::Starting || s.phase == Phase::CleanupPending)
                },
            )
            .unwrap();
        if s.generation != g {
            return Err("Superseded".into());
        }
        match s.phase {
            Phase::Idle if stop => Ok(()),
            Phase::Running if !stop => Ok(()),
            Phase::Idle => Err(s.failure.clone().unwrap_or_else(|| "Cancelled".into())),
            p => Err(format!("{p:?} generation {g}")),
        }
    }
}
#[test]
fn simultaneous_reservations_and_stale_events() {
    use Phase::*;
    let c = Controller::default();
    assert_eq!(c.cancel(), 0);
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|s| {
        let start = || {
            barrier.wait();
            c.reserve(Some(1)).unwrap()
        };
        let a = s.spawn(start);
        let b = start();
        assert_ne!(a.join().unwrap().1, b.1);
    });
    assert!(c.reserve(Some(2)).is_err());
    assert_eq!(c.cancel_request(Some(9)), c.cancel_request(Some(9)));
    assert!(!c.transition(1, Starting, Running));
    assert!(c.reserve(None).is_err());
    assert!(c.transition(1, CleanupPending, Idle));
    c.reserve(None).unwrap();
    assert!(c.cancel_request(Some(9)).is_err());
    assert!(!c.transition(1, Starting, Idle));
    assert!(!c.transition(1, Starting, Running));
}
