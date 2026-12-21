//! Nonblocking reservation for a future chapter-end output boundary.
//!
//! The cursor counts samples already handed to the device, not samples merely
//! synthesized or buffered. A boundary behind that cursor cannot be promised.
//! The callback returns silence on contention instead of waiting for a control
//! thread. This primitive does not determine when the device has presented the
//! boundary; a caller must do that before reporting playback paused.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use reader_audio::Consumer;

const NO_BOUNDARY: u64 = u64::MAX;

#[derive(Debug, PartialEq, Eq)]
pub enum ArmError { Busy, TooLate, InvalidBoundary }

pub struct ChapterOutputGate {
    busy: AtomicBool,
    cursor: AtomicU64,
    boundary: AtomicU64,
    sealed_input: AtomicU64,
    // A resampler can mix a lookahead frame before consuming it. A later
    // chapter gate must reject any boundary that would cut through that mix.
    exposed: AtomicU64,
}

struct Reservation<'a>(&'a AtomicBool);
impl Drop for Reservation<'_> {
    fn drop(&mut self) { self.0.store(false, Ordering::Release); }
}

impl Default for ChapterOutputGate {
    fn default() -> Self {
        Self { busy: AtomicBool::new(false), cursor: AtomicU64::new(0), boundary: AtomicU64::new(NO_BOUNDARY),
            sealed_input: AtomicU64::new(0), exposed: AtomicU64::new(0) }
    }
}

