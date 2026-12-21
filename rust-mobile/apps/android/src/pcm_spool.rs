//! Experimental single-file PCM ring for chapter lookahead.
//!
//! A single producer reserves and writes in order. Released slots are reclaimed
//! in reservation order even if a consumer drops them out of order. The file is unlinked immediately
//! after creation so a crash cannot leave reader audio in the cache directory.
//! The budget bounds live PCM and caller-accounted metadata, not kernel page
//! cache, in-flight synthesis, readback allocations or platform audio buffers.
use std::{
    collections::VecDeque,
    fs::{File, OpenOptions},
    io::{self, ErrorKind},
    os::unix::{fs::{FileExt, OpenOptionsExt}},
    path::Path,
    sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, AtomicU64, Ordering}},
    time::Duration,
};

const POLL: Duration = Duration::from_millis(20);
const BLOCK_SAMPLES: usize = 4096;
const SLOT_OVERHEAD: usize = 128;
static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

struct Allocation { id: u64, bytes: usize, metadata: usize, released: bool }
#[derive(Default)]
struct Budget { write_at: usize, used: usize, metadata: usize, failed: bool, next_id: u64, allocations: VecDeque<Allocation> }
struct Shared {
    file: File,
    capacity: usize,
    metadata_limit: usize,
    budget: Mutex<Budget>,
    released: Condvar,
    #[cfg(test)]
    cancel_after_blocks: std::sync::atomic::AtomicUsize,
}

pub struct Spool { shared: Arc<Shared> }
pub struct Slot { shared: Arc<Shared>, id: u64, start: usize, bytes: usize, checksum: u64 }
/// Nonblocking admission keeps a stopped preloader from waiting for a cache
/// slot that cannot be released until the user starts playback or seeks.
pub enum TryWrite { Stored(Slot), Full, Cancelled }

fn advance(start: usize, amount: usize, capacity: usize) -> usize {
    let tail = capacity - start;
    if amount >= tail { amount - tail } else { start + amount }
}

// Detect accidental changes to otherwise finite PCM too. This is an integrity
// check for temporary files, not an authentication mechanism.
fn checksum_sample(checksum: u64, sample_bits: u32) -> u64 {
    (checksum ^ sample_bits as u64).wrapping_mul(0x100000001b3)
}
const CHECKSUM_SEED: u64 = 0xcbf29ce484222325;

