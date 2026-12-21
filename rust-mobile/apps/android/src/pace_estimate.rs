//! Estimate remaining listening time from complete sentences and partial audio.
//! Only complete sentences contribute to the average narration pace.
use std::collections::{btree_map::Entry, BTreeMap, VecDeque};
use std::ops::{Bound, Range};

const DEFAULT_MS: u64 = 5_000;
const MAX_SAMPLES: usize = 50;
const ESTIMATED_SENTENCE_PAUSE_MS: u128 = 850;
const ESTIMATED_MS_PER_TEXT_BYTE: u64 = 55;

/// Duration metadata only. A location can have multiple cached pronunciations,
/// so conflicting variants are left out of the estimate.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct CachedDurations(BTreeMap<(usize, usize), SentenceDuration>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SentenceDuration {
    Complete(u64),
    Minimum { ms: u64, cache_limit: bool },
    Conflicting,
}

fn source_ms(frames: u64, rate: u32) -> Option<u64> {
    if frames == 0 || rate == 0 { return None; }
    Some((frames as u128 * 1000 / rate as u128).min(u64::MAX as u128) as u64)
}

impl CachedDurations {
    pub fn record(&mut self, location: (usize, usize), frames: u64, rate: u32) -> bool {
        let Some(ms) = source_ms(frames, rate).map(|ms| ms.max(1)) else { return false; };
        match self.0.entry(location) {
            Entry::Vacant(entry) => { entry.insert(SentenceDuration::Complete(ms)); true }
            Entry::Occupied(mut entry) => match *entry.get() {
                SentenceDuration::Minimum { .. } => { entry.insert(SentenceDuration::Complete(ms)); true }
                SentenceDuration::Complete(old) if old != ms => { entry.insert(SentenceDuration::Conflicting); true }
                _ => false,
            },
        }
    }

    /// The frames produced before cache preparation stopped are a minimum,
    /// and do not supply a pace sample. Full playback can replace them later.
    pub fn record_cache_limit(&mut self, location: (usize, usize), frames: u64, rate: u32) -> bool {
        let Some(ms) = source_ms(frames, rate).filter(|&ms| ms > 0) else { return false; };
        self.record_minimum(location, ms, true)
    }

    /// An empty stream has an unknown duration until its first chunk arrives.
    pub fn record_streamed_minimum(&mut self, location: (usize, usize), frames: u64, rate: u32) -> bool {
        if rate == 0 { return false; }
        self.record_minimum(location, source_ms(frames, rate).unwrap_or(0), false)
    }

    fn record_minimum(&mut self, location: (usize, usize), ms: u64, cache_limit: bool) -> bool {
        match self.0.entry(location) {
            Entry::Vacant(entry) => { entry.insert(SentenceDuration::Minimum { ms, cache_limit }); true }
            Entry::Occupied(mut entry) => {
                let SentenceDuration::Minimum { ms: previous, cache_limit: previous_limit } = *entry.get() else {
                    return false;
                };
                let next = SentenceDuration::Minimum { ms: previous.max(ms), cache_limit: previous_limit || cache_limit };
                if next == *entry.get() { return false; }
                entry.insert(next);
                true
            }
        }
    }

    pub fn clear(&mut self) { self.0.clear(); }

    pub fn cache_limit_minimums(&self) -> Self {
        Self(self.0.iter().filter_map(|(&key, &duration)| {
            matches!(duration, SentenceDuration::Minimum { cache_limit: true, .. }).then_some((key, duration))
        }).collect())
    }

    pub fn discard_streamed_minimums(&mut self) {
        self.0.retain(|_, duration| !matches!(duration, SentenceDuration::Minimum { cache_limit: false, .. }));
    }

    pub fn fill_missing_from(&mut self, other: Self) {
        for (key, duration) in other.0 {
            self.0.entry(key).or_insert(duration);
        }
    }

    pub fn has_minimums(&self) -> bool {
        self.0.values().any(|duration| matches!(duration, SentenceDuration::Minimum { .. }))
    }

    pub fn is_minimum(&self, key: (usize, usize)) -> bool {
        matches!(self.0.get(&key), Some(SentenceDuration::Minimum { .. }))
    }

    pub fn cache_limit_locations(&self, chapter: usize) -> impl Iterator<Item = usize> + '_ {
        self.0.range((chapter, 0)..=(chapter, usize::MAX)).filter_map(|(&(_, sentence), duration)| {
            matches!(duration, SentenceDuration::Minimum { cache_limit: true, .. }).then_some(sentence)
        })
    }

    /// Calibrate against a bounded neighborhood of completed audio. Long
    /// prose samples are more representative than headings or isolated words.
    pub fn text_rate_near(&self, chapter: usize, sentence: usize,
        text_bytes: impl Fn(usize, usize) -> usize,
    ) -> u64 {
        let key = (chapter, sentence);
        let neighbors = self.0.range(..key).rev().take(32)
            .chain(self.0.range(key..).take(32));
        let mut bytes = 0u128;
        let mut speech_ms = 0u128;
        for (&(chapter, sentence), duration) in neighbors {
            let SentenceDuration::Complete(ms) = *duration else { continue; };
            let size = text_bytes(chapter, sentence) as u128;
            if size < 40 { continue; }
            let speech = u128::from(ms).saturating_sub(ESTIMATED_SENTENCE_PAUSE_MS);
            if (size * 10..=size * 200).contains(&speech) {
                bytes += size;
                speech_ms += speech;
            }
        }
        // A weak prior keeps estimates stable while the first audio arrives.
        let prior_bytes = 320u128;
        ((speech_ms + prior_bytes * u128::from(ESTIMATED_MS_PER_TEXT_BYTE))
            / (bytes + prior_bytes)) as u64
    }

    pub fn in_range(&self, chapter: usize, range: Range<usize>) -> KnownDurations {
        self.in_range_with_text(chapter, range, |_| 0)
    }

    pub fn in_range_with_text(&self, chapter: usize, range: Range<usize>, text_bytes: impl Fn(usize) -> usize) -> KnownDurations {
        if range.is_empty() { return KnownDurations::default(); }
        let mut result = KnownDurations { current_text_bytes: Some(text_bytes(range.start))
            .filter(|&bytes| bytes > 0), ..KnownDurations::default() };
        for (&(_, sentence), &duration) in self.0.range((chapter, range.start)..(chapter, range.end)) {
            result.add(duration, sentence == range.start, text_bytes(sentence));
        }
        result
    }

    /// Add known audio from later narration without changing the duration
    /// against which the current sentence's elapsed time is clamped.
    pub fn with_later_chapters(&self, chapter: usize, known: KnownDurations,
        includes_later: impl Fn(usize, usize) -> bool,
    ) -> KnownDurations {
        self.with_later_chapters_with_text(chapter, known, |chapter, sentence|
            includes_later(chapter, sentence).then_some(0))
    }

    pub fn with_later_chapters_with_text(&self, chapter: usize, mut known: KnownDurations,
        text_bytes: impl Fn(usize, usize) -> Option<usize>,
    ) -> KnownDurations {
        for (&(chapter, sentence), &duration) in self.0.range((Bound::Excluded((chapter, usize::MAX)), Bound::Unbounded)) {
            if let Some(bytes) = text_bytes(chapter, sentence) {
                known.add(duration, false, bytes);
            }
        }
        known
    }

}

