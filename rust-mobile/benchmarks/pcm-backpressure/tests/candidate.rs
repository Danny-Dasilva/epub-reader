use pcm_backpressure_study::{candidate_active_queue as active, candidate_pcm_queue as queue};
use std::{collections::HashMap, sync::{Arc, atomic::{AtomicBool, AtomicU64, Ordering}, mpsc}, thread, time::Duration};

fn session(id: u64, jobs: &mut HashMap<u64, active::ActiveJob>) -> (Arc<AtomicBool>, queue::Sender<usize>, queue::Receiver<usize>) {
    let alive = Arc::new(AtomicBool::new(true));
    let (signal, cancelled) = flume::bounded(0);
    jobs.insert(id, active::ActiveJob::new(alive.clone(), signal));
    let (tx, rx) = queue::channel(1, cancelled);
    (alive, tx, rx)
}

#[test]
fn actual_candidate_orders_pcm_and_terminal_error() {
    let mut jobs = HashMap::new();
    let (alive, tx, rx) = session(1, &mut jobs);
    let producer = {
        let alive = alive.clone();
        thread::spawn(move || {
            assert!(queue::sentence(&tx, 7, &vec![0.25; queue::CHUNK_FRAMES + 3], &alive));
            assert!(queue::error(&tx, "synthetic failure".into(), &alive));
        })
    };
    assert!(matches!(queue::receive(&rx, &alive), Some(Ok(queue::Event::Begin { metadata: 7, frames })) if frames == queue::CHUNK_FRAMES + 3));
    assert!(matches!(queue::receive(&rx, &alive), Some(Ok(queue::Event::Pcm(samples))) if samples == vec![0.25; queue::CHUNK_FRAMES]));
    assert!(matches!(queue::receive(&rx, &alive), Some(Ok(queue::Event::Pcm(samples))) if samples == vec![0.25; 3]));
    assert!(matches!(queue::receive(&rx, &alive), Some(Err(error)) if error == "synthetic failure"));
    producer.join().unwrap();
}

#[test]
fn stop_wakes_full_producer_and_empty_consumer_without_dropping_endpoints() {
    let mut jobs = HashMap::new();
    let (alive, tx, rx) = session(1, &mut jobs);
    let (done_tx, done_rx) = mpsc::channel();
    let producer = {
        let alive = alive.clone();
        thread::spawn(move || done_tx.send(queue::sentence(&tx, 4, &vec![1.; queue::CHUNK_FRAMES * 4], &alive)).unwrap())
    };
    // Keep rx alive and full so only the session's cancellation signal wakes
    // the sender; the timeout checks for a permanently blocked regression.
    thread::sleep(Duration::from_millis(30));
    alive.store(false, Ordering::Release);
    active::signal_cancelled(&mut jobs);
    assert!(!done_rx.recv_timeout(Duration::from_secs(2)).unwrap());
    assert!(queue::receive(&rx, &alive).is_none());
    producer.join().unwrap();

    let (alive, tx, rx) = session(2, &mut jobs);
    let (done_tx, done_rx) = mpsc::channel();
    let consumer = {
        let alive = alive.clone();
        thread::spawn(move || done_tx.send(queue::receive(&rx, &alive).is_none()).unwrap())
    };
    thread::sleep(Duration::from_millis(30));
    active::cancel_all(&mut jobs, &AtomicU64::new(0));
    assert!(done_rx.recv_timeout(Duration::from_secs(2)).unwrap());
    drop(tx); // Sender remained alive until after cancellation was observed.
    consumer.join().unwrap();
}

#[test]
fn seek_only_cancels_old_epoch_while_new_queue_remains_live() {
    let mut jobs = HashMap::new();
    let (old_alive, old_tx, old_rx) = session(1, &mut jobs);
    let (new_alive, new_tx, new_rx) = session(2, &mut jobs);
    old_alive.store(false, Ordering::Release);
    active::signal_cancelled(&mut jobs);
    assert!(!queue::sentence(&old_tx, 0, &[0.5], &old_alive));
    assert!(queue::receive(&old_rx, &old_alive).is_none());
    let producer = { let new_alive = new_alive.clone(); thread::spawn(move || queue::sentence(&new_tx, 2, &[0.75], &new_alive)) };
    assert!(matches!(queue::receive(&new_rx, &new_alive), Some(Ok(queue::Event::Begin { metadata: 2, frames: 1 }))));
    assert!(matches!(queue::receive(&new_rx, &new_alive), Some(Ok(queue::Event::Pcm(samples))) if samples == [0.75]));
    assert!(producer.join().unwrap());
}

#[test]
fn receiver_disconnect_and_pre_registration_cancel_cannot_hang() {
    let mut jobs = HashMap::new();
    let (alive, tx, rx) = session(1, &mut jobs);
    drop(rx);
    assert!(!queue::sentence(&tx, 0, &[0.5], &alive));

    let alive = Arc::new(AtomicBool::new(false));
    let (signal, cancelled) = flume::bounded(0);
    jobs.insert(2, active::ActiveJob::new(alive.clone(), signal));
    // Match the post-registration check in play(): remove a stale job.
    if !alive.load(Ordering::Acquire) { jobs.remove(&2); }
    let (tx, rx) = queue::channel::<usize>(1, cancelled);
    assert!(!queue::sentence(&tx, 0, &[0.5], &alive));
    assert!(queue::receive(&rx, &alive).is_none());
}
