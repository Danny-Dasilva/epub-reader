//! Host integration harness for the experimental stage and real PCM transport.
#![allow(dead_code)]
#[path = "../src/pcm_queue.rs"]
mod pcm_queue;
#[path = "../src/prefetch_stage.rs"]
mod prefetch_stage;

fn send_pcm(output: &pcm_queue::Sender<usize>, metadata: usize, pcm: &[f32],
    alive: &std::sync::atomic::AtomicBool) -> prefetch_stage::OutputResult {
    let began = std::cell::Cell::new(false);
    let ok = pcm_queue::sentence_observed(output, metadata, pcm, alive, || began.set(true));
    if ok { prefetch_stage::OutputResult::Complete }
    else if began.get() { prefetch_stage::OutputResult::FailedAfterBegin }
    else { prefetch_stage::OutputResult::FailedBeforeBegin }
}

#[test]
fn staged_sentences_reach_the_real_pcm_queue_in_order_without_losing_samples() {
    use std::sync::atomic::AtomicBool;
    let alive = AtomicBool::new(true);
    let allowed = AtomicBool::new(true);
    let (stage, queued) = prefetch_stage::channel(2 * 1024 * 1024);
    let (_cancel, output, reader) = pcm_queue::test_channel(2);
    let expected = vec![vec![0.1; 30_000], vec![0.2; 25_000], vec![0.3; 12_001]];
    std::thread::scope(|scope| {
        let expected_producer = expected.clone();
        let (producer_alive, producer_allowed) = (&alive, &allowed);
        scope.spawn(move || {
            for (id, pcm) in expected_producer.into_iter().enumerate() {
                assert!(prefetch_stage::sentence(&stage, id, pcm, 16, producer_alive, producer_allowed));
            }
            drop(stage);
        });
        let (forward_alive, forward_allowed) = (&alive, &allowed);
        scope.spawn(move || {
            prefetch_stage::forward(queued, forward_alive, forward_allowed, |id| *id,
                |metadata, pcm| send_pcm(&output, metadata, pcm, forward_alive),
                |error| { let _ = pcm_queue::error(&output, error, forward_alive); }, |_| {});
            drop(output);
        });
        let mut actual: Vec<Vec<f32>> = Vec::new();
        while let Ok(event) = reader.recv() {
            match event.unwrap() {
                pcm_queue::Event::Begin { metadata, frames } => {
                    assert_eq!(metadata, actual.len());
                    assert_eq!(frames, expected[metadata].len());
                    actual.push(Vec::new());
                }
                pcm_queue::Event::Pcm(samples) => actual.last_mut().unwrap().extend(samples),
            }
        }
        assert_eq!(actual, expected);
    });
}

#[test]
fn invalid_prefetched_pcm_never_advances_timeline_or_emits_later_audio() {
    use std::sync::atomic::AtomicBool;
    let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
    let (stage, queued) = prefetch_stage::channel(4096);
    let (_cancel, output, reader) = pcm_queue::test_channel(4);
    assert!(prefetch_stage::sentence(&stage, 0, vec![0.25; 16], 0, &alive, &allowed));
    assert!(prefetch_stage::sentence(&stage, 1, vec![f32::NAN], 0, &alive, &allowed));
    assert!(prefetch_stage::sentence(&stage, 2, vec![0.5; 16], 0, &alive, &allowed));
    drop(stage);
    let discarded = std::cell::RefCell::new(Vec::new());
    prefetch_stage::forward(queued, &alive, &allowed, |id| *id,
        |metadata, pcm| send_pcm(&output, metadata, pcm, &alive),
        |error| { let _ = pcm_queue::error(&output, error, &alive); }, |id| discarded.borrow_mut().push(id));
    drop(output);
    assert!(matches!(reader.recv().unwrap(), Ok(pcm_queue::Event::Begin { metadata: 0, frames: 16 })));
    assert!(matches!(reader.recv().unwrap(), Ok(pcm_queue::Event::Pcm(pcm)) if pcm == vec![0.25; 16]));
    assert!(matches!(reader.recv().unwrap(), Err(error) if error.contains("invalid audio")));
    assert!(reader.recv().is_err());
    assert_eq!(*discarded.borrow(), [1, 2]);
}

