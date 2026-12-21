//! Bounded buffering for audio beyond the CTC alignment limit.

pub const ALIGN_LIMIT_FRAMES: usize = 24_000 * 20;

pub struct LongStream {
    buffered: Vec<f32>,
    streaming: bool,
    limit: usize,
}

impl LongStream {
    pub fn new(limit: usize) -> Self {
        Self { buffered: Vec::new(), streaming: false, limit }
    }

    /// Emits the buffered prefix once the limit is exceeded, followed by all
    /// subsequent chunks. An emitter rejection stops immediately. Invalid
    /// samples are rejected before emitting any part of the current chunk.
    pub fn push_cancellable(
        &mut self,
        chunk: &[f32],
        is_live: impl Fn() -> bool,
        mut emit: impl FnMut(&[f32]) -> bool,
    ) -> Result<bool, &'static str> {
        // A model chunk is not guaranteed to be small. Bound each validation
        // pass so cancellation need not wait for an entire chunk, and validate
        // the entire chunk before releasing a buffered prefix.
        for block in chunk.chunks(12_000) {
            if !is_live() { return Ok(false); }
            if block.iter().any(|sample| !sample.is_finite()) {
                return Err("Speech synthesis produced invalid audio");
            }
        }
        if !is_live() { return Ok(false); }
        if chunk.is_empty() { return Ok(true); }
        if !self.streaming && self.buffered.len().checked_add(chunk.len()).is_some_and(|len| len <= self.limit) {
            self.buffered.try_reserve(chunk.len())
                .map_err(|_| "Could not allocate speech audio buffer")?;
            self.buffered.extend_from_slice(chunk);
            return Ok(true);
        }
        if !self.streaming {
            self.streaming = true;
            if !self.buffered.is_empty() && !emit(&self.buffered) { return Ok(false); }
            self.buffered = Vec::new();
        }
        if !is_live() { return Ok(false); }
        Ok(emit(chunk))
    }

    #[cfg(test)]
    fn push(&mut self, chunk: &[f32], emit: impl FnMut(&[f32]) -> bool) -> Result<bool, &'static str> {
        self.push_cancellable(chunk, || true, emit)
    }

    /// A short phrase remains whole for normal alignment. A long phrase has
    /// already been emitted without claimed word timings.
    pub fn finish(self) -> Option<Vec<f32>> {
        (!self.streaming).then_some(self.buffered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_limit_stays_whole_for_alignment() {
        let mut stream = LongStream::new(4);
        assert!(stream.push(&[1., 2.], |_| panic!("short audio emitted")).unwrap());
        assert!(stream.push(&[3., 4.], |_| panic!("exact limit emitted")).unwrap());
        assert_eq!(stream.finish().unwrap(), vec![1., 2., 3., 4.]);
    }
    #[test]
    fn crossing_limit_emits_each_frame_once_in_order() {
        let mut stream = LongStream::new(4);
        let mut out = Vec::new();
        assert!(stream.push(&[1., 2.], |p| { out.extend_from_slice(p); true }).unwrap());
        assert!(stream.push(&[3., 4., 5.], |p| { out.extend_from_slice(p); true }).unwrap());
        assert!(stream.push(&[6., 7.], |p| { out.extend_from_slice(p); true }).unwrap());
        assert!(stream.finish().is_none());
        assert_eq!(out, vec![1., 2., 3., 4., 5., 6., 7.]);
    }
    #[test]
    fn streams_past_the_previous_sky_sentence_limit() {
        let mut stream = LongStream::new(ALIGN_LIMIT_FRAMES);
        let mut frames = 0usize;
        for index in 0..22 {
            let chunk = vec![index as f32; 100_000];
            assert!(stream.push(&chunk, |pcm| {
                for &sample in pcm {
                    assert_eq!(sample, (frames / 100_000) as f32);
                    frames += 1;
                }
                true
            }).unwrap());
        }
        assert!(stream.finish().is_none());
        assert_eq!(frames, 2_200_000);
    }
    #[test]
    fn rejection_stops_before_emitting_later_chunk() {
        let mut stream = LongStream::new(2);
        assert!(stream.push(&[1., 2.], |_| true).unwrap());
        let mut attempts = Vec::new();
        assert!(!stream.push(&[3.], |p| { attempts.push(p.to_vec()); false }).unwrap());
        assert_eq!(attempts, vec![vec![1., 2.]]);
    }
    #[test]
    fn invalid_crossing_chunk_never_releases_valid_prefix() {
        let mut stream = LongStream::new(2);
        assert!(stream.push(&[1., 2.], |_| true).unwrap());
        let mut calls = 0;
        assert!(stream.push(&[f32::NAN], |_| { calls += 1; true }).is_err());
        assert_eq!(calls, 0);
    }
    #[test]
    fn cancellation_stops_validation_before_a_later_bad_sample_or_emission() {
        use std::cell::Cell;
        let mut stream = LongStream::new(1);
        let mut chunk = vec![0.; 24_001];
        chunk[24_000] = f32::NAN;
        let checks = Cell::new(0);
        let mut emits = 0;
        let result = stream.push_cancellable(&chunk, || {
            let next = checks.get() + 1;
            checks.set(next);
            next == 1
        }, |_| { emits += 1; true }).unwrap();
        assert!(!result);
        assert_eq!(checks.get(), 2);
        assert_eq!(emits, 0);
        assert_eq!(stream.finish().unwrap(), Vec::<f32>::new());
    }

    #[test]
    fn cancellation_after_prefix_does_not_emit_the_crossing_chunk() {
        use std::cell::Cell;
        let mut stream = LongStream::new(1);
        assert!(stream.push(&[1.], |_| unreachable!()).unwrap());
        let live = Cell::new(true);
        let mut out = Vec::new();
        let result = stream.push_cancellable(&[2.], || live.get(), |pcm| {
            out.extend_from_slice(pcm);
            live.set(false);
            true
        }).unwrap();
        assert!(!result);
        assert_eq!(out, vec![1.]);
    }

    #[test]
    fn invalid_later_chunk_preserves_only_prior_valid_audio() {
        let mut stream = LongStream::new(1);
        let mut out = Vec::new();
        assert!(stream.push(&[1., 2.], |p| { out.extend_from_slice(p); true }).unwrap());
        assert!(stream.push(&[3., f32::INFINITY], |p| { out.extend_from_slice(p); true }).is_err());
        assert_eq!(out, vec![1., 2.]);
    }
}

#[cfg(test)]
#[path = "pcm_queue.rs"]
mod pcm_queue_for_test;

#[cfg(test)]
mod transport_tests {
    use super::{LongStream, pcm_queue_for_test as queue};
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::channel};
    use std::time::Duration;

    #[test]
    fn pieces_keep_sentence_warning_and_late_error_follows_pcm() {
        let (_cancel, tx, rx) = queue::test_channel(8);
        let alive = AtomicBool::new(true);
        let mut stream = LongStream::new(2);
        let emit = |pcm: &[f32]| queue::sentence(&tx, (3, 7, Some("unavailable")), pcm, &alive);
        assert!(stream.push(&[1., 2.], emit).unwrap());
        assert!(stream.push(&[3.], emit).unwrap());
        let error = stream.push(&[f32::NAN], emit).unwrap_err();
        assert!(queue::error(&tx, error.into(), &alive));
        drop(tx);
        assert!(matches!(rx.recv().unwrap(), Ok(queue::Event::Begin { metadata: (3, 7, Some("unavailable")), frames: 2 })));
        assert!(matches!(rx.recv().unwrap(), Ok(queue::Event::Pcm(pcm)) if pcm == [1., 2.]));
        assert!(matches!(rx.recv().unwrap(), Ok(queue::Event::Begin { metadata: (3, 7, Some("unavailable")), frames: 1 })));
        assert!(matches!(rx.recv().unwrap(), Ok(queue::Event::Pcm(pcm)) if pcm == [3.]));
        assert!(matches!(rx.recv().unwrap(), Err(e) if e == "Speech synthesis produced invalid audio"));
    }

    #[test]
    fn a_full_bounded_output_queue_can_cancel_an_active_long_stream() {
        let (cancel, tx, rx) = queue::test_channel(1);
        let (done_tx, done_rx) = channel();
        let alive = Arc::new(AtomicBool::new(true));
        let worker_alive = alive.clone();
        let worker = std::thread::spawn(move || {
            let mut stream = LongStream::new(2);
            stream.push(&[1., 2.], |_| unreachable!()).unwrap();
            let sent = stream.push(&[3., 4., 5.], |pcm| queue::sentence(&tx, (), pcm, &worker_alive)).unwrap();
            done_tx.send(sent).unwrap();
        });
        assert!(matches!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Ok(queue::Event::Begin { frames: 2, .. })));
        // Prefix audio occupies the only slot; metadata for the next piece must
        // wait until the consumer drains or cancellation is observed.
        assert!(done_rx.recv_timeout(Duration::from_millis(50)).is_err());
        alive.store(false, Ordering::Release);
        drop(cancel);
        assert!(!done_rx.recv_timeout(Duration::from_secs(2)).unwrap());
        worker.join().unwrap();
        assert!(matches!(rx.recv().unwrap(), Ok(queue::Event::Pcm(pcm)) if pcm == [1., 2.]));
        assert!(rx.recv().is_err());
    }
}