#[derive(Clone, Copy, Default)]
pub struct KnownDurations {
    pub count: usize,
    total_ms: u128,
    current_ms: Option<u64>,
    minimum_count: usize,
    minimum_ms: u128,
    current_minimum_ms: Option<u64>,
    text_bytes: usize,
    current_text_bytes: Option<usize>,
    estimated_current_ms: Option<u64>,
    text_rate: Option<u64>,
}

impl KnownDurations {
    fn add(&mut self, duration: SentenceDuration, current: bool, text_bytes: usize) {
        match duration {
            SentenceDuration::Complete(ms) => {
                self.count += 1;
                self.total_ms += ms as u128;
                if current { self.current_ms = Some(ms); }
            }
            SentenceDuration::Minimum { ms, .. } => {
                self.minimum_count += 1;
                self.minimum_ms += ms as u128;
                if current { self.current_minimum_ms = Some(ms); }
            }
            SentenceDuration::Conflicting => return,
        }
        self.text_bytes = self.text_bytes.saturating_add(text_bytes);
    }

    pub fn has_minimum(self) -> bool { self.minimum_count > 0 }

    /// Round down to a guaranteed number of seconds. Unknown sentences add
    /// nothing to the guarantee. Elapsed audio can consume only the selected
    /// sentence's contribution.
    pub fn minimum_remaining(self, speed: u32, elapsed_ms: Option<u64>) -> Option<u64> {
        self.minimum_remaining_with_trim(speed, elapsed_ms, 0)
    }

    pub fn minimum_remaining_with_trim(self, speed: u32, elapsed_ms: Option<u64>, max_trim_ms: u64) -> Option<u64> {
        let remaining = self.minimum_remaining_ms_with_trim(speed, elapsed_ms, max_trim_ms)?;
        Some((remaining / 1000).min(u64::MAX as u128) as u64)
    }

    /// Keep the wall-clock time already presented and scale only the remaining audio.
    pub fn minimum_total_with_trim(self, position_ms: u64, speed: u32, elapsed_ms: Option<u64>, max_trim_ms: u64) -> Option<u64> {
        let remaining = self.minimum_remaining_ms_with_trim(speed, elapsed_ms, max_trim_ms)?;
        Some(((u128::from(position_ms) + remaining) / 1000).min(u64::MAX as u128) as u64)
    }

    fn minimum_remaining_ms_with_trim(self, speed: u32, elapsed_ms: Option<u64>, max_trim_ms: u64) -> Option<u128> {
        if !self.has_minimum() || speed == 0 { return None; }
        let scale = |ms: u128| ms.saturating_mul(100) / speed as u128;
        // Playback can shorten quiet sentence tails after generation.
        let allowance = u128::from(max_trim_ms) * (self.count + self.minimum_count) as u128;
        let total = scale(self.total_ms.saturating_add(self.minimum_ms).saturating_sub(allowance));
        let current = scale(self.current_ms.or(self.current_minimum_ms).unwrap_or(0).saturating_sub(max_trim_ms).into());
        let elapsed = u128::from(elapsed_ms.unwrap_or(0)).min(current).min(total);
        Some(total - elapsed)
    }

    pub fn average_ms(self) -> Option<u64> {
        (self.count > 0).then(|| (self.total_ms / self.count as u128) as u64)
    }

    /// Estimate only the text whose audio length is still unknown. A ready
    /// title contributes its measured time, even when all upcoming prose is longer.
    pub fn text_pace_ms(self, sentences: usize, text_bytes: usize) -> Option<u64> {
        let unknown = sentences.checked_sub(self.count + self.minimum_count)?;
        if unknown == 0 { return None; }
        let bytes = text_bytes.checked_sub(self.text_bytes)? as u128;
        let rate = self.text_rate.unwrap_or(ESTIMATED_MS_PER_TEXT_BYTE);
        let per_sentence = ESTIMATED_SENTENCE_PAUSE_MS + bytes * u128::from(rate) / unknown as u128;
        Some(per_sentence.min(u64::MAX as u128) as u64)
    }

    pub fn with_current_text_rate(mut self, rate: u64) -> Self {
        self.text_rate = Some(rate);
        self.estimated_current_ms = self.current_text_bytes.map(|bytes|
            (ESTIMATED_SENTENCE_PAUSE_MS + bytes as u128 * u128::from(rate)).min(u64::MAX as u128) as u64);
        self
    }

    /// Use known sentence durations once and estimate only the remaining
    /// unknown sentences. Elapsed time is already expressed at this speed.
    pub fn remaining(self, sentences: usize, pace_ms: Option<u64>, speed: u32, elapsed: Option<u64>) -> Option<u64> {
        self.remaining_after_ms(sentences, pace_ms, speed, elapsed.map(|seconds| u128::from(seconds) * 1000))
    }

