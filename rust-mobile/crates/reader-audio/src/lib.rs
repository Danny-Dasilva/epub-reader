//! Audio timeline primitives shared by the Android player and benchmark tools.
//!
//! The producer performs synthesis and resampling before submitting samples;
//! the callback only consumes already prepared PCM from a bounded SPSC ring.

use std::sync::{
    atomic::{AtomicU32, AtomicUsize, Ordering},
    Arc,
};

pub mod active_sleep;
pub mod alignment;
pub mod ctc_preprocess;
pub mod sentence_pause;
pub mod sleep;
pub mod terminal_highlight;
pub mod volume_slider;

struct Ring {
    samples: Box<[AtomicU32]>,
    capacity: usize,
    read: AtomicUsize,
    write: AtomicUsize,
}

/// Single producer. Do not create a second producer for the same ring.
pub struct Producer(Arc<Ring>);
/// Single consumer. Safe to use on an audio callback thread.
pub struct Consumer(Arc<Ring>);

/// Create a bounded single-producer/single-consumer PCM ring.
pub fn pcm_ring(capacity: usize) -> (Producer, Consumer) {
    // A power-of-two capacity keeps slot indices consistent even when the
    // monotonically increasing cursors wrap at usize::MAX.
    assert!(capacity.is_power_of_two() && capacity < usize::MAX / 2);
    let ring = Arc::new(Ring {
        samples: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
        capacity,
        read: AtomicUsize::new(0),
        write: AtomicUsize::new(0),
    });
    (Producer(ring.clone()), Consumer(ring))
}

impl Producer {
    /// Push as much of `pcm` as fits; the caller retains and retries the rest.
    pub fn push(&mut self, pcm: &[f32]) -> usize {
        let ring = &self.0;
        let write = ring.write.load(Ordering::Relaxed);
        let read = ring.read.load(Ordering::Acquire);
        let count = pcm.len().min(ring.capacity - write.wrapping_sub(read));
        for (offset, sample) in pcm[..count].iter().enumerate() {
            ring.samples[write.wrapping_add(offset) % ring.capacity]
                .store(sample.to_bits(), Ordering::Relaxed);
        }
        ring.write
            .store(write.wrapping_add(count), Ordering::Release);
        count
    }
}

impl Consumer {
    /// Frames published by the producer and not yet consumed. The single
    /// consumer may safely peek before committing a read; the producer cannot
    /// overwrite those frames until the consumer advances the read cursor.
    pub fn available(&self) -> usize {
        let read = self.0.read.load(Ordering::Relaxed);
        let write = self.0.write.load(Ordering::Acquire);
        write.wrapping_sub(read)
    }

    /// Read an available frame without advancing the cursor.
    pub fn peek(&self, offset: usize) -> Option<f32> {
        let read = self.0.read.load(Ordering::Relaxed);
        let write = self.0.write.load(Ordering::Acquire);
        if offset >= write.wrapping_sub(read) { return None; }
        Some(f32::from_bits(self.0.samples[read.wrapping_add(offset) % self.0.capacity].load(Ordering::Relaxed)))
    }

    /// Commit up to `requested` available frames and return the number used.
    pub fn discard(&mut self, requested: usize) -> usize {
        let read = self.0.read.load(Ordering::Relaxed);
        let write = self.0.write.load(Ordering::Acquire);
        let count = requested.min(write.wrapping_sub(read));
        self.0.read.store(read.wrapping_add(count), Ordering::Release);
        count
    }

    /// Fill `output`, padding an underrun with silence. Returns actual frames read.
    /// No allocation, blocking, locks, inference, or JNI occurs here.
    pub fn render(&mut self, output: &mut [f32]) -> usize {
        let ring = &self.0;
        let read = ring.read.load(Ordering::Relaxed);
        let write = ring.write.load(Ordering::Acquire);
        let count = output.len().min(write.wrapping_sub(read));
        for (offset, sample) in output[..count].iter_mut().enumerate() {
            *sample = f32::from_bits(
                ring.samples[read.wrapping_add(offset) % ring.capacity].load(Ordering::Relaxed),
            );
        }
        output[count..].fill(0.0);
        ring.read.store(read.wrapping_add(count), Ordering::Release);
        count
    }
}

/// A word's half-open interval in the final, post-resampling output timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordRange {
    pub sentence_id: String,
    /// UTF-8 byte offsets in the original displayed sentence.
    pub text_start: usize,
    pub text_end: usize,
    pub start_frame: u64,
    pub end_frame: u64,
}

/// Validated word intervals, ordered by presentation frame.
#[derive(Default, Debug)]
pub struct WordTimeline {
    words: Vec<WordRange>,
}

impl WordTimeline {
    pub fn push(&mut self, word: WordRange) -> Result<(), &'static str> {
        if word.text_start >= word.text_end || word.start_frame >= word.end_frame {
            return Err("empty or inverted word range");
        }
        if self
            .words
            .last()
            .is_some_and(|last| last.end_frame > word.start_frame)
        {
            return Err("overlapping or unordered word interval");
        }
        self.words.push(word);
        Ok(())
    }

    /// Gaps are silent: never falsely highlight an adjacent word.
    pub fn at_frame(&self, frame: u64) -> Option<&WordRange> {
        let i = self.words.partition_point(|word| word.start_frame <= frame);
        i.checked_sub(1)
            .and_then(|n| self.words.get(n))
            .filter(|word| frame < word.end_frame)
    }
}

