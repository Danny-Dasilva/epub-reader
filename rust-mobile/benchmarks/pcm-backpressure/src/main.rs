//! Host-only comparison of current full-channel polling and wakeable sending.
use std::{sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc}, thread, time::{Duration, Instant}};
use serde_json::{json, Value};
use pcm_backpressure_study::Session;

const HOLD: Duration = Duration::from_millis(500);
const WAIT: Duration = Duration::from_millis(50);
const SLOTS: usize = 16;
const CHUNK: usize = 12_000;

fn thread_cpu() -> Duration {
    let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    assert_eq!(unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut time) }, 0);
    Duration::new(time.tv_sec as u64, time.tv_nsec as u32)
}

fn trial(wakeable: bool, cancel: bool) -> Value {
    let active = Arc::new(AtomicBool::new(true));
    let alive = active.clone();
    let (ready_tx, ready_rx) = mpsc::channel();
    let (result_tx, result_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (worker, consumer) = if wakeable {
        let (tx, rx) = flume::bounded::<Result<(usize, Vec<f32>), &'static str>>(SLOTS);
        for i in 0..SLOTS { tx.send(Ok((i, vec![i as f32; CHUNK]))).unwrap(); }
        let worker = thread::spawn(move || {
            let begin = thread_cpu();
            let mut attempts = 0u32;
            let mut item = Err("terminal error");
            ready_tx.send(()).unwrap();
            let sent = loop {
                if !alive.load(Ordering::Acquire) { break false; }
                attempts += 1;
                match tx.send_timeout(item, WAIT) {
                    Ok(()) => break true,
                    Err(flume::SendTimeoutError::Timeout(value)) => item = value,
                    Err(flume::SendTimeoutError::Disconnected(_)) => break false,
                }
            };
            result_tx.send((Instant::now(), attempts, begin.elapsed_cpu(), sent)).unwrap();
        });
        let consumer = thread::spawn(move || {
            release_rx.recv().unwrap();
            let chunks: Vec<_> = (0..SLOTS).map(|_| rx.recv().unwrap()).collect();
            let second = if cancel { None } else { Some(rx.recv().unwrap()) };
            (Instant::now(), chunks, second)
        });
        (worker, consumer)
    } else {
        let (tx, rx) = mpsc::sync_channel::<Result<(usize, Vec<f32>), &'static str>>(SLOTS);
        for i in 0..SLOTS { tx.send(Ok((i, vec![i as f32; CHUNK]))).unwrap(); }
        let worker = thread::spawn(move || {
            let begin = thread_cpu();
            let mut attempts = 0u32;
            let mut item = Err("terminal error");
            ready_tx.send(()).unwrap();
            let sent = loop {
                if !alive.load(Ordering::Acquire) { break false; }
                attempts += 1;
                match tx.try_send(item) {
                    Ok(()) => break true,
                    Err(mpsc::TrySendError::Full(value)) => { item = value; thread::sleep(Duration::from_millis(10)); }
                    Err(mpsc::TrySendError::Disconnected(_)) => break false,
                }
            };
            result_tx.send((Instant::now(), attempts, begin.elapsed_cpu(), sent)).unwrap();
        });
        let consumer = thread::spawn(move || {
            release_rx.recv().unwrap();
            let chunks: Vec<_> = (0..SLOTS).map(|_| rx.recv().unwrap()).collect();
            let second = if cancel { None } else { Some(rx.recv().unwrap()) };
            (Instant::now(), chunks, second)
        });
        (worker, consumer)
    };
    ready_rx.recv().unwrap();
    // Deliberately cancel just after a 50 ms timeout boundary instead of
    // aligning the measurement to it; this exposes the fallback delay.
    let hold = if cancel { Duration::from_millis(551) } else { HOLD };
    thread::sleep(hold);
    let transition = Instant::now();
    if cancel { active.store(false, Ordering::Release); } else { release_tx.send(()).unwrap(); }
    let (finished, attempts, cpu, sent) = result_rx.recv_timeout(Duration::from_secs(3)).expect("producer stuck");
    if cancel { release_tx.send(()).unwrap(); }
    let (_, chunks, second) = consumer.join().unwrap();
    worker.join().unwrap();
    for (i, chunk) in chunks.into_iter().enumerate() {
        let (id, pcm) = chunk.unwrap();
        assert_eq!(id, i);
        assert_eq!(pcm.len(), CHUNK);
        assert!(pcm.iter().all(|sample| *sample == i as f32));
    }
    assert_eq!(sent, !cancel);
    assert_eq!(second, if cancel { None } else { Some(Err("terminal error")) });
    json!({"mode": if wakeable {"wakeable"} else {"polling"}, "case": if cancel {"cancel"} else {"resume"}, "hold_ms":hold.as_millis(), "wait_attempts":attempts, "thread_cpu_ms":cpu.as_secs_f64()*1000., "transition_to_producer_done_ms":finished.duration_since(transition).as_secs_f64()*1000.})
}

fn disconnect(wakeable: bool) -> Value {
    let (ready_tx, ready_rx) = mpsc::channel();
    let (result_tx, result_rx) = mpsc::channel();
    let (worker, release): (thread::JoinHandle<()>, Box<dyn FnOnce()>) = if wakeable {
        let (tx, rx) = flume::bounded(1);
        tx.send(1u32).unwrap();
        (thread::spawn(move || {
            ready_tx.send(()).unwrap();
            let result = tx.send_timeout(2, Duration::from_secs(3));
            result_tx.send((Instant::now(), matches!(result, Err(flume::SendTimeoutError::Disconnected(2))))).unwrap();
        }), Box::new(move || drop(rx)))
    } else {
        let (tx, rx) = mpsc::sync_channel(1);
        tx.send(1u32).unwrap();
        (thread::spawn(move || {
            ready_tx.send(()).unwrap();
            loop {
                match tx.try_send(2) {
                    Ok(()) => panic!("full channel accepted message"),
                    Err(mpsc::TrySendError::Full(_)) => thread::sleep(Duration::from_millis(10)),
                    Err(mpsc::TrySendError::Disconnected(2)) => break,
                    Err(_) => unreachable!(),
                }
            }
            result_tx.send((Instant::now(), true)).unwrap();
        }), Box::new(move || drop(rx)))
    };
    ready_rx.recv().unwrap();
    thread::sleep(Duration::from_millis(60));
    let start = Instant::now();
    release();
    let (end, disconnected) = result_rx.recv_timeout(Duration::from_secs(2)).expect("disconnect stuck");
    worker.join().unwrap();
    assert!(disconnected);
    json!({"mode":if wakeable {"wakeable"} else {"polling"}, "case":"disconnect", "transition_to_producer_done_ms":end.duration_since(start).as_secs_f64()*1000.})
}

fn signalled(cancel: bool) -> Value {
    let session = Arc::new(Session::default());
    let (tx, rx) = flume::bounded::<Result<(usize, Vec<f32>), &'static str>>(SLOTS);
    for i in 0..SLOTS { tx.send(Ok((i, vec![i as f32; CHUNK]))).unwrap(); }
    let (ready_tx, ready_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let worker = {
        let session = session.clone();
        thread::spawn(move || {
            let begin = thread_cpu();
            ready_tx.send(()).unwrap();
            let sent = session.send(&tx, Err("terminal error"));
            done_tx.send((Instant::now(), begin.elapsed_cpu(), sent)).unwrap();
        })
    };
    let consumer = thread::spawn(move || {
        release_rx.recv().unwrap();
        let chunks: Vec<_> = (0..SLOTS).map(|_| rx.recv().unwrap()).collect();
        let terminal = if cancel { None } else { Some(rx.recv().unwrap()) };
        (chunks, terminal)
    });
    ready_rx.recv().unwrap();
    let hold = if cancel { Duration::from_millis(551) } else { HOLD };
    thread::sleep(hold);
    let transition = Instant::now();
    if cancel { session.cancel(); } else { release_tx.send(()).unwrap(); }
    let (finished, cpu, sent) = done_rx.recv_timeout(Duration::from_secs(3)).expect("producer stuck");
    if cancel { release_tx.send(()).unwrap(); }
    let (chunks, terminal) = consumer.join().unwrap();
    worker.join().unwrap();
    for (i, chunk) in chunks.into_iter().enumerate() {
        let (id, pcm) = chunk.unwrap();
        assert_eq!(id, i);
        assert_eq!(pcm.len(), CHUNK);
        assert!(pcm.iter().all(|sample| *sample == i as f32));
    }
    assert_eq!(sent, !cancel);
    assert_eq!(terminal, if cancel { None } else { Some(Err("terminal error")) });
    json!({"mode":"signalled", "case":if cancel {"cancel"} else {"resume"}, "hold_ms":hold.as_millis(), "select_calls":1, "thread_cpu_ms":cpu.as_secs_f64()*1000., "transition_to_producer_done_ms":finished.duration_since(transition).as_secs_f64()*1000.})
}

trait ElapsedCpu { fn elapsed_cpu(self) -> Duration; }
impl ElapsedCpu for Duration { fn elapsed_cpu(self) -> Duration { thread_cpu().saturating_sub(self) } }

fn main() {
    let mut samples = Vec::new();
    for index in 0..4 {
        for wakeable in if index % 2 == 0 { [false, true] } else { [true, false] } {
            samples.push(trial(wakeable, false));
            samples.push(trial(wakeable, true));
            samples.push(disconnect(wakeable));
        }
        samples.push(signalled(false));
        samples.push(signalled(true));
    }
    println!("{}", serde_json::to_string_pretty(&json!({"hold_ms":HOLD.as_millis(),"timeout_ms":WAIT.as_millis(),"samples":samples})).unwrap());
}
