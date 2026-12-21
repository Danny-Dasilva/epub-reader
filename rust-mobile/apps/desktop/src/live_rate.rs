//! Nonblocking playback-rate conversion with a source clock.
//! Rates use quarter frames, which exactly represent the reader's presets.

pub trait Source {
    /// Frames available before the currently enforced boundary.
    fn available(&self) -> usize;
    /// Return a frame without consuming it; `offset < available()`.
    fn peek(&self, offset: usize) -> f32;
    /// Consume exactly `frames <= available()` frames.
    fn consume(&mut self, frames: usize);
    /// Read and consume exactly the requested number of available frames.
    fn read(&mut self, output: &mut [f32]) {
        for (offset, frame) in output.iter_mut().enumerate() { *frame = self.peek(offset); }
        self.consume(output.len());
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rendered {
    /// Quarter-frame source position of the first output sample.
    pub source_start: u64,
    /// Source position immediately after the final output sample's advance.
    pub source_end: u64,
    pub output_frames: usize,
    pub step: u8,
}

pub struct LiveRate {
    consumed: u64,
    phase: u8,
    tempo: crate::tempo::Tempo,
}

fn step(percent: u32) -> Option<u8> {
    match percent { 50 => Some(2), 75 => Some(3), 100 => Some(4), 125 => Some(5), 150 => Some(6), 200 => Some(8), _ => None }
}

impl LiveRate {
    pub fn pitch_preserving(sample_rate: u32) -> Self {
        Self { tempo: crate::tempo::Tempo::new(sample_rate), consumed: 0, phase: 0 }
    }

    pub fn position(&self) -> Option<u64> {
        self.consumed.checked_mul(4)?.checked_add(u64::from(self.phase))
    }

    /// Initialize the whole output, including underflow and invalid-rate cases.
    /// `final_segment` promises that no more frames can arrive before the gate.
    pub fn render(&mut self, source: &mut impl Source, output: &mut [f32], percent: u32,
        final_segment: bool) -> Result<Rendered, &'static str> {
        output.fill(0.);
        let step = step(percent).ok_or("unsupported playback speed")?;
        let source_start = self.position().ok_or("source position overflow")?;
        let maximum_advance = u64::try_from(output.len()).ok().and_then(|frames| frames.checked_mul(u64::from(step)))
            .ok_or("source position overflow")?;
        source_start.checked_add(maximum_advance).ok_or("source position overflow")?;
        let (output_frames, consumed, phase) = self.tempo.render(source, output, step, self.phase, final_segment);
        self.consumed += consumed as u64;
        self.phase = phase;
        Ok(Rendered { source_start, source_end: self.position().ok_or("source position overflow")?, output_frames, step })
    }
}

impl Rendered {
    /// Nominal source position for the output frame being presented.
    pub fn source_at_output(&self, offset: usize) -> Option<u64> {
        if offset >= self.output_frames { return None; }
        let position = self.source_start.checked_add((offset as u64).checked_mul(u64::from(self.step))?)?;
        (position < self.source_end).then_some(position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Queue(VecDeque<f32>);
    impl Source for Queue {
        fn available(&self) -> usize { self.0.len() }
        fn peek(&self, offset: usize) -> f32 { self.0[offset] }
        fn consume(&mut self, n: usize) { self.0.drain(..n); }
    }
    fn queue(values: &[f32]) -> Queue { Queue(values.iter().copied().collect()) }
    fn tone(frame: usize) -> f32 { (frame as f32 * std::f32::consts::TAU * 440. / 24_000.).sin() * 0.2 }

    #[test]
    fn preserves_tone_pitch_at_all_presets() {
        for percent in crate::playback_speed::PRESETS {
            let mut source = queue(&(0..24_000).map(tone).collect::<Vec<_>>());
            let mut rate = LiveRate::pitch_preserving(24_000);
            let mut output = vec![0.; 48_000];
            let result = rate.render(&mut source, &mut output, percent, true).unwrap();
            assert_eq!(result.output_frames, (96_000 / usize::from(step(percent).unwrap())));
            assert_eq!(result.source_end, 96_000);
            let interior = &output[960..result.output_frames - 960];
            let crossings = interior.windows(2).filter(|pair| pair[0] <= 0. && pair[1] > 0.).count();
            let measured = crossings as f64 * 24_000. / interior.len() as f64;
            assert!((measured - 440.).abs() < 12., "{percent}% produced {measured} Hz");
        }
    }

    #[test]
    fn rates_preserve_source_position_across_live_changes() {
        let mut source = queue(&[0.25; 5_000]);
        let mut rate = LiveRate::pitch_preserving(24_000);
        let mut output = [0.; 256];
        let mut expected = 0;
        for percent in [100, 75, 200, 50, 100] {
            let result = rate.render(&mut source, &mut output, percent, false).unwrap();
            assert_eq!(result.output_frames, 256);
            assert_eq!(result.source_start, expected);
            assert_eq!(result.source_at_output(0), Some(expected));
            expected += 256 * u64::from(step(percent).unwrap());
            assert_eq!(result.source_end, expected);
            assert!(output.iter().all(|sample| *sample == 0.25));
        }
    }

    #[test]
    fn tone_keeps_pitch_after_a_live_switch() {
        let mut source = queue(&(0..48_000).map(tone).collect::<Vec<_>>());
        let mut output = vec![0.; 48_000];
        let mut rate = LiveRate::pitch_preserving(24_000);
        let before = rate.render(&mut source, &mut output[..7_421], 100, false).unwrap();
        let after = rate.render(&mut source, &mut output, 200, true).unwrap();
        assert_eq!(before.source_end, after.source_start);
        assert_eq!(after.source_end, 192_000);
        let interior = &output[960..after.output_frames - 960];
        let crossings = interior.windows(2).filter(|pair| pair[0] <= 0. && pair[1] > 0.).count();
        let measured = crossings as f64 * 24_000. / interior.len() as f64;
        assert!((measured - 440.).abs() < 12., "live rate produced {measured} Hz");
        assert!(interior.iter().all(|sample| sample.is_finite() && sample.abs() <= 0.201));
    }

    #[test]
    fn fragmented_input_gives_the_same_audio_and_keeps_the_tail() {
        let values: Vec<_> = (0..4_017).map(tone).collect();
        for percent in crate::playback_speed::PRESETS {
            let mut complete = queue(&values);
            let mut baseline = LiveRate::pitch_preserving(24_000);
            let mut expected = [0.; 8_034];
            let expected_frames = baseline.render(&mut complete, &mut expected, percent, true).unwrap().output_frames;
            let mut source = Queue::default();
            let mut rate = LiveRate::pitch_preserving(24_000);
            let mut actual = Vec::new();
            let chunks = values.chunks(73);
            let last = chunks.len() - 1;
            for (index, samples) in chunks.enumerate() {
                source.0.extend(samples);
                loop {
                    let mut output = [0.; 77];
                    let rendered = rate.render(&mut source, &mut output, percent, index == last).unwrap();
                    actual.extend_from_slice(&output[..rendered.output_frames]);
                    if rendered.output_frames < output.len() { break; }
                }
            }
            assert_eq!(actual, expected[..expected_frames], "{percent}%");
            assert_eq!(rate.position(), Some(values.len() as u64 * 4));
        }
    }

    #[test]
    fn final_fast_grain_preserves_the_last_source_sample() {
        let mut input = [0.25; 1_000];
        input[999] = 0.75;
        let mut source = queue(&input);
        let mut rate = LiveRate::pitch_preserving(24_000);
        let mut output = [0.; 750];
        let result = rate.render(&mut source, &mut output, 200, true).unwrap();
        assert_eq!((result.output_frames, result.source_end), (500, 4_000));
        assert_eq!(output[499], 0.75);
        assert_eq!(source.available(), 0);
    }

    #[test]
    fn invalid_speed_and_underflow_initialize_output_without_advancing() {
        let mut source = queue(&[1.]);
        let mut rate = LiveRate::pitch_preserving(24_000);
        let mut output = [5.; 4];
        assert!(rate.render(&mut source, &mut output, 99, false).is_err());
        assert_eq!(output, [0.; 4]);
        let result = rate.render(&mut source, &mut output, 200, false).unwrap();
        assert_eq!(result.output_frames, 0);
        assert_eq!(source.available(), 1);
        assert_eq!(rate.position(), Some(0));
    }

    #[test]
    fn position_overflow_is_rejected_before_consumption_or_output() {
        let mut source = queue(&[1., 2., 3.]);
        let mut rate = LiveRate { consumed: u64::MAX / 4 - 1, ..LiveRate::pitch_preserving(24_000) };
        let initial = rate.position();
        let mut output = [7.; 3];
        assert!(rate.render(&mut source, &mut output, 200, false).is_err());
        assert_eq!(output, [0.; 3]);
        assert_eq!(rate.position(), initial);
        assert_eq!(source.available(), 3);
    }
}