impl ChapterOutputGate {
    fn reserve(&self) -> Option<Reservation<'_>> {
        self.busy.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok().map(|_| Reservation(&self.busy))
    }

    /// An in-flight callback and an edit are serialized without blocking the
    /// callback. Busy edits must be retried by the non-real-time caller.
    pub fn try_arm(&self, boundary: u64) -> Result<(), ArmError> {
        if boundary == NO_BOUNDARY { return Err(ArmError::InvalidBoundary); }
        let _reservation = self.reserve().ok_or(ArmError::Busy)?;
        if self.exposed.load(Ordering::Relaxed) > boundary { return Err(ArmError::TooLate); }
        self.boundary.store(boundary, Ordering::Relaxed);
        Ok(())
    }

    pub fn try_disarm(&self) -> Result<(), ArmError> {
        let _reservation = self.reserve().ok_or(ArmError::Busy)?;
        self.boundary.store(NO_BOUNDARY, Ordering::Relaxed);
        Ok(())
    }

    /// Consume no PCM past the boundary, padding the rest with silence.
    /// Returns None on contention; even then the output is fully initialized.
    #[cfg(test)]
    pub fn try_render(&self, consumer: &mut Consumer, output: &mut [f32]) -> Option<(u64, usize)> {
        let Some(_reservation) = self.reserve() else { output.fill(0.); return None; };
        let start = self.cursor.load(Ordering::Relaxed);
        let end = self.boundary.load(Ordering::Relaxed);
        let allowed = end.saturating_sub(start).min(output.len() as u64) as usize;
        let count = consumer.render(&mut output[..allowed]);
        output[allowed..].fill(0.);
        let end = start.saturating_add(count as u64);
        self.cursor.store(end, Ordering::Relaxed);
        self.exposed.fetch_max(end, Ordering::Relaxed);
        Some((start, count))
    }

    /// Publish the end of a sentence after all of its PCM reaches the ring.
    pub fn seal_input(&self, end: u64) {
        self.sealed_input.fetch_max(end, Ordering::Release);
    }

    /// Gate source-frame reads and rate conversion atomically.
    pub fn try_render_live(&self, consumer: &mut Consumer, converter: &mut crate::live_rate::LiveRate,
        output: &mut [f32], percent: u32, input_finished: bool)
        -> Result<Option<crate::live_rate::Rendered>, &'static str> {
        use crate::live_rate::Source;
        let Some(_reservation) = self.reserve() else { output.fill(0.); return Ok(None); };
        let start = self.cursor.load(Ordering::Relaxed);
        if converter.position().map(|q| q / 4) != Some(start) {
            output.fill(0.);
            return Err("rate converter and gate positions differ");
        }
        let boundary = self.boundary.load(Ordering::Relaxed);
        let chapter_limit = boundary.saturating_sub(start).min(usize::MAX as u64) as usize;
        let sealed = self.sealed_input.load(Ordering::Acquire);
        let available = consumer.available();
        // Finish the short tempo tail when there is no source after a sealed
        // sentence. Bound the render even if another sentence arrives mid-call.
        let sealed_tail = available > 0 && sealed.checked_sub(start) == Some(available as u64);
        let limit = if sealed_tail { chapter_limit.min(available) } else { chapter_limit };
        let complete = (boundary != NO_BOUNDARY && available >= chapter_limit) || input_finished || sealed_tail;
        struct Gated<'a> { consumer: &'a mut Consumer, remaining: usize, cursor: u64, exposed: std::cell::Cell<u64> }
        impl Source for Gated<'_> {
            fn available(&self) -> usize { self.consumer.available().min(self.remaining) }
            fn peek(&self, offset: usize) -> f32 {
                self.exposed.set(self.exposed.get().max(self.cursor.saturating_add(offset as u64).saturating_add(1)));
                self.consumer.peek(offset).expect("single-consumer queue preserves available frames")
            }
            fn consume(&mut self, frames: usize) {
                assert!(frames <= self.available());
                assert_eq!(self.consumer.discard(frames), frames);
                self.remaining -= frames;
                self.cursor += frames as u64;
            }
            fn read(&mut self, output: &mut [f32]) {
                let frames = output.len();
                assert!(frames <= self.available());
                assert_eq!(self.consumer.render(output), frames);
                self.remaining -= frames;
                self.cursor += frames as u64;
                self.exposed.set(self.exposed.get().max(self.cursor));
            }
        }
        let mut source = Gated { consumer, remaining: limit, cursor: start, exposed: std::cell::Cell::new(start) };
        let rendered = converter.render(&mut source, output, percent, complete)?;
        self.cursor.store(source.cursor, Ordering::Relaxed);
        self.exposed.fetch_max(source.exposed.get().max(source.cursor), Ordering::Relaxed);
        Ok(Some(rendered))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reader_audio::pcm_ring;

    #[test]
    fn tempo_drains_a_sealed_tail_without_waiting_for_the_next_sentence() {
        let (mut producer, mut consumer) = pcm_ring(8);
        let gate = ChapterOutputGate::default();
        let mut rate = crate::live_rate::LiveRate::pitch_preserving(24_000);
        let mut output = [0.; 8];
        assert_eq!(producer.push(&[1., 2., 3., 4.]), 4);
        let partial = gate.try_render_live(&mut consumer, &mut rate, &mut output, 200, false).unwrap().unwrap();
        assert_eq!((partial.output_frames, partial.source_end), (0, 0));
        gate.seal_input(4);
        let finished = gate.try_render_live(&mut consumer, &mut rate, &mut output, 200, false).unwrap().unwrap();
        assert_eq!((finished.output_frames, finished.source_end, output[1]), (2, 16, 4.));
        assert_eq!(producer.push(&[5., 6., 7., 8.]), 4);
        gate.seal_input(8);
        assert_eq!(producer.push(&[9., 10.]), 2);
        let more_queued = gate.try_render_live(&mut consumer, &mut rate, &mut output, 200, false).unwrap().unwrap();
        assert_eq!((more_queued.output_frames, more_queued.source_start, more_queued.source_end), (0, 16, 16));
        let drained = gate.try_render_live(&mut consumer, &mut rate, &mut output, 200, true).unwrap().unwrap();
        assert_eq!((drained.output_frames, drained.source_start, drained.source_end, output[2]), (3, 16, 40, 10.));
    }

    #[test]
    fn unarmed_output_keeps_content_cursor_across_underruns() {
        let (mut producer, mut consumer) = pcm_ring(8);
        let gate = ChapterOutputGate::default();
        let mut out = [9.; 4];
        producer.push(&[1., 2.]);
        assert_eq!(gate.try_render(&mut consumer, &mut out), Some((0, 2)));
        assert_eq!(out, [1., 2., 0., 0.]);
        assert_eq!(gate.try_render(&mut consumer, &mut out), Some((2, 0)));
        producer.push(&[3., 4., 5.]);
        assert_eq!(gate.try_render(&mut consumer, &mut out), Some((2, 3)));
        assert_eq!(out, [3., 4., 5., 0.]);
    }

    #[test]
    fn boundary_holds_buffered_next_chapter_until_disarmed() {
        let (mut producer, mut consumer) = pcm_ring(8);
        assert_eq!(producer.push(&[1., 2., 3., 4., 5., 6.]), 6);
        let gate = ChapterOutputGate::default();
        gate.try_arm(3).unwrap();
        let mut out = [9.; 5];
        assert_eq!(gate.try_render(&mut consumer, &mut out), Some((0, 3)));
        assert_eq!(out, [1., 2., 3., 0., 0.]);
        assert_eq!(gate.try_render(&mut consumer, &mut out), Some((3, 0)));
        assert_eq!(out, [0.; 5]);
        gate.try_disarm().unwrap();
        assert_eq!(gate.try_render(&mut consumer, &mut out), Some((3, 3)));
        assert_eq!(out, [4., 5., 6., 0., 0.]);
    }

    #[test]
    fn late_arm_fails_and_content_is_not_lost() {
        let (mut producer, mut consumer) = pcm_ring(8);
        producer.push(&[1., 2., 3., 4.]);
        let gate = ChapterOutputGate::default();
        let mut out = [0.; 3];
        assert_eq!(gate.try_render(&mut consumer, &mut out), Some((0, 3)));
        assert_eq!(gate.try_arm(2), Err(ArmError::TooLate));
        assert_eq!(gate.try_render(&mut consumer, &mut out), Some((3, 1)));
        assert_eq!(out, [4., 0., 0.]);
    }

    #[test]
    fn contention_never_blocks_callback_or_consumes_content() {
        let (mut producer, mut consumer) = pcm_ring(8);
        producer.push(&[1., 2.]);
        let gate = ChapterOutputGate::default();
        let reservation = gate.reserve().unwrap();
        let mut out = [7.; 2];
        assert_eq!(gate.try_render(&mut consumer, &mut out), None);
        assert_eq!(out, [0., 0.]);
        assert_eq!(gate.try_arm(1), Err(ArmError::Busy));
        drop(reservation);
        gate.try_arm(1).unwrap();
        assert_eq!(gate.try_render(&mut consumer, &mut out), Some((0, 1)));
        assert_eq!(out, [1., 0.]);
    }

    #[test]
    fn racing_arm_cannot_claim_a_boundary_already_handed_to_output() {
        use std::sync::{Arc, Barrier};
        for _ in 0..200 {
            let (mut producer, mut consumer) = pcm_ring(8);
            producer.push(&[1., 2., 3., 4.]);
            let gate = Arc::new(ChapterOutputGate::default());
            let ready = Arc::new(Barrier::new(2));
            let callback_gate = gate.clone();
            let callback_ready = ready.clone();
            let callback = std::thread::spawn(move || {
                let mut out = [0.; 4];
                callback_ready.wait();
                (callback_gate.try_render(&mut consumer, &mut out), out)
            });
            ready.wait();
            let armed = loop {
                match gate.try_arm(2) {
                    Err(ArmError::Busy) => std::thread::yield_now(),
                    result => break result,
                }
            };
            let (rendered, out) = callback.join().unwrap();
            if armed == Ok(()) {
                assert!(rendered.is_none_or(|(_, count)| count <= 2));
                assert_eq!(&out[2..], &[0., 0.]);
            } else {
                assert_eq!(armed, Err(ArmError::TooLate));
                assert_eq!(rendered, Some((0, 4)));
            }
        }
    }

    #[test]
    fn live_rate_uses_real_ring_and_never_reads_across_an_armed_chapter() {
        for percent in [50, 75, 100, 125, 150, 200] {
            let (mut producer, mut consumer) = pcm_ring(8);
            assert_eq!(producer.push(&[1., 2., 3., 10., 20., 30.]), 6);
            let gate = ChapterOutputGate::default();
            let mut rate = crate::live_rate::LiveRate::pitch_preserving(24_000);
            gate.try_arm(3).unwrap();
            let mut output = [9.; 16];
            let first = gate.try_render_live(&mut consumer, &mut rate, &mut output, percent, false).unwrap().unwrap();
            assert_eq!(first.source_end, 12, "{percent}");
            assert!(output[..first.output_frames].iter().all(|&sample| (1. ..=3.).contains(&sample)));
            assert!(output[first.output_frames..].iter().all(|&sample| sample == 0.));
            assert_eq!(consumer.available(), 3);
            let blocked = gate.try_render_live(&mut consumer, &mut rate, &mut output, percent, false).unwrap().unwrap();
            assert_eq!(blocked.output_frames, 0);
            assert_eq!(consumer.peek(0), Some(10.));
            gate.try_disarm().unwrap();
            let next = gate.try_render_live(&mut consumer, &mut rate, &mut output, 100, true).unwrap().unwrap();
            assert_eq!(next.source_start, 12);
            assert_eq!(&output[..3], &[10., 20., 30.]);
        }
    }

    #[test]
    fn tempo_reads_stop_at_the_chapter_and_drop_history_on_resume() {
        let (mut producer, mut consumer) = pcm_ring(128);
        assert_eq!(producer.push(&[0.25; 33]), 33);
        assert_eq!(producer.push(&[-0.5; 48]), 48);
        let gate = ChapterOutputGate::default();
        gate.try_arm(33).unwrap();
        let mut rate = crate::live_rate::LiveRate::pitch_preserving(24_000);
        let mut output = [9.; 100];
        let chapter = gate.try_render_live(&mut consumer, &mut rate, &mut output, 200, false).unwrap().unwrap();
        assert_eq!((chapter.source_end, chapter.output_frames), (132, 17));
        assert!(output[..17].iter().all(|&value| (value - 0.25).abs() < 1e-5));
        assert!(output[17..].iter().all(|&value| value == 0.));
        gate.try_disarm().unwrap();
        let next = gate.try_render_live(&mut consumer, &mut rate, &mut output, 75, true).unwrap().unwrap();
        assert_eq!((next.source_start, next.source_end), (132, 324));
        assert!(output[..next.output_frames].iter().all(|&value| (value + 0.5).abs() < 1e-5));
    }

    #[test]
    fn tempo_lookahead_rejects_a_late_gate_even_before_consumption() {
        let (mut producer, mut consumer) = pcm_ring(32);
        producer.push(&[1.; 32]);
        let gate = ChapterOutputGate::default();
        let mut rate = crate::live_rate::LiveRate::pitch_preserving(400);
        let mut output = [0.; 2];
        let result = gate.try_render_live(&mut consumer, &mut rate, &mut output, 75, false).unwrap().unwrap();
        assert_eq!(result.source_end, 6); // 1.5 source frames consumed
        assert_eq!(output, [1., 1.]);
        let exposed = gate.exposed.load(Ordering::Relaxed);
        assert!(exposed > 2);
        assert_eq!(gate.try_arm(1), Err(ArmError::TooLate));
        gate.try_arm(exposed).unwrap();
        let mut tail = [0.; 64];
        let rendered = gate.try_render_live(&mut consumer, &mut rate, &mut tail, 75, false).unwrap().unwrap();
        assert_eq!(rendered.source_end, exposed * 4);
        assert_eq!(consumer.available(), 32 - exposed as usize);
    }

    #[test]
    fn live_gate_contention_and_mismatched_epoch_never_consume_audio() {
        let (mut producer, mut consumer) = pcm_ring(8);
        producer.push(&[1., 2., 3.]);
        let gate = ChapterOutputGate::default();
        let mut rate = crate::live_rate::LiveRate::pitch_preserving(24_000);
        let mut output = [7.; 2];
        let reservation = gate.reserve().unwrap();
        assert_eq!(gate.try_render_live(&mut consumer, &mut rate, &mut output, 100, false), Ok(None));
        assert_eq!(output, [0., 0.]);
        drop(reservation);
        gate.try_render(&mut consumer, &mut output).unwrap();
        assert!(gate.try_render_live(&mut consumer, &mut rate, &mut output, 100, false).is_err());
        assert_eq!(output, [0., 0.]);
        assert_eq!(consumer.peek(0), Some(3.));
    }

    #[test]
    fn racing_live_tempo_never_arms_behind_exposed_audio() {
        use std::sync::{Arc, Barrier};
        for _ in 0..200 {
            let (mut producer, mut consumer) = pcm_ring(16);
            producer.push(&[1., 2., 100., 100., 100., 100., 100., 100., 100., 100.]);
            let gate = Arc::new(ChapterOutputGate::default());
            let ready = Arc::new(Barrier::new(2));
            let callback_gate = gate.clone();
            let callback_ready = ready.clone();
            let callback = std::thread::spawn(move || {
                let mut rate = crate::live_rate::LiveRate::pitch_preserving(50);
                let mut output = [0.; 4];
                callback_ready.wait();
                let result = callback_gate.try_render_live(&mut consumer, &mut rate, &mut output, 75, false);
                (result, output)
            });
            ready.wait();
            let armed = loop {
                match gate.try_arm(2) {
                    Err(ArmError::Busy) => std::thread::yield_now(),
                    result => break result,
                }
            };
            let (rendered, output) = callback.join().unwrap();
            if armed == Ok(()) {
                assert!(rendered.is_ok());
                assert!(output.iter().all(|&sample| (0. ..=2.).contains(&sample)), "{output:?}");
            } else {
                assert_eq!(armed, Err(ArmError::TooLate));
            }
        }
    }
}
