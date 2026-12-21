//! Host integration harness for the experimental spool and real PCM transport.
#![allow(dead_code)]
#[path = "pcm_queue.rs"]
mod pcm_queue;
#[path = "prefetch_stage.rs"]
mod prefetch_stage;

#[cfg(all(test, feature = "reader-spooled-prefetch"))]
mod tests {
    use super::{pcm_queue, prefetch_stage};
    use std::{sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc}, time::Duration};

    #[test]
    fn chapter_is_queued_then_delivered_bit_exact_through_pcm_transport() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (_cancel, output, receiver) = pcm_queue::test_channel(1);
        let (producer, consumer) = prefetch_stage::spooled_channel(&std::env::temp_dir(),
            64 * 1024, 1024 * 1024, 64 * 1024).unwrap();
        let expected: Vec<Vec<f32>> = (0..80).map(|i| {
            let length = if i == 0 { pcm_queue::CHUNK_FRAMES * 2 + 1 } else { 17 + i };
            (0..length).map(|n| ((n + i) % 101) as f32 / 101.).collect()
        }).collect();
        for (index, pcm) in expected.iter().enumerate() {
            assert!(prefetch_stage::sentence(&producer, index, pcm.clone(), 16, &alive, &allowed));
        }
        drop(producer);
        let a = alive.clone(); let b = allowed.clone();
        let worker = std::thread::spawn(move || {
            prefetch_stage::forward(consumer, &a, &b, |id| *id,
                |id, pcm| {
                    let began = std::cell::Cell::new(false);
                    let ok = pcm_queue::sentence_observed(&output, id, pcm, &a, || began.set(true));
                    if ok { prefetch_stage::OutputResult::Complete }
                    else if began.get() { prefetch_stage::OutputResult::FailedAfterBegin }
                    else { prefetch_stage::OutputResult::FailedBeforeBegin }
                },
                |error| { let _ = pcm_queue::error(&output, error, &a); },
                |_| panic!("unexpected discarded sentence"));
        });
        for (index, expected_pcm) in expected.iter().enumerate() {
            match receiver.recv().unwrap().unwrap() {
                pcm_queue::Event::Begin { metadata, frames } => {
                    assert_eq!(metadata, index); assert_eq!(frames, expected_pcm.len());
                }
                _ => panic!("missing sentence metadata"),
            }
            let mut actual = Vec::new();
            while actual.len() < expected_pcm.len() {
                match receiver.recv().unwrap().unwrap() {
                    pcm_queue::Event::Pcm(chunk) => actual.extend(chunk),
                    _ => panic!("unexpected sentence metadata"),
                }
            }
            assert_eq!(&actual, expected_pcm);
        }
        worker.join().unwrap();
    }

    #[test]
    fn cancellation_releases_spool_and_blocked_pcm_output() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (cancel, output, receiver) = pcm_queue::test_channel(1);
        let bytes = pcm_queue::CHUNK_FRAMES * 2 * 4;
        let (producer, consumer) = prefetch_stage::spooled_channel(&std::env::temp_dir(),
            64 * 1024, bytes, 4096).unwrap();
        assert!(prefetch_stage::sentence(&producer, 1, vec![0.25; bytes / 4], 16, &alive, &allowed));
        let a = alive.clone(); let b = allowed.clone(); let (done, finished) = mpsc::channel();
        let output_worker = std::thread::spawn(move || {
            prefetch_stage::forward(consumer, &a, &b, |id| *id,
                |id, pcm| {
                    let began = std::cell::Cell::new(false);
                    let ok = pcm_queue::sentence_observed(&output, id, pcm, &a, || began.set(true));
                    if ok { prefetch_stage::OutputResult::Complete }
                    else if began.get() { prefetch_stage::OutputResult::FailedAfterBegin }
                    else { prefetch_stage::OutputResult::FailedBeforeBegin }
                }, |error| { let _ = pcm_queue::error(&output, error, &a); }, |_| {});
            done.send(()).unwrap();
        });
        assert!(matches!(receiver.recv().unwrap(), Ok(pcm_queue::Event::Begin { metadata: 1, .. })));
        let a = alive.clone(); let b = allowed.clone(); let (done, blocked) = mpsc::channel();
        let producer_worker = std::thread::spawn(move || {
            done.send(prefetch_stage::sentence(&producer, 2, vec![0.5; bytes / 4], 16, &a, &b)).unwrap();
        });
        assert!(blocked.recv_timeout(Duration::from_millis(60)).is_err());
        alive.store(false, Ordering::Release);
        drop(cancel);
        assert!(!blocked.recv_timeout(Duration::from_secs(1)).unwrap());
        finished.recv_timeout(Duration::from_secs(1)).unwrap();
        producer_worker.join().unwrap(); output_worker.join().unwrap();
    }

    #[test]
    #[ignore = "explicit synthetic storage probe; not a playback or device benchmark"]
    fn synthetic_chapter_storage_probe() {
        let alive = Arc::new(AtomicBool::new(true));
        let allowed = Arc::new(AtomicBool::new(true));
        let (_cancel, output, receiver) = pcm_queue::test_channel(1);
        let (producer, consumer) = prefetch_stage::spooled_channel(&std::env::temp_dir(),
            8 * 1024 * 1024, 32 * 1024 * 1024, 1024 * 1024).unwrap();
        let count = 40usize;
        let samples = 120_000usize;
        let start = std::time::Instant::now();
        for index in 0..count {
            assert!(prefetch_stage::sentence(&producer, index, vec![index as f32 / count as f32; samples], 16, &alive, &allowed));
        }
        let queue_elapsed = start.elapsed();
        drop(producer);
        let a = alive.clone(); let b = allowed.clone();
        let worker = std::thread::spawn(move || {
            prefetch_stage::forward(consumer, &a, &b, |id| *id,
                |id, pcm| {
                    let began = std::cell::Cell::new(false);
                    let ok = pcm_queue::sentence_observed(&output, id, pcm, &a, || began.set(true));
                    if ok { prefetch_stage::OutputResult::Complete }
                    else if began.get() { prefetch_stage::OutputResult::FailedAfterBegin }
                    else { prefetch_stage::OutputResult::FailedBeforeBegin }
                }, |error| { let _ = pcm_queue::error(&output, error, &a); }, |_| panic!("unexpected discard"));
        });
        let drain_start = std::time::Instant::now();
        for index in 0..count {
            assert!(matches!(receiver.recv().unwrap().unwrap(), pcm_queue::Event::Begin { metadata, frames }
                if metadata == index && frames == samples));
            let mut received = 0;
            while received < samples {
                match receiver.recv().unwrap().unwrap() {
                    pcm_queue::Event::Pcm(chunk) => {
                        assert!(chunk.iter().all(|sample| *sample == index as f32 / count as f32));
                        received += chunk.len();
                    }
                    _ => panic!("unexpected metadata"),
                }
            }
            assert_eq!(received, samples);
        }
        worker.join().unwrap();
        println!("synthetic_spool sentences={count} samples_per_sentence={samples} bytes={} queue_ms={} drain_ms={}",
            count * samples * 4, queue_elapsed.as_millis(), drain_start.elapsed().as_millis());
    }
}
