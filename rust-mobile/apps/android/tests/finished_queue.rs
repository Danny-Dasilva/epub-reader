//! Standalone cross-thread checks for the worker's final queue handoff.
#[path = "../src/queue_state.rs"]
mod queue_state;

#[test]
fn worker_finishes_after_cancellation_and_merges_into_current_history() {
    let mut history = queue_state::AlignmentHistory::default();
    history.observe(0, 10, &queue_state::QueueState::default(), &Default::default());
    let revision = history.revision();
    let (tx, rx) = async_channel::bounded(1);
    let (resume, worker_wait) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        worker_wait.recv().unwrap();
        let mut final_queue = queue_state::QueueState::default();
        final_queue.mark_prepared((0, 2), true, true);
        tx.try_send(final_queue).unwrap();
    });
    // The caller has already moved on; the worker completes afterward.
    resume.send(()).unwrap();
    let final_queue = rx.recv_blocking().unwrap();
    assert!(history.observe_if_current(revision, 0, 10, &final_queue));
    assert_eq!(history.count(0, 10), 1);
    worker.join().unwrap();
}

#[test]
fn changed_history_rejects_worker_completion_and_closed_receiver_does_not_block() {
    let mut history = queue_state::AlignmentHistory::default();
    history.observe(0, 10, &queue_state::QueueState::default(), &Default::default());
    let revision = history.revision();
    let (tx, rx) = async_channel::bounded(1);
    history.clear();
    history.observe(0, 10, &queue_state::QueueState::default(), &Default::default());
    let mut final_queue = queue_state::QueueState::default();
    final_queue.mark_prepared((0, 2), true, true);
    tx.try_send(final_queue).unwrap();
    assert!(!history.observe_if_current(revision, 0, 10, &rx.recv_blocking().unwrap()));
    assert_eq!(history.count(0, 10), 0);
    drop(rx);
    assert!(tx.try_send(queue_state::QueueState::default()).is_err());
}