    pub fn estimated_ms(self, sentences: usize, pace_ms: Option<u64>, speed: u32) -> Option<u64> {
        self.estimate(sentences, pace_ms, speed).map(|(total, _)| total.min(u64::MAX as u128) as u64)
    }

    pub fn remaining_ms(self, sentences: usize, pace_ms: Option<u64>, speed: u32, elapsed_ms: Option<u64>) -> Option<u64> {
        self.estimate(sentences, pace_ms, speed)
            .map(|(total, current)| Self::subtract_elapsed(total, current, elapsed_ms.map(u128::from)).min(u64::MAX as u128) as u64)
    }

    pub fn remaining_at_elapsed_ms(self, sentences: usize, pace_ms: Option<u64>, speed: u32,
        elapsed_ms: Option<u64>,
    ) -> Option<u64> {
        self.remaining_after_ms(sentences, pace_ms, speed, elapsed_ms.map(u128::from))
    }

    fn remaining_after_ms(self, sentences: usize, pace_ms: Option<u64>, speed: u32,
        elapsed_ms: Option<u128>,
    ) -> Option<u64> {
        if speed == 0 { return None; }
        if sentences == 0 { return Some(0); }
        if (self.estimated_current_ms.is_none() && self.count + self.minimum_count == 0)
            || self.count + self.minimum_count > sentences {
            return remaining_seconds_with_elapsed(sentences, pace_ms, speed, elapsed_ms.map(|ms| (ms / 1000) as u64));
        }
        let (total_ms, current_ms) = self.estimate(sentences, pace_ms, speed)?;
        Some(Self::subtract_elapsed(total_ms, current_ms, elapsed_ms).div_ceil(1000).clamp(1, u64::MAX as u128) as u64)
    }

    fn subtract_elapsed(total: u128, current: u128, elapsed: Option<u128>) -> u128 {
        total.saturating_sub(elapsed.unwrap_or(0).min(current.saturating_sub(1)))
    }

    fn estimate(self, sentences: usize, pace_ms: Option<u64>, speed: u32) -> Option<(u128, u128)> {
        if speed == 0 { return None; }
        let known_count = self.count + self.minimum_count;
        let known = if known_count <= sentences { self } else { Self::default() };
        let fallback = pace_ms.or_else(|| known.average_ms()).unwrap_or(DEFAULT_MS) as u128;
        let unknown = sentences - known.count - known.minimum_count;
        let total_ms = known.total_ms.saturating_add(known.minimum_ms).saturating_add(unknown as u128 * fallback)
            .saturating_mul(100) / speed as u128;
        let current_ms = known.current_ms.or(known.current_minimum_ms).or(known.estimated_current_ms)
            .map(u128::from).unwrap_or(fallback) * 100 / speed as u128;
        Some((total_ms, current_ms))
    }

    pub fn display_changed(self, sentences: usize, pace_ms: Option<u64>, speed: u32,
        before: Option<u64>, after: Option<u64>) -> bool {
        let label = |elapsed| self.remaining(sentences, pace_ms, speed, elapsed).map(format_duration);
        label(before) != label(after)
    }
}

#[derive(Default)]
pub struct PaceEstimate {
    pending: Option<((usize, usize), u64, u32, bool)>,
    samples_ms: VecDeque<u64>,
}

impl PaceEstimate {
    /// Headings are spoken and timed, but are not representative prose samples.
    pub fn begin_segment(&mut self, key: (usize, usize), frames: u64, rate: u32, is_heading: bool) {
        if rate == 0 { self.pending = None; return; }
        match self.pending {
            Some((old, total, old_rate, old_heading)) if old == key && old_rate == rate => {
                self.pending = Some((key, total.saturating_add(frames), rate, old_heading || is_heading));
            }
            previous => {
                if let Some((_, total, old_rate, old_heading)) = previous {
                    let ms = (total as u128 * 1000 / old_rate as u128).min(u64::MAX as u128) as u64;
                    if !old_heading && (100..=30_000).contains(&ms) {
                        if self.samples_ms.len() == MAX_SAMPLES { self.samples_ms.pop_front(); }
                        self.samples_ms.push_back(ms);
                    }
                }
                self.pending = Some((key, frames, rate, is_heading));
            }
        }
    }

    /// Linear weighting matches the old reader's preference for recent samples.
    pub fn average_ms(&self) -> Option<u64> {
        let (sum, weights) = self.samples_ms.iter().enumerate().fold((0u128, 0u128), |(sum, weights), (i, ms)| {
            let weight = i as u128 + 1;
            (sum + *ms as u128 * weight, weights + weight)
        });
        (weights > 0).then(|| (sum / weights) as u64)
    }
}

/// The current sentence is counted in full. This is an estimate, not a
/// playback position, and can overstate the time remaining in that sentence.
pub fn remaining_seconds(sentences: usize, observed_ms: Option<u64>, speed_percent: u32) -> Option<u64> {
    if speed_percent == 0 { return None; }
    let millis = (sentences as u128).saturating_mul(observed_ms.unwrap_or(DEFAULT_MS) as u128)
        .saturating_mul(100) / speed_percent as u128;
    Some((millis.saturating_add(999) / 1000).min(u64::MAX as u128) as u64)
}

/// Subtract presented content expressed at the selected speed from a duration
/// estimate at that same speed, even if earlier audio played at another rate.
/// A sentence still in progress retains at least one second, even when the
/// average sentence is shorter than the current sentence.
pub fn remaining_seconds_with_elapsed(sentences: usize, observed_ms: Option<u64>, speed_percent: u32,
    elapsed_seconds: Option<u64>) -> Option<u64> {
    let estimate = remaining_seconds(sentences, observed_ms, speed_percent)?;
    if sentences == 0 { return Some(0); }
    let current_estimate = remaining_seconds(1, observed_ms, speed_percent)?;
    let elapsed = elapsed_seconds.unwrap_or(0).min(current_estimate.saturating_sub(1));
    Some(estimate.saturating_sub(elapsed).max(1))
}

