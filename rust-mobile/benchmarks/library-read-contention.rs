//! Synthetic host comparison of index-lock scope during a real file read.
//! This is not an Android or full application benchmark.
use std::{fs::{self, File}, io::{Read, Write}, sync::{Arc, Mutex, mpsc}, time::Instant};

fn main() -> std::io::Result<()> {
    let path = std::env::temp_dir().join(format!("narrator-library-read-study-{}", std::process::id()));
    let mut file = File::create_new(&path)?;
    let chunk = vec![0x5a; 1024 * 1024];
    for _ in 0..32 { file.write_all(&chunk)?; }
    file.sync_all()?;
    drop(file);
    let result = (|| -> std::io::Result<()> {
        for round in 0..5 {
            for mode in if round % 2 == 0 { ["held", "released"] } else { ["released", "held"] } {
                let lock = Arc::new(Mutex::new(()));
                let worker_lock = lock.clone();
                let worker_path = path.clone();
                let (ready_tx, ready_rx) = mpsc::channel();
                let (go_tx, go_rx) = mpsc::channel();
                let worker = std::thread::spawn(move || {
                    let guard = worker_lock.lock().unwrap();
                    let mut input = File::open(worker_path).unwrap();
                    if mode == "released" { drop(guard); } else {
                        ready_tx.send(()).unwrap();
                        go_rx.recv().unwrap();
                        let mut data = Vec::new();
                        input.read_to_end(&mut data).unwrap();
                        assert_eq!(data.len(), 32 * 1024 * 1024);
                        drop(guard);
                        return;
                    }
                    ready_tx.send(()).unwrap();
                    go_rx.recv().unwrap();
                    let mut data = Vec::new();
                    input.read_to_end(&mut data).unwrap();
                    assert_eq!(data.len(), 32 * 1024 * 1024);
                });
                ready_rx.recv().unwrap();
                go_tx.send(()).unwrap();
                let start = Instant::now();
                let guard = lock.lock().unwrap();
                let elapsed = start.elapsed().as_nanos();
                drop(guard);
                worker.join().unwrap();
                println!("{round},{mode},{elapsed}");
            }
        }
        Ok(())
    })();
    fs::remove_file(path)?;
    result
}
