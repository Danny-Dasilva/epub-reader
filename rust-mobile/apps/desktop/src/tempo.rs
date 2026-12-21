//! Bounded, allocation-free waveform-similarity overlap-add on the output thread.
use crate::live_rate::Source;

pub struct Tempo {
    grain: Box<[f32]>,
    tail: Box<[f32]>,
    input: Box<[f32]>,
    history: Box<[f32]>,
    history_next: usize,
    history_len: usize,
    hop: usize,
    cursor: usize,
    limit: usize,
    step: u8,
}

impl Tempo {
    pub fn new(rate: u32) -> Self {
        let window = (rate as usize / 25).clamp(8, 8_192);
        let hop = window * 3 / 5;
        let radius = (rate as usize / 125).clamp(1, hop / 2);
        Self {
            grain: vec![0.; window].into_boxed_slice(),
            tail: vec![0.; window - hop].into_boxed_slice(),
            input: vec![0.; window + 2 * radius].into_boxed_slice(),
            history: vec![0.; radius].into_boxed_slice(),
            history_next: 0, history_len: 0, hop, cursor: 0, limit: 0, step: 4,
        }
    }

    pub fn render(&mut self, source: &mut impl Source, output: &mut [f32], step: u8,
        mut phase: u8, final_segment: bool) -> (usize, usize, u8) {
        let mut written = 0;
        let mut consumed = 0;
        let available = source.available();
        if step == 4 && self.step == 4 && self.cursor == self.limit {
            let count = available.min(output.len());
            source.read(&mut output[..count]);
            self.remember(&output[count.saturating_sub(self.history.len())..count]);
            self.limit = 0;
            self.cursor = 0;
            if final_segment && count == available { self.reset(); phase = 0; }
            return (count, count, phase);
        }

        while written < output.len() {
            let available = source.available();
            if available == 0 { break; }
            if (step != self.step || self.cursor == self.limit) && !self.next_grain(source, available, step, phase, final_segment) {
                break;
            }
            let allowed = (available * 4 - usize::from(phase)).div_ceil(usize::from(step));
            let count = (output.len() - written).min(self.limit - self.cursor).min(allowed);
            output[written..written + count].copy_from_slice(&self.grain[self.cursor..self.cursor + count]);
            self.cursor += count;
            let advance = count * usize::from(step) + usize::from(phase);
            let used = (advance / 4).min(available);
            self.remember_source(source, used);
            source.consume(used);
            consumed += used;
            written += count;
            phase = (advance % 4) as u8;
        }
        if final_segment && source.available() == 0 {
            phase = 0;
            self.reset();
        }
        (written, consumed, phase)
    }

    fn next_grain(&mut self, source: &impl Source, available: usize, step: u8, phase: u8, final_segment: bool) -> bool {
        let radius = self.history.len();
        let quarter_frames = available * 4 - usize::from(phase);
        let frames_left = quarter_frames.div_ceil(usize::from(step));
        let count = frames_left.min(self.hop);
        let required = (self.hop * usize::from(step)).div_ceil(4) + 1;
        if !final_segment && available < required.max(self.grain.len() + radius) { return false; }

        let tail_count = if self.limit == 0 {
            0
        } else {
            let tail_count = self.tail.len().min(count).min(self.grain.len() - self.cursor);
            self.tail[..tail_count].copy_from_slice(&self.grain[self.cursor..self.cursor + tail_count]);
            tail_count
        };
        let history = &self.history;
        let history_len = self.history_len;
        let history_next = self.history_next;
        let peek = |offset: isize| {
            if offset >= 0 || history_len == 0 {
                source.peek((offset.max(0) as usize).min(available - 1))
            } else {
                let distance = offset.unsigned_abs().min(history_len);
                history[(history_next + radius - distance) % radius]
            }
        };
        let terminal = final_segment && frames_left <= self.hop;
        if terminal {
            // Pin the final grain to the actual end of this source segment.
            let start = available as isize - count as isize;
            for (index, sample) in self.grain.iter_mut().enumerate() { *sample = peek(start + index as isize); }
        } else {
            for (index, sample) in self.input.iter_mut().enumerate() { *sample = peek(index as isize - radius as isize); }
            let first = radius - history_len;
            let last = radius + radius.min(available - 1);
            let start = if tail_count > 0 && step != 4 {
                best_match(&self.input, &self.tail[..tail_count], first, last, radius)
            } else { radius };
            let window = self.grain.len();
            self.grain.copy_from_slice(&self.input[start..start + window]);
        }
        let fade_frames = tail_count + usize::from(!terminal);
        for (index, (&old, next)) in self.tail.iter().zip(&mut self.grain).take(tail_count).enumerate() {
            let mix = (index + 1) as f32 / fade_frames as f32;
            *next = old + (*next - old) * mix;
        }
        self.cursor = 0;
        self.limit = count;
        self.step = step;
        true
    }

    fn push(&mut self, sample: f32) {
        self.history[self.history_next] = sample;
        self.history_next = (self.history_next + 1) % self.history.len();
        self.history_len = (self.history_len + 1).min(self.history.len());
    }

    fn remember(&mut self, samples: &[f32]) {
        for &sample in samples { self.push(sample); }
    }

    fn remember_source(&mut self, source: &impl Source, count: usize) {
        for index in count.saturating_sub(self.history.len())..count { self.push(source.peek(index)); }
    }

    fn reset(&mut self) {
        self.cursor = 0;
        self.limit = 0;
        self.history_len = 0;
        self.step = 4;
    }
}

fn best_match(input: &[f32], tail: &[f32], first: usize, last: usize, centre: usize) -> usize {
    let energy = tail.iter().step_by(4).map(|sample| sample * sample).sum::<f32>();
    if energy < 1e-8 { return centre; }
    let mut best = (centre, f32::NEG_INFINITY);
    let consider = |position, best: &mut (usize, f32)| {
        let window = &input[position..position + tail.len()];
        let (dot, energy) = window.iter().zip(tail).step_by(4).fold((0., 0.), |(dot, energy), (&a, &b)| {
            (dot + a * b, energy + a * a)
        });
        if energy < 1e-8 { return; }
        let score = dot / energy.sqrt();
        if score > best.1 + 1e-7 || (score - best.1).abs() <= 1e-7 && position.abs_diff(centre) < best.0.abs_diff(centre) {
            *best = (position, score);
        }
    };
    consider(centre, &mut best);
    for position in (first..=last).step_by(6) { consider(position, &mut best); }
    let coarse = best.0;
    for position in first.max(coarse.saturating_sub(5))..=last.min(coarse + 5) {
        consider(position, &mut best);
    }
    best.0
}