/// Combine the chapter clock and its projection before rounding for display.
pub fn chapter_clock_seconds(position_ms: u64, remaining_ms: u64, completed: bool) -> (u64, u64) {
    if completed {
        let end = position_ms.div_ceil(1000);
        (end, end)
    } else {
        (position_ms / 1000, position_ms.saturating_add(remaining_ms).div_ceil(1000))
    }
}

pub fn format_remaining(estimate: u64, minimum: Option<u64>) -> String {
    match minimum {
        Some(0) => "unknown".into(),
        Some(seconds @ 1..=59) => format!("at least {seconds}s"),
        Some(seconds) => format!("at least {}", format_clock(seconds)),
        None if estimate == 0 => "0s".into(),
        None => format!("~{}", format_duration(estimate)),
    }
}

/// Permit a displayed finish projection to survive a few seconds of normal
/// countdown, while rejecting changed sentence, rate, pace or a large jump.
pub type FinishKey = (usize, usize, u32, Option<u64>, u64);
pub fn compatible_finish_keys(a: FinishKey, b: FinishKey) -> bool {
    (a.0, a.1, a.2, a.3) == (b.0, b.1, b.2, b.3) && a.4.abs_diff(b.4) <= 5
}

/// Estimated listening pace at the selected rate, in tenths of a sentence
/// per minute. Cold chapters use the same default as the remaining time.
pub fn sentences_per_minute_tenths(observed_ms: Option<u64>, speed_percent: u32) -> Option<u64> {
    let ms = observed_ms.unwrap_or(DEFAULT_MS);
    if ms == 0 || speed_percent == 0 { return None; }
    let tenths = 600_000u128 * speed_percent as u128 / (ms as u128 * 100);
    Some(tenths.min(u64::MAX as u128) as u64)
}

/// Anchors the estimated prefix when a presented sentence changes so later
/// pace updates cannot make the visible clock run backwards within it.
#[derive(Default)]
pub struct ChapterClock {
    current: Option<ClockSample>,
    saved_completion: Option<(usize, usize, u64)>,
}

#[derive(Clone, Copy)]
struct ClockSample {
    chapter: usize, sentence: usize, base_us: u64, elapsed_us: u64, frames: u64, rate: u32,
    stream_frame: Option<u64>,
}

fn frames_to_micros(frames: u64, sample_rate: u32, speed_percent: u32) -> Option<u64> {
    if sample_rate == 0 || speed_percent == 0 { return None; }
    let micros = (frames as u128).saturating_mul(100_000_000)
        / (sample_rate as u128 * speed_percent as u128);
    Some(micros.min(u64::MAX as u128) as u64)
}

impl ChapterClock {
    pub fn restore_completion(&mut self, chapter: usize, sentence: usize, duration_ms: Option<u64>) {
        self.saved_completion = duration_ms.map(|ms| (chapter, sentence, ms));
    }

    #[cfg(target_os = "android")]
    pub fn in_chapter(&self, chapter: usize) -> bool {
        self.current.is_some_and(|sample| sample.chapter == chapter)
    }

    /// Integrate newly presented frames at the latest observed playback rate.
    /// A speed change no longer rescales the entire sentence already heard.
    /// The exact instant of a speed change between samples remains approximate.
    #[cfg(test)]
    pub fn observe(&mut self, chapter: usize, sentence: usize, prefix: u64, frames: u64, rate: u32, speed: u32) -> bool {
        self.observe_position(chapter, sentence, prefix.saturating_mul(1000), frames, None, rate, speed)
    }

    /// A continuous output cursor also measures the gap between sampled
    /// sentences, so an active rate change never rescales the earlier prefix.
    pub fn observe_stream(&mut self, chapter: usize, sentence: usize, prefix_ms: u64,
        frames: (u64, u64), rate: u32, speed: u32,
    ) -> bool {
        self.observe_position(chapter, sentence, prefix_ms, frames.0, Some(frames.1), rate, speed)
    }

    fn observe_position(&mut self, chapter: usize, sentence: usize, prefix_ms: u64, frames: u64,
        stream_frame: Option<u64>, rate: u32, speed: u32,
    ) -> bool {
        let Some(initial_us) = frames_to_micros(frames, rate, speed) else { return false; };
        let previous = self.current;
        let prefix_us = prefix_ms.saturating_mul(1000);
        let next = match (previous, stream_frame) {
            (Some(old @ ClockSample { stream_frame: Some(old_frame), .. }), Some(new_frame)) if old.chapter == chapter => {
                if rate != old.rate || new_frame < old_frame || sentence < old.sentence { return false; }
                let advance = frames_to_micros(new_frame - old_frame, rate, speed).unwrap_or(0);
                let (base_us, elapsed_us) = if old.sentence == sentence {
                    if frames < old.frames { return false; }
                    (old.base_us, old.elapsed_us.saturating_add(advance))
                } else {
                    let presented_us = old.base_us.saturating_add(old.elapsed_us).saturating_add(advance);
                    (presented_us.saturating_sub(initial_us), initial_us)
                };
                ClockSample { chapter, sentence, base_us, elapsed_us, frames, rate, stream_frame }
            }
            (Some(old), _) if (old.chapter, old.sentence) == (chapter, sentence) => {
                if frames < old.frames || rate != old.rate { return false; }
                let delta = frames_to_micros(frames - old.frames, rate, speed).unwrap_or(0);
                ClockSample { frames, elapsed_us: old.elapsed_us.saturating_add(delta), stream_frame, ..old }
            }
            (old, _) => {
                let base_us = old.filter(|sample| sample.chapter == chapter)
                    .map_or(prefix_us, |sample| prefix_us.max(sample.base_us.saturating_add(sample.elapsed_us)));
                ClockSample { chapter, sentence, base_us, elapsed_us: initial_us, frames, rate, stream_frame }
            }
        };
        let changed = previous.map(|s| (s.chapter, s.sentence, s.base_us.saturating_add(s.elapsed_us) / 1_000_000))
            != Some((chapter, sentence, next.base_us.saturating_add(next.elapsed_us) / 1_000_000));
        self.current = Some(next);
        self.saved_completion = None;
        changed
    }

