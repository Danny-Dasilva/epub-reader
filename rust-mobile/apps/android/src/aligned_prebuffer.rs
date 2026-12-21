//! Bounded decision logic for the experimental aligned Phonon prebuffer.
//!
//! The caller owns and later replays the original FIFO events. This gate only
//! decides when to stop collecting them; it never changes metadata or PCM.

pub const MAX_CHUNKS: usize = 8;
pub const MAX_CHUNK_FRAMES: usize = 12_000;
pub const TARGET_SENTENCES: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason { Target, Capacity, Unaligned, Invalid, Timeout, Closed, Cancelled, Error }

#[derive(Default)]
pub struct Gate {
    remaining: usize,
    chunks: usize,
    frames: usize,
    complete: usize,
}

impl Gate {
    pub fn begin(&mut self, frames: usize, aligned: bool) -> Option<Reason> {
        if self.remaining != 0 || frames == 0 { return Some(Reason::Invalid); }
        if !aligned { return Some(Reason::Unaligned); }
        self.remaining = frames;
        None
    }

    pub fn pcm(&mut self, frames: usize) -> Option<Reason> {
        if frames == 0 || frames > MAX_CHUNK_FRAMES || frames > self.remaining {
            return Some(Reason::Invalid);
        }
        self.remaining -= frames;
        self.frames += frames;
        self.chunks += 1;
        if self.remaining == 0 {
            self.complete += 1;
            if self.complete >= TARGET_SENTENCES { return Some(Reason::Target); }
        }
        (self.chunks >= MAX_CHUNKS).then_some(Reason::Capacity)
    }

    pub fn frames(&self) -> usize { self.frames }
    pub fn complete(&self) -> usize { self.complete }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_aligned_sentences_are_collected_in_order() {
        let mut gate = Gate::default();
        assert_eq!(gate.begin(15_000, true), None);
        assert_eq!(gate.pcm(12_000), None);
        assert_eq!(gate.pcm(3_000), None);
        assert_eq!(gate.begin(4_000, true), None);
        assert_eq!(gate.pcm(4_000), Some(Reason::Target));
        assert_eq!((gate.frames(), gate.complete()), (19_000, 2));
    }

    #[test]
    fn capacity_stops_a_long_sentence_without_discarding_it() {
        let mut gate = Gate::default();
        assert_eq!(gate.begin(120_000, true), None);
        for _ in 0..7 { assert_eq!(gate.pcm(12_000), None); }
        assert_eq!(gate.pcm(12_000), Some(Reason::Capacity));
        assert_eq!((gate.frames(), gate.complete()), (96_000, 0));
    }

    #[test]
    fn missing_alignment_falls_back_without_waiting() {
        let mut gate = Gate::default();
        assert_eq!(gate.begin(10, false), Some(Reason::Unaligned));
        assert_eq!(gate.frames(), 0);
    }

    #[test]
    fn malformed_order_or_chunk_never_expands_the_bound() {
        let mut gate = Gate::default();
        assert_eq!(gate.pcm(1), Some(Reason::Invalid));
        assert_eq!(gate.begin(0, true), Some(Reason::Invalid));
        assert_eq!(gate.begin(10, true), None);
        assert_eq!(gate.begin(20, true), Some(Reason::Invalid));
        assert_eq!(gate.pcm(11), Some(Reason::Invalid));
        assert_eq!(gate.pcm(MAX_CHUNK_FRAMES + 1), Some(Reason::Invalid));
        assert_eq!(gate.frames(), 0);
    }
}
