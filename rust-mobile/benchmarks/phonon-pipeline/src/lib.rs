//! Experimental bounded handoff: one pending synthesized sentence.
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc::sync_channel};

#[derive(Debug, PartialEq, Eq)]
pub enum Completion { Finished, Cancelled }

/// Generate and align in order. An error or rejected output cancels generation;
/// the producer must check the flag between chunks. A blocking model operation
/// itself cannot be preempted by this interface.
pub fn overlap<T: Send, U, E: Send>(
    count: usize,
    generate: impl FnMut(usize, &AtomicBool) -> Result<T, E> + Send,
    align: impl FnMut(usize, T) -> Result<U, E>,
    consume: impl FnMut(usize, U) -> bool,
) -> Result<(), E> {
    let cancel = AtomicBool::new(false);
    overlap_until(count, &cancel, generate, align, consume).map(|_| ())
}

/// A session-owned cancel flag can be set from another thread while model or
/// alignment work is in progress. Neither blocking call is preempted, but no
/// output is consumed after cancellation is observed. The caller must use a
/// fresh flag per session; this function sets it on cancellation or error.
pub fn overlap_until<T: Send, U, E: Send>(
    count: usize,
    cancel: &AtomicBool,
    mut generate: impl FnMut(usize, &AtomicBool) -> Result<T, E> + Send,
    mut align: impl FnMut(usize, T) -> Result<U, E>,
    mut consume: impl FnMut(usize, U) -> bool,
) -> Result<Completion, E> {
    std::thread::scope(|scope| {
        let (tx, rx) = sync_channel::<(usize, Result<T, E>)>(1);
        let cancel_ref = cancel;
        scope.spawn(move || {
            for i in 0..count {
                if cancel_ref.load(Ordering::Acquire) { break; }
                let result = generate(i, cancel_ref);
                let failed = result.is_err();
                if tx.send((i, result)).is_err() || failed { break; }
            }
        });
        let mut output = Ok(Completion::Finished);
        for (i, result) in &rx {
            if cancel.load(Ordering::Acquire) { output = Ok(Completion::Cancelled); break; }
            let result = result.and_then(|pcm| align(i, pcm));
            if cancel.load(Ordering::Acquire) { output = Ok(Completion::Cancelled); break; }
            match result {
                Ok(aligned) => if !consume(i, aligned) {
                    cancel.store(true, Ordering::Release); output = Ok(Completion::Cancelled); break;
                },
                Err(error) => { cancel.store(true, Ordering::Release); output = Err(error); break; },
            }
        }
        if cancel.load(Ordering::Acquire) && matches!(&output, Ok(Completion::Finished)) {
            output = Ok(Completion::Cancelled);
        }
        // Release any producer blocked on the capacity-one channel before join.
        if !matches!(&output, Ok(Completion::Finished)) {
            cancel.store(true, Ordering::Release);
        }
        drop(rx);
        output
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, atomic::AtomicUsize};
    #[test]
    fn order_and_metadata_survive_overlap() {
        let mut seen = Vec::new();
        overlap(20, |i, _| Ok::<_, ()>((i, vec![i; i+1])),
            |i, (id, pcm)| { assert_eq!(id, i); Ok((id, pcm.len())) },
            |i, pair| { seen.push((i, pair)); true }).unwrap();
        assert_eq!(seen, (0..20).map(|i| (i, (i, i+1))).collect::<Vec<_>>());
    }
    #[test]
    fn cancellation_releases_a_full_channel() {
        let count = Arc::new(AtomicUsize::new(0));
        let counter = count.clone();
        overlap(10000, move |i, _| { counter.fetch_add(1, Ordering::Relaxed); Ok::<_, ()>(i) },
            |_, i| Ok(i), |_, _| false).unwrap();
        assert!(count.load(Ordering::Relaxed) <= 3);
    }
    #[test]
    fn alignment_failure_cancels_without_deadlock() {
        let result = overlap(100, |i, _| Ok::<_, &str>(i),
            |i, value| if i == 1 { Err("bad alignment") } else { Ok(value) }, |_, _| true);
        assert_eq!(result, Err("bad alignment"));
    }
    #[test]
    fn producer_error_is_propagated_in_order() {
        let mut seen = Vec::new();
        let result = overlap(10, |i, _| if i == 2 { Err("synthesis") } else { Ok(i) },
            |_, item| Ok(item), |i, _| { seen.push(i); true });
        assert_eq!(seen, [0, 1]);
        assert_eq!(result, Err("synthesis"));
    }
    #[test]
    fn external_cancel_during_alignment_discards_the_stale_result() {
        use std::sync::Barrier;
        let cancel = AtomicBool::new(false);
        let entered = Barrier::new(2);
        let release = Barrier::new(2);
        let mut seen = Vec::new();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                entered.wait();
                cancel.store(true, Ordering::Release);
                release.wait();
            });
            let result = overlap_until(5, &cancel, |i, _| Ok::<_, ()>(i),
                |_, value| { entered.wait(); release.wait(); Ok(value) },
                |_, value| { seen.push(value); true });
            assert_eq!(result, Ok(Completion::Cancelled));
        });
        assert!(seen.is_empty());
    }

    #[test]
    fn completion_leaves_a_live_session_flag_untouched() {
        let cancel = AtomicBool::new(false);
        let result = overlap_until(1, &cancel, |i, _| Ok::<_, ()>(i),
            |_, value| Ok(value), |_, _| true);
        assert_eq!(result, Ok(Completion::Finished));
        assert!(!cancel.load(Ordering::Acquire));
    }
}