/// Estimate the presented frame from a platform timestamp and display time.
/// The caller must refresh this anchor after route changes, seeks and pauses.
pub fn presented_frame(
    anchor_frame: u64,
    anchor_ns: u64,
    display_ns: u64,
    sample_rate: u32,
) -> u64 {
    let elapsed = display_ns.saturating_sub(anchor_ns) as u128;
    let frames = elapsed * sample_rate as u128 / 1_000_000_000;
    anchor_frame.saturating_add(frames.min(u64::MAX as u128) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_without_losing_samples_and_silences_underrun() {
        let (mut p, mut c) = pcm_ring(4);
        assert_eq!(p.push(&[1., 2., 3., 4., 5.]), 4);
        let mut out = [0.; 2];
        assert_eq!(c.render(&mut out), 2);
        assert_eq!(out, [1., 2.]);
        assert_eq!(p.push(&[5., 6.]), 2);
        let mut out = [9.; 5];
        assert_eq!(c.render(&mut out), 4);
        assert_eq!(out, [3., 4., 5., 6., 0.]);
    }
    #[test]
    fn peeking_preserves_frames_until_committed_across_wrap() {
        let (mut producer, mut consumer) = pcm_ring(4);
        assert_eq!(producer.push(&[1., 2., 3., 4.]), 4);
        assert_eq!(consumer.available(), 4);
        assert_eq!(consumer.peek(0), Some(1.));
        assert_eq!(consumer.peek(3), Some(4.));
        assert_eq!(consumer.peek(4), None);
        assert_eq!(producer.push(&[5.]), 0);
        assert_eq!(consumer.discard(2), 2);
        assert_eq!(producer.push(&[5., 6.]), 2);
        assert_eq!((0..4).map(|i| consumer.peek(i)).collect::<Vec<_>>(), vec![Some(3.), Some(4.), Some(5.), Some(6.)]);
        assert_eq!(consumer.discard(9), 4);
        assert_eq!(consumer.available(), 0);
    }
    #[test]
    fn producer_cannot_overwrite_a_peeked_uncommitted_frame() {
        let (mut producer, mut consumer) = pcm_ring(16);
        let worker = std::thread::spawn(move || {
            for index in 0..10_000 {
                while producer.push(&[index as f32]) == 0 { std::thread::yield_now(); }
            }
        });
        for expected in 0..10_000 {
            loop {
                if let Some(sample) = consumer.peek(0) {
                    assert_eq!(sample, expected as f32);
                    std::thread::yield_now();
                    assert_eq!(consumer.peek(0), Some(sample));
                    assert_eq!(consumer.discard(1), 1);
                    break;
                }
                std::thread::yield_now();
            }
        }
        worker.join().unwrap();
        assert_eq!(consumer.available(), 0);
    }

    #[test]
    fn cursor_integer_overflow_preserves_ring_order() {
        let (mut producer, mut consumer) = pcm_ring(4);
        producer.0.read.store(usize::MAX - 1, Ordering::Relaxed);
        producer.0.write.store(usize::MAX - 1, Ordering::Relaxed);
        assert_eq!(producer.push(&[1., 2., 3., 4.]), 4);
        let mut output = [0.; 4];
        assert_eq!(consumer.render(&mut output), 4);
        assert_eq!(output, [1., 2., 3., 4.]);
    }

    #[test]
    fn producer_and_consumer_preserve_order_across_threads() {
        let (mut producer, mut consumer) = pcm_ring(128);
        let thread = std::thread::spawn(move || {
            for value in 0..20_000 {
                while producer.push(&[value as f32]) == 0 {
                    std::thread::yield_now();
                }
            }
        });
        for expected in 0..20_000 {
            let mut sample = [0.];
            while consumer.render(&mut sample) == 0 {
                std::thread::yield_now();
            }
            assert_eq!(sample[0], expected as f32);
        }
        thread.join().unwrap();
    }

    #[test]
    fn timeline_has_exact_boundaries_and_rejects_overlap() {
        let mut t = WordTimeline::default();
        let word = |start_frame, end_frame| WordRange {
            sentence_id: "s".into(),
            text_start: 0,
            text_end: 1,
            start_frame,
            end_frame,
        };
        t.push(word(10, 20)).unwrap();
        assert!(t.push(word(19, 25)).is_err());
        t.push(word(25, 30)).unwrap();
        assert!(t.at_frame(9).is_none());
        assert_eq!(t.at_frame(10).unwrap().start_frame, 10);
        assert!(t.at_frame(20).is_none());
        assert_eq!(t.at_frame(25).unwrap().start_frame, 25);
        assert!(t.at_frame(30).is_none());
    }

    #[test]
    fn extrapolates_from_monotonic_clock_without_underflow() {
        assert_eq!(
            presented_frame(100, 1_000_000_000, 1_500_000_000, 48_000),
            24_100
        );
        assert_eq!(presented_frame(100, 2, 1, 48_000), 100);
    }
}
