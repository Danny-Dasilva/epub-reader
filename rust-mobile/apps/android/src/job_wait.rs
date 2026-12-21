//! Cancellation-aware waits for service startup and synthesis completion.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, RecvTimeoutError},
};
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(25);

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome<T> {
    Value(T),
    Cancelled,
    TimedOut,
    Disconnected,
}

/// Natural end and external cancellation have different UI outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackEnd {
    Finished,
    Cancelled,
}

pub fn playback_result(outcome: Outcome<Result<(), String>>) -> Result<PlaybackEnd, String> {
    match outcome {
        Outcome::Value(result) => result.map(|()| PlaybackEnd::Finished),
        Outcome::Cancelled => Ok(PlaybackEnd::Cancelled),
        Outcome::Disconnected | Outcome::TimedOut => Err("Android playback worker ended unexpectedly".into()),
    }
}

pub fn receive<T>(
    receiver: &Receiver<T>,
    alive: &AtomicBool,
    timeout: Option<Duration>,
) -> Outcome<T> {
    let deadline = timeout.and_then(|duration| Instant::now().checked_add(duration));
    loop {
        if !alive.load(Ordering::Acquire) {
            return Outcome::Cancelled;
        }
        let now = Instant::now();
        if deadline.is_some_and(|end| now >= end) {
            return Outcome::TimedOut;
        }
        let wait = deadline.map_or(POLL, |end| end.saturating_duration_since(now).min(POLL));
        match receiver.recv_timeout(wait) {
            Ok(value) => {
                return if alive.load(Ordering::Acquire) {
                    Outcome::Value(value)
                } else {
                    Outcome::Cancelled
                };
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Outcome::Disconnected,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::AtomicBool, mpsc, Arc};

    #[test]
    fn receives_value_and_detects_disconnection() {
        let alive = AtomicBool::new(true);
        let (tx, rx) = mpsc::channel();
        tx.send(7).unwrap();
        assert_eq!(receive(&rx, &alive, None), Outcome::Value(7));
        drop(tx);
        assert_eq!(receive(&rx, &alive, None), Outcome::Disconnected);
    }

    #[test]
    fn rejects_a_cancelled_job_even_if_a_message_is_already_queued() {
        let alive = AtomicBool::new(false);
        let (tx, rx) = mpsc::channel();
        tx.send(7).unwrap();
        assert_eq!(receive(&rx, &alive, None), Outcome::Cancelled);
    }

    #[test]
    fn cancellation_releases_a_waiter_without_a_service_reply() {
        let alive = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel::<()>();
        let flag = alive.clone();
        let waiter = std::thread::spawn(move || receive(&rx, &flag, Some(Duration::from_secs(15))));
        std::thread::sleep(Duration::from_millis(30));
        let start = Instant::now();
        alive.store(false, Ordering::Release);
        assert_eq!(waiter.join().unwrap(), Outcome::Cancelled);
        assert!(start.elapsed() < Duration::from_secs(1));
        drop(tx);
    }

    #[test]
    fn cancellation_releases_the_unbounded_post_start_result_wait() {
        let alive = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::channel::<Result<(), String>>();
        let flag = alive.clone();
        let waiter = std::thread::spawn(move || receive(&rx, &flag, None));
        std::thread::sleep(Duration::from_millis(30));
        alive.store(false, Ordering::Release);
        assert_eq!(waiter.join().unwrap(), Outcome::Cancelled);
        // Dropping the caller's receiver must not prevent the actual worker
        // from continuing its own cleanup; its eventual send may fail.
        assert!(tx.send(Ok(())).is_err());
    }

    #[test]
    fn reports_real_timeout_for_a_live_unanswered_job() {
        let alive = AtomicBool::new(true);
        let (_tx, rx) = mpsc::channel::<()>();
        assert_eq!(
            receive(&rx, &alive, Some(Duration::from_millis(40))),
            Outcome::TimedOut
        );
    }

    #[test]
    fn playback_completion_distinguishes_stop_finish_and_failure() {
        assert_eq!(playback_result(Outcome::Cancelled), Ok(PlaybackEnd::Cancelled));
        assert_eq!(playback_result(Outcome::Value(Ok(()))), Ok(PlaybackEnd::Finished));
        assert_eq!(playback_result(Outcome::Value(Err("voice failed".into()))), Err("voice failed".into()));
        assert_eq!(playback_result(Outcome::Disconnected), Err("Android playback worker ended unexpectedly".into()));
    }
}