impl Spool {
    pub fn new(directory: &Path, capacity: usize, metadata_limit: usize) -> io::Result<Self> {
        if capacity < 4 || capacity % 4 != 0 || metadata_limit == 0 {
            return Err(io::Error::new(ErrorKind::InvalidInput, "invalid spool budget"));
        }
        let mut result = None;
        for _ in 0..32 {
            let id = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
            let path = directory.join(format!(".narrator-pcm-{}-{id}", std::process::id()));
            match OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&path) {
                Ok(file) => {
                    // Only unlink the exact file just created by this process.
                    std::fs::remove_file(path)?;
                    result = Some(file);
                    break;
                }
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        let file = result.ok_or_else(|| io::Error::new(ErrorKind::AlreadyExists, "cannot allocate spool file"))?;
        Ok(Self { shared: Arc::new(Shared { file, capacity, metadata_limit,
            budget: Mutex::new(Budget::default()), released: Condvar::new(),
            #[cfg(test)]
            cancel_after_blocks: std::sync::atomic::AtomicUsize::new(0),
        }) })
    }

    #[cfg(test)]
    pub(super) fn corrupt_first_sample_for_test(&self) {
        self.shared.file.write_all_at(&f32::NAN.to_le_bytes(), 0).unwrap();
    }
    #[cfg(test)]
    pub(super) fn fail_writes_for_test(&self) {
        self.shared.budget.lock().unwrap().failed = true;
    }

    /// Returns `None` on cancellation. Oversized sentences are rejected before
    /// admission so a caller can select a bounded fallback without deadlock.
    pub fn write(&self, pcm: &[f32], metadata: usize, alive: &AtomicBool, allowed: &AtomicBool) -> io::Result<Option<Slot>> {
        match self.write_inner(pcm, metadata, alive, allowed, true)? {
            TryWrite::Stored(slot) => Ok(Some(slot)),
            TryWrite::Cancelled => Ok(None),
            TryWrite::Full => unreachable!("blocking spool write cannot return full"),
        }
    }

    /// Try once without waiting for capacity. An accepted slot has exactly
    /// the same validation, cancellation and release behavior as `write`.
    pub fn try_write(&self, pcm: &[f32], metadata: usize, alive: &AtomicBool, allowed: &AtomicBool) -> io::Result<TryWrite> {
        self.write_inner(pcm, metadata, alive, allowed, false)
    }

    fn write_inner(&self, pcm: &[f32], metadata: usize, alive: &AtomicBool, allowed: &AtomicBool,
        wait: bool) -> io::Result<TryWrite> {
        let bytes = pcm.len().checked_mul(4).ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "PCM size overflow"))?;
        let metadata = metadata.checked_add(SLOT_OVERHEAD).ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "metadata size overflow"))?;
        if bytes == 0 || bytes > self.shared.capacity || metadata > self.shared.metadata_limit {
            return Err(io::Error::new(ErrorKind::InvalidInput, "sentence exceeds spool budget"));
        }
        for chunk in pcm.chunks(BLOCK_SAMPLES) {
            if !alive.load(Ordering::Acquire) || !allowed.load(Ordering::Acquire) { return Ok(TryWrite::Cancelled); }
            if chunk.iter().any(|sample| !sample.is_finite()) {
                return Err(io::Error::new(ErrorKind::InvalidData, "non-finite PCM"));
            }
        }
        let shared = &self.shared;
        let mut budget = shared.budget.lock().map_err(|_| io::Error::other("spool budget poisoned"))?;
        while alive.load(Ordering::Acquire) && allowed.load(Ordering::Acquire) {
            if budget.failed { return Err(io::Error::other("spool stopped after a failed write")); }
            if budget.used <= shared.capacity - bytes && budget.metadata <= shared.metadata_limit - metadata {
                let start = budget.write_at;
                let id = budget.next_id.checked_add(1).ok_or_else(|| io::Error::other("spool sequence exhausted"))?;
                budget.next_id = id;
                budget.write_at = advance(start, bytes, shared.capacity);
                budget.used += bytes; budget.metadata += metadata;
                budget.allocations.push_back(Allocation { id, bytes, metadata, released: false });
                drop(budget);
                let mut slot = Slot { shared: shared.clone(), id, start, bytes, checksum: CHECKSUM_SEED };
                let mut buf = [0u8; BLOCK_SAMPLES * 4];
                let mut offset = 0;
                for chunk in pcm.chunks(BLOCK_SAMPLES) {
                    if !alive.load(Ordering::Acquire) || !allowed.load(Ordering::Acquire) {
                        // The abandoned slot is never exposed. Dropping it
                        // releases its reservation only after this writer has
                        // stopped, so a later session can safely reuse space.
                        return Ok(TryWrite::Cancelled);
                    }
                    for (sample, out) in chunk.iter().zip(buf.chunks_exact_mut(4)) {
                        slot.checksum = checksum_sample(slot.checksum, sample.to_bits());
                        out.copy_from_slice(&sample.to_le_bytes());
                    }
                    if let Err(error) = slot.write_bytes(offset, &buf[..chunk.len() * 4]) {
                        slot.stop_writes();
                        return Err(error);
                    }
                    offset += chunk.len() * 4;
                    #[cfg(test)]
                    if shared.cancel_after_blocks.fetch_update(Ordering::AcqRel, Ordering::Acquire,
                        |remaining| remaining.checked_sub(1)).ok() == Some(1) {
                        alive.store(false, Ordering::Release);
                    }
                }
                return Ok(TryWrite::Stored(slot));
            }
            if !wait { return Ok(TryWrite::Full); }
            budget = shared.released.wait_timeout(budget, POLL)
                .map_err(|_| io::Error::other("spool budget poisoned"))?.0;
        }
        Ok(TryWrite::Cancelled)
    }
}

