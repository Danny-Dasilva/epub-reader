//! Schedule real playback-clock samples near known word edges.
//!
//! This selects when to poll; it never predicts or advances the audio clock.

use std::time::{Duration, Instant};

const DEFAULT_MS: u64 = 33;
const MIN_MS: u64 = 8;

/// While paused, the clock only has to notice a resume from outside the app.
/// Play and seek inside it ask for a sample at once.
const IDLE_MS: u64 = 250;
const SETTLE: Duration = Duration::from_secs(1);

/// Slows the clock samples once playback has been paused for a moment.
#[derive(Default)]
pub struct IdlePoll { still: Option<(u64, Instant)> }

impl IdlePoll {
    pub fn delay_ms(&mut self, paused: bool, frame: u64, now: Instant, normal: u64) -> u64 {
        if !paused { self.still = None; return normal; }
        match self.still.filter(|(seen, _)| *seen == frame) {
            Some((_, since)) if now.saturating_duration_since(since) >= SETTLE => IDLE_MS,
            Some(_) => normal,
            None => { self.still = Some((frame, now)); normal }
        }
    }
}

/// How long to wait before reading the queue again, after a number of reads
/// that found nothing new.
pub fn queue_delay_ms(unchanged: u32, paused: bool) -> u64 {
    match (unchanged >= 8, paused) { (false, _) => 120, (true, false) => 240, (true, true) => 500 }
}

/// `words` must be sorted by start frame as required by timeline lookup.
/// A paused, unavailable, or zero clock retains the normal cadence.
pub fn delay_ms<T>(words: &[T], frame: u64, paused: bool, sample_rate: u32, speed_percent: u32,
    start: impl Fn(&T) -> u64, end: impl Fn(&T) -> u64) -> u64 {
    if paused || frame == 0 || words.is_empty() || sample_rate == 0 || speed_percent == 0 {
        return DEFAULT_MS;
    }
    // `frame` counts presented frames; the last confirmed frame is one
    // earlier. A word starting at N is first visible when the clock is N+1,
    // and a word ending at N remains visible through clock value N.
    let presented = frame - 1;
    let index = words.partition_point(|word| start(word) <= presented);
    let current_end = index.checked_sub(1).and_then(|i| words.get(i))
        .and_then(|word| end(word).checked_add(1)).filter(|&edge| edge > frame);
    let next_word = words.get(index);
    let next_start = next_word.and_then(|word| start(word).checked_add(1)).filter(|&edge| edge > frame);
    let next = match (current_end, next_start) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => return DEFAULT_MS,
    };
    // Frame values are u64, so multiply using u128 before clamping.
    let scaled_rate = u128::from(sample_rate) * u128::from(speed_percent);
    let to_ms = |frames| u128::from(frames) * 100_000 / scaled_rate;
    let default_ms = u128::from(DEFAULT_MS);
    let minimum_ms = u128::from(MIN_MS);
    // Watch brief words at higher playback speeds. Looking an extra interval
    // ahead leaves room for jumps between reported audio timestamps. In the
    // final refresh interval before a 25 ms word, sample at the minimum delay.
    let cap = next_word.zip(next_start)
        .filter(|&(_, edge)| speed_percent >= 150 && to_ms(edge - frame) <= 2 * default_ms)
        .map_or(default_ms, |(word, edge)| {
            let duration = to_ms(end(word).saturating_sub(start(word)));
            if duration <= 25 && to_ms(edge - frame) <= default_ms {
                minimum_ms
            } else {
                duration / 2
            }
        })
        .clamp(minimum_ms, default_ms);
    to_ms(next - frame).clamp(minimum_ms, cap) as u64
}

#[cfg(test)]
#[path = "timeline_sample.rs"]
mod timeline_sample;

#[cfg(test)]
mod tests {
    use super::{delay_ms, queue_delay_ms, IdlePoll};
    use std::time::{Duration, Instant};

