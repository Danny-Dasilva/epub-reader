use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::{
        io::Write,
        process::{Child, ChildStdin, Command, ExitStatus, Stdio},
        sync::Mutex,
        thread::{self, JoinHandle},
        time::Duration,
    };

    /// Owns and always reaps the output process. The independent watchdog can
    /// kill a stalled player even while its stdin write blocks the producer.
    struct AudioSink {
        child: Arc<Mutex<Child>>,
        input: Option<ChildStdin>,
        alive: Arc<AtomicBool>,
        shutdown: Arc<AtomicBool>,
        watchdog: Option<JoinHandle<()>>,
    }
    impl AudioSink {
        fn new(mut child: Child, alive: Arc<AtomicBool>) -> Result<Self, String> {
            let input = match child.stdin.take() {
                Some(input) => input,
                None => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Audio output pipe unavailable".into());
                }
            };
            let child = Arc::new(Mutex::new(child));
            let shutdown = Arc::new(AtomicBool::new(false));
            let watch_child = child.clone();
            let watch_alive = alive.clone();
            let watch_shutdown = shutdown.clone();
            let watchdog = thread::spawn(move || {
                while !watch_shutdown.load(Ordering::Acquire) {
                    if !watch_alive.load(Ordering::Acquire) {
                        if let Ok(mut child) = watch_child.lock() {
                            let _ = child.kill();
                        }
                        break;
                    }
                    thread::sleep(Duration::from_millis(25));
                }
            });
            Ok(Self {
                child,
                input: Some(input),
                alive,
                shutdown,
                watchdog: Some(watchdog),
            })
        }
        fn write(&mut self, pcm: &[f32]) -> Result<(), String> {
            if !self.alive.load(Ordering::Acquire) {
                return Err("playback stopped".into());
            }
            let bytes: Vec<u8> = pcm.iter().flat_map(|sample| sample.to_le_bytes()).collect();
            self.input
                .as_mut()
                .ok_or("audio pipe closed")?
                .write_all(&bytes)
                .map_err(|e| e.to_string())
        }
        fn finish(mut self) -> Result<ExitStatus, String> {
            drop(self.input.take());
            loop {
                let status = self
                    .child
                    .lock()
                    .map_err(|_| "audio process lock poisoned")?
                    .try_wait()
                    .map_err(|e| e.to_string())?;
                if let Some(status) = status {
                    return Ok(status);
                }
                thread::sleep(Duration::from_millis(25));
            }
        }
    }
    impl Drop for AudioSink {
        fn drop(&mut self) {
            drop(self.input.take());
            self.shutdown.store(true, Ordering::Release);
            if let Ok(mut child) = self.child.lock() {
                let _ = child.kill();
                let _ = child.wait();
            }
            if let Some(watchdog) = self.watchdog.take() {
                let _ = watchdog.join();
            }
        }
    }

    pub fn stream_audio(
        path: PathBuf,
        sentences: Vec<String>,
        alive: Arc<AtomicBool>,
    ) -> Result<(), String> {
        let engine = reader_tts::Phonon::load(path).map_err(|e| e.to_string())?;
        if !alive.load(Ordering::Acquire) {
            return Ok(());
        }
        let process = Command::new("pw-play")
            .args([
                "--raw",
                "--rate",
                "24000",
                "--channels",
                "1",
                "--format",
                "f32",
                "-",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .or_else(|_| {
                Command::new("aplay")
                    .args([
                        "-q", "-t", "raw", "-f", "FLOAT_LE", "-r", "24000", "-c", "1",
                    ])
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            })
            .map_err(|e| format!("No PipeWire or ALSA player: {e}"))?;
        let mut output = AudioSink::new(process, alive.clone())?;
        for text in sentences {
            if !alive.load(Ordering::Acquire) {
                break;
            }
            let mut write_error = None;
            engine
                .stream(&text, |pcm| {
                    if let Err(error) = output.write(pcm) {
                        write_error = Some(error);
                        return false;
                    }
                    true
                })
                .map_err(|e| e.to_string())?;
            if let Some(e) = write_error {
                if alive.load(Ordering::Acquire) {
                    return Err(format!("audio output: {e}"));
                }
                break;
            }
        }
        let status = output.finish()?;
        if !status.success() && alive.load(Ordering::Acquire) {
            return Err(format!("audio player exited: {status}"));
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn drop_kills_and_reaps_player() {
            let process = Command::new("sh")
                .args(["-c", "exec sleep 30"])
                .stdin(Stdio::piped())
                .spawn()
                .unwrap();
            let child_id = process.id();
            let output = AudioSink::new(process, Arc::new(AtomicBool::new(true))).unwrap();
            drop(output);
            // kill(0) returns ESRCH for a reaped process. Linux /proc is local.
            assert!(!std::path::Path::new(&format!("/proc/{child_id}")).exists());
        }
        #[test]
        fn cancellation_unblocks_stalled_write() {
            let process = Command::new("sh")
                .args(["-c", "exec sleep 30"])
                .stdin(Stdio::piped())
                .spawn()
                .unwrap();
            let alive = Arc::new(AtomicBool::new(true));
            let mut output = AudioSink::new(process, alive.clone()).unwrap();
            let cancel = thread::spawn(move || {
                thread::sleep(Duration::from_millis(100));
                alive.store(false, Ordering::Release);
            });
            let start = std::time::Instant::now();
            assert!(output.write(&vec![0.5; 4 * 1024 * 1024]).is_err());
            assert!(start.elapsed() < Duration::from_secs(3));
            cancel.join().unwrap();
        }
    }
}
#[cfg(target_os = "linux")]
pub use linux::stream_audio;
#[cfg(not(target_os = "linux"))]
pub fn stream_audio(_: PathBuf, _: Vec<String>, _: Arc<AtomicBool>) -> Result<(), String> {
    Err("Desktop audio currently supports Linux only.".into())
}