    #[cfg(test)]
    fn elapsed_at(&self, chapter: usize, sentence: usize) -> Option<u64> {
        self.current.filter(|sample| (sample.chapter, sample.sentence) == (chapter, sentence))
            .map(|sample| sample.elapsed_us / 1_000_000)
    }

    /// Presented content expressed at the current speed, for subtracting from
    /// a remaining-duration estimate that also uses the current speed.
    pub fn elapsed_at_speed(&self, chapter: usize, sentence: usize, speed: u32) -> Option<u64> {
        self.elapsed_ms_at_speed(chapter, sentence, speed).map(|ms| ms / 1000)
    }

    pub fn elapsed_ms_at_speed(&self, chapter: usize, sentence: usize, speed: u32) -> Option<u64> {
        let sample = self.current.filter(|sample| (sample.chapter, sample.sentence) == (chapter, sentence))?;
        frames_to_micros(sample.frames, sample.rate, speed).map(|micros| micros / 1000)
    }

    pub fn at(&self, chapter: usize, sentence: usize) -> Option<u64> {
        self.at_ms(chapter, sentence).map(|ms| ms / 1000)
    }

    pub fn at_ms(&self, chapter: usize, sentence: usize) -> Option<u64> {
        self.current.filter(|sample| (sample.chapter, sample.sentence) == (chapter, sentence))
            .map(|sample| sample.base_us.saturating_add(sample.elapsed_us) / 1000)
            .or_else(|| self.saved_completion
                .filter(|&(c, s, _)| (c, s) == (chapter, sentence))
                .map(|(_, _, duration_ms)| duration_ms))
    }
}

