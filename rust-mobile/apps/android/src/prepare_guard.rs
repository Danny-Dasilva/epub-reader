//! Avoid reviving a cancelled session while resetting its output state.
use std::sync::atomic::{AtomicBool, Ordering};

pub fn prepare_if_alive<E>(
    alive: &AtomicBool,
    prepare: impl FnOnce() -> Result<(), E>,
    interrupt: impl FnOnce(),
) -> Result<bool, E> {
    if !alive.load(Ordering::Acquire) {
        return Ok(false);
    }
    prepare()?;
    if !alive.load(Ordering::Acquire) {
        interrupt();
        return Ok(false);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, mpsc};

    #[test]
    fn cancellation_during_prepare_restores_interruption_and_skips_setup() {
        let alive = Arc::new(AtomicBool::new(true));
        let interrupted = Arc::new(AtomicBool::new(false));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (continue_tx, continue_rx) = mpsc::channel();
        let (worker_alive, worker_interrupted) = (alive.clone(), interrupted.clone());
        let worker = std::thread::spawn(move || {
            prepare_if_alive(&worker_alive, || -> Result<(), ()> {
                entered_tx.send(()).unwrap();
                continue_rx.recv().unwrap();
                // Simulate Java prepareSession running after cancellation.
                worker_interrupted.store(false, Ordering::Release);
                Ok(())
            }, || worker_interrupted.store(true, Ordering::Release)).unwrap()
        });
        entered_rx.recv().unwrap();
        alive.store(false, Ordering::Release);
        interrupted.store(true, Ordering::Release);
        continue_tx.send(()).unwrap();
        assert!(!worker.join().unwrap());
        assert!(interrupted.load(Ordering::Acquire));
    }

    #[test]
    fn already_cancelled_session_never_prepares_and_errors_propagate() {
        let alive = AtomicBool::new(false);
        assert!(!prepare_if_alive(&alive, || -> Result<(), &str> { panic!("stale prepare") }, || {}).unwrap());
        alive.store(true, Ordering::Release);
        assert_eq!(prepare_if_alive(&alive, || Err("prepare failed"), || {}), Err("prepare failed"));
    }
}