impl Slot {
    #[cfg(feature = "diagnostic-preload-disk-corruption")]
    pub(crate) fn corrupt_for_diagnostic(&self) -> io::Result<()> {
        let mut bytes = [0u8; 4];
        self.shared.file.read_exact_at(&mut bytes, self.start as u64)?;
        // Flip the sign bit, preserving a finite value while changing its bits.
        bytes[3] ^= 0x80;
        self.write_bytes(0, &bytes)
    }
    fn stop_writes(&self) {
        if let Ok(mut budget) = self.shared.budget.lock() {
            budget.failed = true;
            self.shared.released.notify_all();
        }
    }
    fn write_bytes(&self, offset: usize, bytes: &[u8]) -> io::Result<()> {
        let position = advance(self.start, offset, self.shared.capacity);
        let first = bytes.len().min(self.shared.capacity - position);
        self.shared.file.write_all_at(&bytes[..first], position as u64)?;
        if first < bytes.len() { self.shared.file.write_all_at(&bytes[first..], 0)?; }
        Ok(())
    }
    /// Cancellation is checked between bounded reads; a single filesystem
    /// call may still block in the kernel and needs device validation.
    pub fn read(&self, alive: &AtomicBool, allowed: &AtomicBool) -> io::Result<Option<Vec<f32>>> {
        if !alive.load(Ordering::Acquire) || !allowed.load(Ordering::Acquire) { return Ok(None); }
        let mut output = Vec::new();
        output.try_reserve_exact(self.bytes / 4).map_err(|_| io::Error::other("cannot allocate spooled PCM"))?;
        let mut buf = [0u8; BLOCK_SAMPLES * 4];
        let mut offset = 0;
        let mut checksum = CHECKSUM_SEED;
        while offset < self.bytes {
            if !alive.load(Ordering::Acquire) || !allowed.load(Ordering::Acquire) { return Ok(None); }
            let size = (self.bytes - offset).min(buf.len());
            let position = advance(self.start, offset, self.shared.capacity);
            let first = size.min(self.shared.capacity - position);
            self.shared.file.read_exact_at(&mut buf[..first], position as u64)?;
            if first < size { self.shared.file.read_exact_at(&mut buf[first..size], 0)?; }
            for bytes in buf[..size].chunks_exact(4) {
                let sample = f32::from_le_bytes(bytes.try_into().unwrap());
                if !sample.is_finite() { return Err(io::Error::new(ErrorKind::InvalidData, "non-finite spooled PCM")); }
                checksum = checksum_sample(checksum, sample.to_bits());
                output.push(sample);
            }
            offset += size;
        }
        if checksum != self.checksum { return Err(io::Error::new(ErrorKind::InvalidData, "spooled PCM checksum mismatch")); }
        Ok(Some(output))
    }
}
impl Drop for Slot {
    fn drop(&mut self) {
        if let Ok(mut budget) = self.shared.budget.lock() {
            if let Some(allocation) = budget.allocations.iter_mut().find(|allocation| allocation.id == self.id) {
                allocation.released = true;
            }
            while budget.allocations.front().is_some_and(|allocation| allocation.released) {
                if let Some(allocation) = budget.allocations.pop_front() {
                    budget.used -= allocation.bytes;
                    budget.metadata -= allocation.metadata;
                }
            }
            self.shared.released.notify_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, thread};

    #[test]
    fn round_trips_bits_across_ring_wrap() {
        let spool = Spool::new(&std::env::temp_dir(), 32, 1024).unwrap();
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let first = spool.write(&[1., -0., 0.25, -0.5, 2.], 1, &alive, &allowed).unwrap().unwrap();
        let second = spool.write(&[4., 5.], 1, &alive, &allowed).unwrap().unwrap();
        assert_eq!(first.read(&alive, &allowed).unwrap().unwrap().iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            [1f32, -0., 0.25, -0.5, 2.].map(f32::to_bits));
        drop(first);
        let wrapped = spool.write(&[6., 7., 8., 9.], 1, &alive, &allowed).unwrap().unwrap();
        assert_eq!(second.read(&alive, &allowed).unwrap().unwrap(), [4., 5.]);
        assert_eq!(wrapped.read(&alive, &allowed).unwrap().unwrap(), [6., 7., 8., 9.]);
    }

    #[test]
    fn out_of_order_release_does_not_overwrite_live_audio() {
        let spool = Arc::new(Spool::new(&std::env::temp_dir(), 32, 1024).unwrap());
        let alive = Arc::new(AtomicBool::new(true)); let allowed = Arc::new(AtomicBool::new(true));
        let first = spool.write(&[1.; 4], 1, &alive, &allowed).unwrap().unwrap();
        let second = spool.write(&[2.; 4], 1, &alive, &allowed).unwrap().unwrap();
        drop(second);
        let (started, ready) = mpsc::channel(); let (done, result) = mpsc::channel();
        let s = spool.clone(); let a = alive.clone(); let b = allowed.clone();
        let worker = thread::spawn(move || { started.send(()).unwrap(); done.send(s.write(&[3.; 4], 1, &a, &b).unwrap()).unwrap(); });
        ready.recv().unwrap();
        assert!(result.recv_timeout(Duration::from_millis(60)).is_err());
        assert_eq!(first.read(&alive, &allowed).unwrap().unwrap(), [1.; 4]);
        drop(first);
        let third = result.recv_timeout(Duration::from_secs(1)).unwrap().unwrap();
        assert_eq!(third.read(&alive, &allowed).unwrap().unwrap(), [3.; 4]);
        worker.join().unwrap();
    }

    #[test]
    fn nonblocking_admission_reports_capacity_and_keeps_existing_audio() {
        let spool = Spool::new(&std::env::temp_dir(), 16, 1024).unwrap();
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let first = match spool.try_write(&[1., -0., 2., 3.], 0, &alive, &allowed).unwrap() {
            TryWrite::Stored(slot) => slot, _ => panic!("first sentence not stored"),
        };
        assert!(matches!(spool.try_write(&[4.], 0, &alive, &allowed).unwrap(), TryWrite::Full));
        assert_eq!(first.read(&alive, &allowed).unwrap().unwrap().iter().map(|x| x.to_bits()).collect::<Vec<_>>(),
            [1f32, -0., 2., 3.].map(f32::to_bits));
        drop(first);
        let next = match spool.try_write(&[4.], 0, &alive, &allowed).unwrap() {
            TryWrite::Stored(slot) => slot, _ => panic!("released capacity not reused"),
        };
        assert_eq!(next.read(&alive, &allowed).unwrap().unwrap(), [4.]);
        alive.store(false, Ordering::Release);
        assert!(matches!(spool.try_write(&[5.], 0, &alive, &allowed).unwrap(), TryWrite::Cancelled));
    }

    #[test]
    fn nonblocking_admission_honors_metadata_and_invalid_audio() {
        let spool = Spool::new(&std::env::temp_dir(), 64, SLOT_OVERHEAD).unwrap();
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let slot = match spool.try_write(&[1.], 0, &alive, &allowed).unwrap() {
            TryWrite::Stored(slot) => slot, _ => panic!("first sentence not stored"),
        };
        assert!(matches!(spool.try_write(&[2.], 0, &alive, &allowed).unwrap(), TryWrite::Full));
        assert_eq!(spool.try_write(&[f32::NAN], 0, &alive, &allowed).err().unwrap().kind(), ErrorKind::InvalidData);
        assert_eq!(slot.read(&alive, &allowed).unwrap().unwrap(), [1.]);
        drop(slot);
        assert!(matches!(spool.try_write(&[2.], 0, &alive, &allowed).unwrap(), TryWrite::Stored(_)));
    }

    #[test]
    fn finite_corruption_is_rejected_before_pcm_is_returned() {
        let spool = Spool::new(&std::env::temp_dir(), 32, 1024).unwrap();
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let slot = spool.write(&[0.25, -0.5], 0, &alive, &allowed).unwrap().unwrap();
        slot.write_bytes(4, &0.75f32.to_le_bytes()).unwrap();
        assert_eq!(slot.read(&alive, &allowed).unwrap_err().kind(), ErrorKind::InvalidData);
    }
    #[test]
    fn file_lives_until_the_last_inflight_slot_is_released() {
        let spool = Spool::new(&std::env::temp_dir(), 32, 1024).unwrap();
        let weak = Arc::downgrade(&spool.shared);
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let slot = spool.write(&[0.25, 0.5], 0, &alive, &allowed).unwrap().unwrap();
        drop(spool);
        assert!(weak.upgrade().is_some());
        assert_eq!(slot.read(&alive, &allowed).unwrap().unwrap(), [0.25, 0.5]);
        drop(slot);
        assert!(weak.upgrade().is_none());
    }
    #[test]
    fn cancelling_a_partial_write_does_not_disable_later_sessions() {
        let spool = Spool::new(&std::env::temp_dir(), BLOCK_SAMPLES * 12, 1024).unwrap();
        let old_alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let first = spool.write(&[0.25; 4], 0, &old_alive, &allowed).unwrap().unwrap();
        spool.shared.cancel_after_blocks.store(1, Ordering::Release);
        assert!(matches!(spool.try_write(&vec![0.5; BLOCK_SAMPLES + 1], 0, &old_alive, &allowed).unwrap(), TryWrite::Cancelled));
        let new_alive = AtomicBool::new(true);
        let next = match spool.try_write(&[0.75; 4], 0, &new_alive, &allowed).unwrap() {
            TryWrite::Stored(slot) => slot, _ => panic!("later session could not reuse spool"),
        };
        assert_eq!(first.read(&new_alive, &allowed).unwrap().unwrap(), [0.25; 4]);
        assert_eq!(next.read(&new_alive, &allowed).unwrap().unwrap(), [0.75; 4]);
    }

    #[test]
    fn metadata_and_cancellation_apply_backpressure() {
        let spool = Arc::new(Spool::new(&std::env::temp_dir(), 1024, SLOT_OVERHEAD).unwrap());
        let alive = Arc::new(AtomicBool::new(true)); let allowed = Arc::new(AtomicBool::new(true));
        let _first = spool.write(&[1.], 0, &alive, &allowed).unwrap().unwrap();
        let (done, result) = mpsc::channel();
        let s = spool.clone(); let a = alive.clone(); let b = allowed.clone();
        let worker = thread::spawn(move || done.send(s.write(&[2.], 0, &a, &b).unwrap()).unwrap());
        assert!(result.recv_timeout(Duration::from_millis(60)).is_err());
        alive.store(false, Ordering::Release);
        assert!(result.recv_timeout(Duration::from_secs(1)).unwrap().is_none());
        worker.join().unwrap();
    }

    #[test]
    fn rejects_oversized_empty_or_nonfinite_pcm() {
        let spool = Spool::new(&std::env::temp_dir(), 16, 1024).unwrap();
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        assert!(spool.write(&[], 0, &alive, &allowed).is_err());
        assert!(spool.write(&[1.; 5], 0, &alive, &allowed).is_err());
        assert!(spool.write(&[f32::NAN], 0, &alive, &allowed).is_err());
        assert!(spool.write(&[f32::INFINITY], 0, &alive, &allowed).is_err());
    }

    #[test]
    fn concurrent_producer_and_consumer_preserve_pcm_across_many_wraps() {
        let spool = Arc::new(Spool::new(&std::env::temp_dir(), 4096, 4096).unwrap());
        let alive = Arc::new(AtomicBool::new(true)); let allowed = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::sync_channel(8);
        let s = spool.clone(); let a = alive.clone(); let b = allowed.clone();
        let worker = thread::spawn(move || {
            for i in 0..300u32 {
                let pcm = vec![i as f32 / 300.; (i as usize % 53) + 1];
                let slot = s.write(&pcm, 16, &a, &b).unwrap().unwrap();
                tx.send((pcm, slot)).unwrap();
            }
        });
        for (expected, slot) in rx {
            assert_eq!(slot.read(&alive, &allowed).unwrap().unwrap(), expected);
        }
        worker.join().unwrap();
        let budget = spool.shared.budget.lock().unwrap();
        assert_eq!((budget.used, budget.metadata, budget.allocations.len()), (0, 0, 0));
    }

    #[test]
    fn invalid_spooled_data_is_rejected_and_failed_writer_is_fenced() {
        let spool = Spool::new(&std::env::temp_dir(), 64, 1024).unwrap();
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let slot = spool.write(&[1., 2.], 0, &alive, &allowed).unwrap().unwrap();
        spool.shared.file.write_all_at(&f32::NAN.to_le_bytes(), slot.start as u64).unwrap();
        assert!(slot.read(&alive, &allowed).is_err());
        slot.stop_writes();
        drop(slot);
        assert!(spool.write(&[3.], 0, &alive, &allowed).is_err());
    }
    #[test]
    fn cancelled_read_returns_no_pcm() {
        let spool = Spool::new(&std::env::temp_dir(), 64, 1024).unwrap();
        let alive = AtomicBool::new(true); let allowed = AtomicBool::new(true);
        let slot = spool.write(&[1., 2.], 0, &alive, &allowed).unwrap().unwrap();
        alive.store(false, Ordering::Release);
        assert!(slot.read(&alive, &allowed).unwrap().is_none());
    }
}