    #[test]
    fn a_settled_pause_is_sampled_slowly_until_anything_changes() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut idle = IdlePoll::default();
        assert_eq!(idle.delay_ms(false, 100, at(0), 20), 20);
        assert_eq!(idle.delay_ms(true, 100, at(10), 33), 33);
        assert_eq!(idle.delay_ms(true, 120, at(500), 33), 33); // output still draining
        assert_eq!(idle.delay_ms(true, 120, at(1_400), 33), 33);
        assert_eq!(idle.delay_ms(true, 120, at(1_500), 33), 250);
        assert_eq!(idle.delay_ms(true, 90, at(1_600), 33), 33); // a seek
        assert_eq!(idle.delay_ms(false, 90, at(9_000), 8), 8);
        assert_eq!(idle.delay_ms(true, 90, at(9_010), 33), 33);
        assert_eq!((queue_delay_ms(7, true), queue_delay_ms(8, true), queue_delay_ms(8, false)), (120, 500, 240));
    }
    fn delay(words: &[(u64, u64)], frame: u64, paused: bool) -> u64 {
        delay_ms(words, frame, paused, 24_000, 100, |w| w.0, |w| w.1)
    }
    #[test]
    fn remains_default_for_unknown_or_paused_clock() {
        assert_eq!(delay(&[(0, 2400)], 0, false), 33);
        assert_eq!(delay(&[(0, 2400)], 2000, true), 33);
        assert_eq!(delay(&[], 10, false), 33);
        assert_eq!(delay(&[(10, 20)], 21, false), 33);
    }
    #[test]
    fn considers_word_end_and_next_start_without_predicting_a_frame() {
        let words = [(1000, 2000), (2240, 4000)];
        assert_eq!(delay(&words, 1500, false), 20); // 500 frames before end
        assert_eq!(delay(&words, 2000, false), 8); // current word's last confirmed frame
        assert_eq!(delay(&words, 2239, false), 8); // bounded minimum
        assert_eq!(delay(&words, 2240, false), 8); // next word is not yet presented
        assert_eq!(delay(&words, 2241, false), 33); // next word is active
    }
    #[test]
    fn samples_promptly_at_a_contiguous_word_boundary() {
        let words = [(0, 2_400), (2_400, 4_800)];
        let shown = |frame| super::timeline_sample::at_presented_frame(&words, frame, |word| word.0, |word| word.1).copied();
        assert_eq!(shown(2_400), Some(words[0]));
        assert_eq!(delay(&words, 2_400, false), 8);
        assert_eq!(shown(2_401), Some(words[1]));
        assert_eq!(delay(&words, 2_401, false), 33);
        // A last frame at the end of the addressable clock has no later
        // representable observation and must not wrap to zero.
        assert_eq!(delay(&[(0, u64::MAX)], u64::MAX, false), 33);
    }
    #[test]
    fn bounds_extreme_positions() {
        assert_eq!(delay(&[(0, u64::MAX)], 1, false), 33);
        assert_eq!(delay(&[(u64::MAX - 1, u64::MAX)], u64::MAX - 2, false), 8);
    }
    #[test]
    fn scales_edge_wait_for_playback_speed_and_sample_rate() {
        let words = [(1_000, 3_400)];
        let sample = |rate, speed| delay_ms(&words, 2_920, false, rate, speed, |w| w.0, |w| w.1);
        assert_eq!(sample(24_000, 100), 20);
        assert_eq!(sample(24_000, 200), 10);
        assert_eq!(sample(24_000, 50), 33);
        assert_eq!(sample(48_000, 100), 10);
        assert_eq!(sample(0, 100), 33);
        assert_eq!(sample(24_000, 0), 33);
    }

    #[test]
    fn approaches_a_brief_fast_word_before_one_clock_jump_can_skip_it() {
        // "the" has a 25 ms display interval at 2×. A lagging sample in
        // "for" can still report its start as over 43 ms away.
        let words = [(111_519, 113_919), (113_919, 115_119), (116_319, 132_519)];
        let sample = |frame, speed| delay_ms(&words, frame, false, 24_000, speed, |w| w.0, |w| w.1);
        assert_eq!(sample(111_818, 200), 12);
        assert_eq!(sample(113_500, 200), 8);
        assert_eq!(sample(111_818, 100), 33);
        assert_eq!(sample(100_000, 200), 33);
    }

    #[test]
    fn samples_brief_words_at_both_sides_of_a_clock_gap() {
        let first = [(144_037, 149_437), (150_637, 152_437)];
        let second = [(164_437, 169_837), (171_037, 172_237)];
        let sample = |words: &[(u64, u64)], frame, paused, speed| {
            delay_ms(words, frame, paused, 24_000, speed, |word| word.0, |word| word.1)
        };
        assert_eq!(sample(&first, 149_448, false, 200), 18);
        assert_eq!(sample(&second, 169_261, false, 200), 12);
        assert_eq!(sample(&second, 170_342, false, 200), 8);
        assert_eq!(sample(&first, 149_448, true, 200), 33);
        assert_eq!(sample(&first, 0, false, 200), 33);
    }

    #[test]
    fn samples_near_long_words_at_the_earlier_edge() {
        let words = [(171_037, 177_037)];
        let before = |frame, speed| delay_ms(&words, frame, false, 24_000, speed, |word| word.0, |word| word.1);
        assert_eq!(before(170_342, 200), 14);
        assert_eq!(before(169_500, 200), 32);
        assert_eq!(before(170_342, 100), 29);
    }
}