#[test]
fn cancelling_while_output_and_prefetch_are_full_releases_both_workers() {
    use std::{sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc}, time::Duration};
    let alive = Arc::new(AtomicBool::new(true));
    let allowed = Arc::new(AtomicBool::new(true));
    let (stage, queued) = prefetch_stage::channel(128 * 1024);
    let (cancel, output, reader) = pcm_queue::test_channel(1);
    let (producer_done, producer_result) = mpsc::channel();
    let producer_alive = alive.clone(); let producer_allowed = allowed.clone();
    let producer = std::thread::spawn(move || {
        let first = prefetch_stage::sentence(&stage, 0, vec![0.1; 24_000], 0, &producer_alive, &producer_allowed);
        let second = prefetch_stage::sentence(&stage, 1, vec![0.2; 12_000], 0, &producer_alive, &producer_allowed);
        let _ = producer_done.send((first, second));
    });
    let (forward_done, forward_result) = mpsc::channel();
    let forward_alive = alive.clone(); let forward_allowed = allowed.clone();
    let forwarder = std::thread::spawn(move || {
        prefetch_stage::forward(queued, &forward_alive, &forward_allowed, |id| *id,
            |metadata, pcm| send_pcm(&output, metadata, pcm, &forward_alive),
            |error| { let _ = pcm_queue::error(&output, error, &forward_alive); }, |_| {});
        let _ = forward_done.send(());
    });
    assert!(matches!(reader.recv_timeout(Duration::from_secs(1)).unwrap(),
        Ok(pcm_queue::Event::Begin { metadata: 0, .. })));
    // The first PCM fills the only output slot; the second sentence cannot
    // reserve budget until the forwarder finishes the first one.
    assert!(producer_result.recv_timeout(Duration::from_millis(60)).is_err());
    // Cancellation wakes the PCM selector and the budget waiter.
    alive.store(false, Ordering::Release);
    drop(cancel);
    drop(reader);
    assert!(producer_result.recv_timeout(Duration::from_secs(1)).is_ok());
    assert!(forward_result.recv_timeout(Duration::from_secs(1)).is_ok());
    producer.join().unwrap(); forwarder.join().unwrap();
}

#[test]
fn output_failure_unblocks_prefetch_without_misreporting_cancellation() {
    use std::{sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc}, time::Duration};
    let alive = Arc::new(AtomicBool::new(true)); let allowed = Arc::new(AtomicBool::new(true));
    let (stage, queued) = prefetch_stage::channel(128 * 1024);
    let (_cancel, output, reader) = pcm_queue::test_channel(1);
    let (done, result) = mpsc::channel();
    let (a, b) = (alive.clone(), allowed.clone());
    let producer = std::thread::spawn(move || {
        let first = prefetch_stage::sentence(&stage, 0, vec![0.1; 24_000], 0, &a, &b);
        let second = prefetch_stage::sentence(&stage, 1, vec![0.2; 12_000], 0, &a, &b);
        let _ = done.send((first, second));
    });
    let (forward_done, forward_result) = mpsc::channel();
    let (a, b) = (alive.clone(), allowed.clone());
    let forwarder = std::thread::spawn(move || {
        prefetch_stage::forward(queued, &a, &b, |id| *id,
            |metadata, pcm| send_pcm(&output, metadata, pcm, &a),
            |error| { let _ = pcm_queue::error(&output, error, &a); }, |_| {});
        let _ = forward_done.send(());
    });
    assert!(matches!(reader.recv_timeout(Duration::from_secs(1)).unwrap(),
        Ok(pcm_queue::Event::Begin { metadata: 0, .. })));
    assert!(result.recv_timeout(Duration::from_millis(60)).is_err());
    drop(reader);
    let (first, second) = result.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(first); assert!(!second);
    assert!(forward_result.recv_timeout(Duration::from_secs(1)).is_ok());
    assert!(alive.load(Ordering::Acquire));
    producer.join().unwrap(); forwarder.join().unwrap();
}