/// Chapter timeline clock in minutes and seconds, matching the web reader's
/// compact time display. Values remain estimates derived from sentence count.
pub fn format_clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub fn format_duration(seconds: u64) -> String {
    if seconds < 60 { return format!("{seconds}s"); }
    let minutes = seconds.saturating_add(30) / 60;
    if minutes < 60 { return format!("{minutes}m"); }
    let hours = minutes / 60;
    let rest = minutes % 60;
    if rest == 0 { format!("{hours}h") } else { format!("{hours}h {rest}m") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calibrated_text_pace_uses_complete_nearby_prose_only() {
        let mut cache = CachedDurations::default();
        let text_bytes = |_: usize, sentence| if sentence == 0 { 18 } else { 200 };
        assert_eq!(cache.text_rate_near(0, 8, text_bytes), 55);
        cache.record((0, 0), 850, 1_000);
        cache.record_cache_limit((0, 1), 12_000, 1_000);
        cache.record((0, 2), 190_000, 1_000);
        assert_eq!(cache.text_rate_near(0, 8, text_bytes), 55);
        for sentence in 3..8 {
            cache.record((0, sentence), 6_850, 1_000);
        }
        let rate = cache.text_rate_near(0, 8, text_bytes);
        assert_eq!(rate, 36);
        let tail = cache.in_range_with_text(0, 8..18, |_| 200).with_current_text_rate(rate);
        let pace = tail.text_pace_ms(10, 2_000);
        assert_eq!(tail.remaining_at_elapsed_ms(10, pace, 100, None), Some(81));
        assert_eq!(tail.remaining_at_elapsed_ms(10, pace, 200, None), Some(41));
    }

    #[test]
    fn chapter_and_book_deduct_the_same_current_sentence_at_the_selected_speed() {
        let cache = CachedDurations::default();
        let current = cache.in_range_with_text(1, 0..2, |_| 200).with_current_text_rate(50);
        let chapter_pace = current.text_pace_ms(2, 400);
        let book_pace = current.text_pace_ms(4, 440);
        for (sentences, pace) in [(2, chapter_pace), (4, book_pace)] {
            let initial = current.remaining_ms(sentences, pace, 200, None).unwrap();
            let later = current.remaining_ms(sentences, pace, 200, Some(5_000)).unwrap();
            assert_eq!(initial - later, 5_000);
        }
        assert_eq!(format_remaining(0, None), "0s");
    }

    #[test]
    fn a_ready_short_title_does_not_set_the_pace_for_unprepared_prose() {
        let mut cache = CachedDurations::default();
        let lengths = [11, 40, 180];
        let total = lengths.iter().sum();
        let cold = cache.in_range_with_text(0, 0..3, |sentence| lengths[sentence]);
        assert_eq!(cold.remaining(3, cold.text_pace_ms(3, total), 200, None), Some(8));
        cache.record((0, 0), 1_240, 1_000);
        let known = cache.in_range_with_text(0, 0..3, |sentence| lengths[sentence]);
        assert_eq!(known.remaining(3, known.text_pace_ms(3, total), 200, None), Some(8));
        let tail = cache.in_range_with_text(0, 2..3, |sentence| lengths[sentence]);
        assert_eq!(tail.remaining(1, tail.text_pace_ms(1, lengths[2]), 200, None), Some(6));
        cache.record((0, 1), 3_000, 1_000);
        cache.record((0, 2), 8_000, 1_000);
        let exact = cache.in_range_with_text(0, 0..3, |sentence| lengths[sentence]);
        assert_eq!(exact.text_pace_ms(3, total), None);
        assert_eq!(exact.remaining_ms(3, None, 200, None), Some(6_120));
    }
    #[test]
    fn known_audio_lengths_are_used_once_and_conflicts_keep_the_fallback() {
        let mut cache = CachedDurations::default();
        cache.record((0, 0), 72_000, 24_000);
        cache.record((0, 0), 144_000, 48_000);
        cache.record((0, 2), 216_000, 24_000);
        cache.record((0, 3), 24_000, 24_000);
        cache.record((0, 3), 48_000, 24_000);
        cache.record((1, 0), 24_000_000, 24_000);
        let known = cache.in_range(0, 0..4);
        assert_eq!(known.count, 2);
        assert_eq!(known.remaining(4, Some(5_000), 200, Some(1)), Some(10));
        assert_eq!(known.remaining(4, None, 100, None), Some(24));
        assert_eq!(cache.in_range(0, 2..3).remaining(1, Some(1_000), 100, Some(4)), Some(5));
        cache.clear();
        assert_eq!(cache.in_range(0, 0..4).remaining(4, None, 100, None), Some(20));
    }

    #[test]
    fn book_estimate_uses_later_narration_and_keeps_elapsed_in_the_current_sentence() {
        let mut cache = CachedDurations::default();
        cache.record((0, 0), 90_000, 1_000);
        cache.record((1, 0), 90_000, 1_000);
        cache.record((1, 1), 2_000, 1_000);
        cache.record((1, 2), 4_000, 1_000);
        cache.record((1, 3), 90_000, 1_000);
        cache.record((2, 0), 90_000, 1_000);
        cache.record((3, 0), 90_000, 1_000);
        cache.record((3, 1), 24_000, 1_000);
        cache.record((3, 2), 8_000, 1_000);
        cache.record((3, 2), 12_000, 1_000);

        let later_spoken = |chapter, sentence| chapter == 3 && (1..3).contains(&sentence);
        let chapter = cache.in_range(1, 1..3);
        assert_eq!(chapter.remaining_ms(2, None, 200, None), Some(3_000));
        let book = cache.with_later_chapters(1, chapter, later_spoken);
        assert_eq!(book.count, 3);
        assert_eq!(book.remaining_ms(4, Some(6_000), 200, Some(30_000)), Some(17_001));

        let after_chapter = cache.with_later_chapters(1, KnownDurations::default(), later_spoken);
        assert_eq!(after_chapter.remaining(2, Some(6_000), 200, None), Some(15));
        cache.record_streamed_minimum((3, 3), 10_000, 1_000);
        let book = cache.with_later_chapters(1, chapter, |chapter, sentence| chapter == 3 && sentence > 0);
        assert_eq!(book.minimum_remaining(200, Some(30_000)), Some(19));
        assert!(!chapter.has_minimum());
    }

    #[test]
    fn known_audio_subtracts_presented_milliseconds_before_rounding() {
        let mut cache = CachedDurations::default();
        assert!(cache.record((0, 0), 36_000, 24_000));
        assert!(!cache.record((0, 0), 36_000, 24_000));
        assert!(cache.record((0, 1), 54_000, 24_000));
        let known = cache.in_range(0, 0..2);
        assert_eq!(known.estimated_ms(2, None, 200), Some(1875));
        assert_eq!(known.remaining_ms(2, None, 200, Some(300)), Some(1575));
        assert_eq!(known.remaining_at_elapsed_ms(2, None, 100, Some(900)), Some(3));
        assert_eq!(known.remaining_at_elapsed_ms(2, None, 100, Some(0)), Some(4));
    }

    #[test]
    fn partial_audio_supplies_a_floor_until_the_full_duration_arrives() {
        let mut cache = CachedDurations::default();
        assert!(cache.record_cache_limit((0, 2), 24_000 * 44 + 12_000, 24_000));
        assert!(!cache.record_cache_limit((0, 2), 24_000, 24_000));
        assert!(cache.record((0, 3), 60_000, 24_000));
        let known = cache.in_range(0, 2..5);
        assert_eq!(known.count, 1);
        assert_eq!(known.average_ms(), Some(2_500));
        assert_eq!(known.minimum_remaining(100, None), Some(47));
        assert_eq!(known.minimum_remaining(200, Some(1_400)), Some(22));
        assert_eq!(known.minimum_remaining(100, Some(70_000)), Some(2));
        assert_eq!(cache.in_range(0, 1..5).minimum_remaining(100, Some(12_000)), Some(47));
        assert_eq!(cache.in_range(0, 3..5).minimum_remaining(100, None), None);
        assert!(cache.record((0, 2), 24_000 * 68, 24_000));
        assert!(!cache.record_cache_limit((0, 2), 24_000 * 69, 24_000));
        let complete = cache.in_range(0, 2..4);
        assert_eq!(complete.count, 2);
        assert_eq!(complete.minimum_remaining(100, None), None);
        assert_eq!(complete.remaining_ms(2, None, 100, Some(10_000)), Some(60_500));
    }

    #[test]
    fn streamed_duration_grows_without_a_cache_limit_or_pace_sample() {
        let key = (0, 2);
        let mut durations = CachedDurations::default();
        assert!(durations.record_streamed_minimum(key, 0, 24_000));
        assert_eq!(durations.in_range(0, 2..3).minimum_remaining(200, None), Some(0));
        assert!(durations.record_streamed_minimum(key, 24_000 * 20, 24_000));
        assert!(durations.record_streamed_minimum(key, 24_000 * 42, 24_000));
        assert!(!durations.record_streamed_minimum(key, 24_000 * 20, 24_000));
        let known = durations.in_range(0, 2..5);
        assert_eq!(known.minimum_remaining_with_trim(200, Some(8_000), 60), Some(12));
        assert_eq!(known.average_ms(), None);
        assert_eq!(durations.in_range(0, 3..5).minimum_remaining(200, None), None);
        assert!(durations.cache_limit_locations(0).next().is_none());
        assert!(durations.cache_limit_minimums().0.is_empty());

        assert!(durations.record(key, 24_000 * 53, 24_000));
        assert!(durations.record_streamed_minimum((0, 3), 0, 24_000));
        assert!(durations.record_cache_limit((0, 4), 24_000 * 20, 24_000));
        durations.discard_streamed_minimums();
        assert_eq!(durations.in_range(0, 2..4).average_ms(), Some(53_000));
        assert!(!durations.in_range(0, 2..4).has_minimum());
        assert_eq!(durations.cache_limit_locations(0).collect::<Vec<_>>(), [4]);
    }

    #[test]
    fn chapter_minimum_keeps_past_listening_time_at_the_rate_already_used() {
        let mut durations = CachedDurations::default();
        durations.record((0, 0), 90_000, 1_000);
        durations.record_streamed_minimum((0, 1), 40_000, 1_000);
        durations.record((0, 2), 20_000, 1_000);
        let tail = durations.in_range(0, 1..3);

        // The first sentence and five seconds of current source audio played at 0.5×.
        assert_eq!(tail.minimum_total_with_trim(190_000, 200, Some(2_500), 0), Some(217));
        // The same source audio played at 2× before switching to 0.5×.
        assert_eq!(tail.minimum_total_with_trim(47_500, 50, Some(10_000), 0), Some(157));
        assert_eq!(tail.minimum_total_with_trim(190_600, 200, Some(2_500), 60), Some(218));
        assert_eq!(durations.in_range(0, 2..3).minimum_total_with_trim(190_000, 200, None, 0), None);
    }

    #[test]
    fn chunks_form_one_sentence_and_only_completed_sentences_count() {
        let mut p = PaceEstimate::default();
        p.begin_segment((0, 0), 24_000, 24_000, false);
        p.begin_segment((0, 0), 24_000, 24_000, false);
        assert_eq!(p.average_ms(), None);
        p.begin_segment((0, 1), 24_000 * 4, 24_000, false);
        assert_eq!(p.average_ms(), Some(2_000));
        p.begin_segment((1, 0), 24_000, 24_000, false);
        assert_eq!(p.average_ms(), Some(3_333));
    }
    #[test]
    fn heading_audio_does_not_distort_prose_pace_or_merge_across_sentences() {
        let mut p = PaceEstimate::default();
        p.begin_segment((0, 0), 12_000, 24_000, true);
        p.begin_segment((0, 0), 12_000, 24_000, true);
        p.begin_segment((0, 1), 48_000, 24_000, false);
        assert_eq!(p.average_ms(), None);
        p.begin_segment((0, 1), 48_000, 24_000, false);
        p.begin_segment((0, 2), 24_000, 24_000, true);
        assert_eq!(p.average_ms(), Some(4_000));
        p.begin_segment((0, 3), 24_000, 24_000, false);
        assert_eq!(p.average_ms(), Some(4_000));
    }
    #[test]
    fn estimates_use_rate_and_are_explicitly_rounded() {
        assert_eq!(remaining_seconds(3, None, 100), Some(15));
        assert_eq!(remaining_seconds(3, Some(2_000), 200), Some(3));
        assert_eq!(remaining_seconds(1, Some(101), 200), Some(1));
        assert_eq!(remaining_seconds(0, None, 100), Some(0));
        assert_eq!(remaining_seconds(1, None, 0), None);
        assert_eq!(frames_to_micros(48_000, 24_000, 100), Some(2_000_000));
        assert_eq!(frames_to_micros(48_000, 24_000, 200), Some(1_000_000));
        assert_eq!(frames_to_micros(48_000, 0, 100), None);
        assert_eq!(frames_to_micros(48_000, 24_000, 0), None);
        assert_eq!(frames_to_micros(u64::MAX, 1, 1), Some(u64::MAX));
        assert_eq!(format_clock(0), "0:00");
        assert_eq!(format_clock(65), "1:05");
        assert_eq!(format_clock(3600), "60:00");
        assert_eq!(format_duration(59), "59s");
        assert_eq!(format_duration(3600), "1h");
        assert_eq!(format_duration(5400), "1h 30m");
        assert_eq!(sentences_per_minute_tenths(Some(2_000), 100), Some(300));
        assert_eq!(sentences_per_minute_tenths(Some(2_000), 200), Some(600));
        assert_eq!(sentences_per_minute_tenths(None, 100), Some(120));
        assert_eq!(sentences_per_minute_tenths(None, 200), Some(240));
        assert_eq!(sentences_per_minute_tenths(Some(0), 100), None);
        assert_eq!(sentences_per_minute_tenths(Some(2_000), 0), None);
    }
    #[test]
    fn remaining_time_counts_presented_current_sentence_without_finishing_early() {
        assert_eq!(remaining_seconds_with_elapsed(3, Some(5_000), 100, Some(2)), Some(13));
        assert_eq!(remaining_seconds_with_elapsed(1, Some(5_000), 100, Some(8)), Some(1));
        assert_eq!(remaining_seconds_with_elapsed(3, Some(5_000), 100, Some(20)), Some(11));
        assert_eq!(remaining_seconds_with_elapsed(0, Some(5_000), 100, Some(8)), Some(0));
        assert_eq!(remaining_seconds_with_elapsed(3, Some(5_000), 200, None), Some(8));
        assert_eq!(remaining_seconds_with_elapsed(3, None, 0, Some(1)), None);
    }
    #[test]
    fn chapter_clock_rounds_once_and_keeps_the_total_across_a_second_boundary() {
        assert_eq!(chapter_clock_seconds(600, 1600, false), (0, 3));
        assert_eq!(chapter_clock_seconds(1100, 1100, false), (1, 3));
        assert_eq!(chapter_clock_seconds(2200, 0, true), (3, 3));
    }
    #[test]
    fn chapter_clock_keeps_the_heard_prefix_when_unprepared_audio_slows_down() {
        let mut clock = ChapterClock::default();
        clock.observe(0, 6, 12, 32_000, 16_000, 200);
        let position = clock.at_ms(0, 6).unwrap();
        let pace = Some(4_000);
        let remaining = KnownDurations::default().remaining_ms(
            4, pace, 50, clock.elapsed_ms_at_speed(0, 6, 50),
        ).unwrap();
        assert_eq!(chapter_clock_seconds(position, remaining, false), (13, 41));
    }
    #[test]
    fn collapsed_remaining_redraws_only_when_the_rounded_label_changes() {
        let remaining_display_changed = |sentences, pace, speed, before, after|
            KnownDurations::default().display_changed(sentences, pace, speed, before, after);
        assert!(remaining_display_changed(3, Some(5_000), 100, Some(0), Some(1)));
        assert!(!remaining_display_changed(31, Some(5_000), 100, Some(0), Some(1)));
        assert!(remaining_display_changed(30, Some(5_000), 100, Some(0), Some(1)));
        assert!(!remaining_display_changed(1, Some(5_000), 100, Some(5), Some(6)));
        assert!(!remaining_display_changed(0, Some(5_000), 100, Some(0), Some(1)));
        assert!(!remaining_display_changed(3, Some(5_000), 0, Some(0), Some(1)));
    }
    #[test]
    fn finish_projection_tolerates_countdown_but_not_changed_inputs() {
        let key = (1, 2, 100, Some(5_000), 40);
        assert!(compatible_finish_keys(key, (1, 2, 100, Some(5_000), 35)));
        assert!(!compatible_finish_keys(key, (1, 2, 100, Some(5_000), 34)));
        assert!(!compatible_finish_keys(key, (1, 3, 100, Some(5_000), 40)));
        assert!(!compatible_finish_keys(key, (1, 2, 125, Some(5_000), 40)));
        assert!(!compatible_finish_keys(key, (1, 2, 100, Some(4_000), 40)));
    }
    #[test]
    fn saved_completion_restores_the_clock_without_restoring_a_live_cursor() {
        let mut clock = ChapterClock::default();
        clock.restore_completion(2, 5, Some(1234));
        assert_eq!(clock.at_ms(2, 5), Some(1234));
        assert_eq!(clock.at_ms(2, 4), None);
        assert_eq!(clock.at_ms(3, 5), None);
        assert_eq!(clock.elapsed_ms_at_speed(2, 5, 200), None);
        assert!(clock.observe(2, 5, 0, 500, 1_000, 100));
        assert_eq!(clock.at_ms(2, 5), Some(500));
        assert!(clock.observe(3, 0, 0, 200, 1_000, 100));
        assert_eq!(clock.at_ms(2, 5), None);
    }

    #[test]
    fn chapter_clock_anchors_prefix_and_resets_across_chapters() {
        let mut clock = ChapterClock::default();
        assert!(clock.observe(0, 3, 20, 24_000, 24_000, 100));
        assert_eq!(clock.at(0, 3), Some(21));
        assert_eq!(clock.elapsed_at(0, 3), Some(1));
        assert_eq!(clock.elapsed_at(0, 4), None);
        assert!(clock.observe(0, 3, 10, 96_000, 24_000, 100));
        assert_eq!(clock.at(0, 3), Some(24));
        assert!(!clock.observe(0, 3, 100, 96_000, 24_000, 100));
        assert!(clock.observe(0, 4, 19, 0, 24_000, 100));
        assert_eq!(clock.at(0, 4), Some(24));
        assert!(clock.observe(1, 0, 0, 24_000, 24_000, 100));
        assert_eq!(clock.at(1, 0), Some(1));
        assert_eq!(clock.at(0, 4), None);
    }
    #[test]
    fn chapter_clock_integrates_speed_changes_without_rewriting_past_time() {
        let mut clock = ChapterClock::default();
        assert!(clock.observe(0, 0, 0, 24_000, 24_000, 100));
        assert_eq!(clock.at(0, 0), Some(1));
        assert!(!clock.observe(0, 0, 0, 36_000, 24_000, 200)); // +0.25 s
        assert_eq!(clock.at(0, 0), Some(1));
        assert!(clock.observe(0, 0, 0, 48_000, 24_000, 50)); // +1 s
        assert_eq!(clock.at(0, 0), Some(2));
        assert!(!clock.observe(0, 0, 0, 30_000, 24_000, 100)); // regressing sample
        assert!(!clock.observe(0, 0, 0, 60_000, 0, 100));
        assert_eq!(clock.at(0, 0), Some(2));
    }

    #[test]
    fn output_clock_retains_played_time_across_sentences_and_at_drain() {
        let mut clock = ChapterClock::default();
        assert!(clock.observe_stream(0, 2, 2500, (24_000, 24_000), 24_000, 100));
        assert_eq!(clock.at_ms(0, 2), Some(3500));
        // Another sentence starts after playing more source frames at 2×.
        assert!(clock.observe_stream(0, 3, 1000, (6000, 60_000), 24_000, 200));
        assert_eq!(clock.at_ms(0, 3), Some(4250));
        assert_eq!(clock.elapsed_ms_at_speed(0, 3, 200), Some(125));
        // It then slows to 1× for the last source second including drain.
        assert!(clock.observe_stream(0, 4, 18_000, (0, 84_000), 24_000, 100));
        assert_eq!(clock.at_ms(0, 4), Some(5250));
        assert!(!clock.observe_stream(0, 3, 0, (0, 84_000), 24_000, 100));
        assert!(clock.observe_stream(1, 0, 0, (24_000, 108_000), 24_000, 100));
        assert_eq!(clock.at_ms(1, 0), Some(1000));
    }
    #[test]
    fn remaining_estimate_rescales_presented_content_after_speed_change() {
        let mut clock = ChapterClock::default();
        assert!(clock.observe(0, 0, 0, 120_000, 24_000, 100));
        assert_eq!(clock.elapsed_at(0, 0), Some(5));
        let at_double = clock.elapsed_at_speed(0, 0, 200);
        assert_eq!(at_double, Some(2));
        assert_eq!(remaining_seconds_with_elapsed(1, Some(10_000), 200, at_double), Some(3));
        assert_eq!(clock.elapsed_at_speed(0, 0, 50), Some(10));
        assert_eq!(clock.elapsed_at_speed(0, 1, 100), None);
        assert_eq!(clock.elapsed_at_speed(0, 0, 0), None);
        assert!(!clock.observe(0, 0, 0, 144_000, 24_000, 200));
        assert_eq!(clock.at(0, 0), Some(5)); // 5 s at 1×, then 0.5 s at 2×.
        assert_eq!(remaining_seconds_with_elapsed(1, Some(10_000), 200,
            clock.elapsed_at_speed(0, 0, 200)), Some(2));
        assert!(!clock.observe(0, 0, 0, 144_000, 48_000, 100));
        assert_eq!(clock.elapsed_at_speed(0, 0, 200), Some(3));
    }
    #[test]
    fn ignores_unreasonable_or_invalid_durations() {
        let mut p = PaceEstimate::default();
        p.begin_segment((0, 0), 0, 24_000, false);
        p.begin_segment((0, 1), 24_000 * 31, 24_000, false);
        p.begin_segment((0, 2), 1, 24_000, false);
        assert_eq!(p.average_ms(), None);
        p.begin_segment((0, 3), 24_000, 0, false);
        assert_eq!(p.average_ms(), None);
    }
}
