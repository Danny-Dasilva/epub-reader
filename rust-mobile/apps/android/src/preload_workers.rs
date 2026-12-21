//! Track all preload threads, including cancelled threads still in inference.
//! Installation takes an exclusive reservation before waiting for them.
use std::sync::{Arc, Condvar, Mutex};

#[derive(Default)]
struct State { active: usize, installing: bool }

#[derive(Default)]
pub struct Registry { state: Mutex<State>, changed: Condvar }

pub struct Worker { registry: Arc<Registry> }
pub struct Installation { registry: Arc<Registry> }

impl Registry {
    pub fn worker(self: &Arc<Self>) -> Option<Worker> {
        let mut state = self.state.lock().ok()?;
        if state.installing { return None; }
        state.active = state.active.checked_add(1)?;
        Some(Worker { registry: self.clone() })
    }
    pub fn installation(self: &Arc<Self>) -> Option<Installation> {
        let mut state = self.state.lock().ok()?;
        if state.installing { return None; }
        state.installing = true;
        Some(Installation { registry: self.clone() })
    }
}

impl Installation {
    pub fn wait(&self) -> Result<(), &'static str> {
        let mut state = self.registry.state.lock().map_err(|_| "Preload registry unavailable")?;
        while state.active != 0 {
            state = self.registry.changed.wait(state).map_err(|_| "Preload registry unavailable")?;
        }
        Ok(())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let mut state = self.registry.state.lock().unwrap_or_else(|e| e.into_inner());
        state.active = state.active.saturating_sub(1);
        self.registry.changed.notify_all();
    }
}
impl Drop for Installation {
    fn drop(&mut self) {
        let mut state = self.registry.state.lock().unwrap_or_else(|e| e.into_inner());
        state.installing = false;
        self.registry.changed.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, thread, time::Duration};
    #[test]
    fn installation_waits_for_all_old_workers_and_blocks_new_ones() {
        let registry = Arc::new(Registry::default());
        let first = registry.worker().unwrap();
        let second = registry.worker().unwrap();
        let installation = registry.installation().unwrap();
        assert!(registry.worker().is_none());
        assert!(registry.installation().is_none());
        let (tx, rx) = mpsc::channel();
        let worker = thread::spawn(move || { installation.wait().unwrap(); tx.send(()).unwrap(); installation });
        assert!(rx.recv_timeout(Duration::from_millis(30)).is_err());
        drop(first);
        assert!(rx.recv_timeout(Duration::from_millis(30)).is_err());
        drop(second);
        rx.recv_timeout(Duration::from_secs(1)).unwrap();
        let installation = worker.join().unwrap();
        assert!(registry.worker().is_none());
        drop(installation);
        assert!(registry.worker().is_some());
    }
    #[test]
    fn failed_spawn_or_unwind_releases_worker_registration() {
        let registry = Arc::new(Registry::default());
        let permit = registry.worker().unwrap();
        assert!(thread::spawn(move || { let _permit = permit; panic!("worker failure"); }).join().is_err());
        let installation = registry.installation().unwrap();
        assert!(installation.wait().is_ok());
    }
}
