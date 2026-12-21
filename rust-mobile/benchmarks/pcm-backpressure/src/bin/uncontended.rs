//! Host-only throughput check against the actual Android baseline and copied candidate.
#[path = "../../../../prototypes/android-queue-baseline/src/pcm_queue.rs"]
mod baseline;
use pcm_backpressure_study::candidate_pcm_queue as candidate;
use serde_json::{json, Value};
use std::{sync::{Arc, Barrier, atomic::AtomicBool, mpsc}, thread, time::{Duration, Instant}};

const SENTENCES: usize = 128;
fn cpu() -> Duration {
    let mut value = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut value) }, 0);
    Duration::new(value.tv_sec as u64, value.tv_nsec as u32)
}

fn trial(wakeable: bool) -> Value {
    let alive = Arc::new(AtomicBool::new(true));
    let barrier = Arc::new(Barrier::new(2));
    let (result_tx, result_rx) = mpsc::channel();
    if wakeable {
        let (_signal, cancelled) = flume::bounded(0);
        let (tx, rx) = candidate::channel(candidate::QUEUE_SLOTS, cancelled);
        let (worker_alive, worker_barrier) = (alive.clone(), barrier.clone());
        let worker = thread::spawn(move || {
            let pcm = vec![0.25; candidate::CHUNK_FRAMES];
            worker_barrier.wait();
            let begin = cpu();
            for i in 0..SENTENCES { assert!(candidate::sentence(&tx, i, &pcm, &worker_alive)); }
            result_tx.send(cpu().saturating_sub(begin)).unwrap();
        });
        let start = Instant::now(); barrier.wait();
        for i in 0..SENTENCES {
            assert!(matches!(candidate::receive(&rx, &alive), Some(Ok(candidate::Event::Begin { metadata, frames })) if metadata == i && frames == candidate::CHUNK_FRAMES));
            assert!(matches!(candidate::receive(&rx, &alive), Some(Ok(candidate::Event::Pcm(pcm))) if pcm.len() == candidate::CHUNK_FRAMES && pcm.iter().all(|v| *v == 0.25)));
        }
        let elapsed = start.elapsed();
        let worker_cpu = result_rx.recv().unwrap(); worker.join().unwrap();
        json!({"mode":"signalled", "elapsed_ms":elapsed.as_secs_f64()*1000., "producer_cpu_ms":worker_cpu.as_secs_f64()*1000.})
    } else {
        let (tx, rx) = mpsc::sync_channel(baseline::QUEUE_SLOTS);
        let (worker_alive, worker_barrier) = (alive.clone(), barrier.clone());
        let worker = thread::spawn(move || {
            let pcm = vec![0.25; baseline::CHUNK_FRAMES];
            worker_barrier.wait();
            let begin = cpu();
            for i in 0..SENTENCES { assert!(baseline::sentence(&tx, i, &pcm, &worker_alive)); }
            result_tx.send(cpu().saturating_sub(begin)).unwrap();
        });
        let start = Instant::now(); barrier.wait();
        for i in 0..SENTENCES {
            assert!(matches!(baseline::receive(&rx, &alive), Some(Ok(baseline::Event::Begin { metadata, frames })) if metadata == i && frames == baseline::CHUNK_FRAMES));
            assert!(matches!(baseline::receive(&rx, &alive), Some(Ok(baseline::Event::Pcm(pcm))) if pcm.len() == baseline::CHUNK_FRAMES && pcm.iter().all(|v| *v == 0.25)));
        }
        let elapsed = start.elapsed();
        let worker_cpu = result_rx.recv().unwrap(); worker.join().unwrap();
        json!({"mode":"polling", "elapsed_ms":elapsed.as_secs_f64()*1000., "producer_cpu_ms":worker_cpu.as_secs_f64()*1000.})
    }
}

fn main() {
    let mut rows = Vec::new();
    for i in 0..6 {
        for mode in if i % 2 == 0 { [false, true] } else { [true, false] } {
            rows.push(trial(mode));
        }
    }
    println!("{}", serde_json::to_string_pretty(&json!({"sentences":SENTENCES,"frames_per_sentence":12_000,"samples":rows})).unwrap());
}
