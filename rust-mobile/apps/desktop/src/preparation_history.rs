//! Compact session history; these bits do not imply audio is still cached.
use std::{collections::{BTreeMap, BTreeSet}, ops::Range};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct PreparationHistory(BTreeMap<usize, Chapter>);

#[derive(Clone, Default, PartialEq, Eq)]
struct Chapter { generated: Vec<u64>, aligned: Vec<u64> }

fn mark(bits: &mut Vec<u64>, sentence: usize) {
    let word = sentence / 64;
    if bits.len() <= word { bits.resize(word + 1, 0); }
    bits[word] |= 1 << (sentence % 64);
}

fn count_before(bits: &[u64], end: usize) -> usize {
    let full = end / 64;
    let rem = end % 64;
    bits.iter().take(full).map(|bits| bits.count_ones() as usize).sum::<usize>()
        + if rem == 0 { 0 } else { bits.get(full).map_or(0, |bits| (bits & ((1u64 << rem) - 1)).count_ones() as usize) }
}

fn merge_bits(target: &mut Vec<u64>, source: &[u64]) -> bool {
    if target.len() < source.len() { target.resize(source.len(), 0); }
    let mut changed = false;
    for (target, source) in target.iter_mut().zip(source) {
        changed |= *target & source != *source;
        *target |= source;
    }
    changed
}

impl PreparationHistory {
    pub fn mark(&mut self, chapter: usize, sentence: usize, aligned: bool) {
        let entry = self.0.entry(chapter).or_default();
        mark(&mut entry.generated, sentence);
        if aligned { mark(&mut entry.aligned, sentence); }
    }

    pub fn counts(&self, chapter: usize, start: usize, end: usize) -> (usize, usize) {
        let Some(entry) = self.0.get(&chapter) else { return (0, 0); };
        let start = start.min(end);
        (count_before(&entry.generated, end) - count_before(&entry.generated, start),
         count_before(&entry.aligned, end) - count_before(&entry.aligned, start))
    }

    pub fn is_aligned(&self, chapter: usize, sentence: usize) -> bool {
        self.0.get(&chapter)
            .and_then(|entry| entry.aligned.get(sentence / 64))
            .is_some_and(|word| word & (1u64 << (sentence % 64)) != 0)
    }

    /// Contiguous generated spans in visible sentence coordinates.
    pub fn generated_ranges(&self, chapter: usize, visible: Range<usize>) -> Vec<Range<usize>> {
        let Some(entry) = self.0.get(&chapter) else { return Vec::new(); };
        let words = entry.generated.iter().enumerate()
            .take(visible.end.div_ceil(64)).skip(visible.start / 64);
        let mut ranges: Vec<Range<usize>> = Vec::new();
        for (word, &stored) in words {
            let base = word * 64;
            let mut bits = stored;
            while bits != 0 {
                let first = bits.trailing_zeros();
                let end = first + (bits >> first).trailing_ones();
                bits &= u64::MAX.checked_shl(end).unwrap_or(0);
                let start = (base + first as usize).max(visible.start);
                let end = (base + end as usize).min(visible.end);
                if start >= end { continue; }
                let range = start - visible.start..end - visible.start;
                if let Some(last) = ranges.last_mut().filter(|last| last.end == range.start) {
                    last.end = range.end;
                } else {
                    ranges.push(range);
                }
            }
        }
        ranges
    }

    pub fn merge_chapter(&mut self, chapter: usize, observed: &Self) {
        if let Some(source) = observed.0.get(&chapter) {
            let target = self.0.entry(chapter).or_default();
            merge_bits(&mut target.generated, &source.generated);
            merge_bits(&mut target.aligned, &source.aligned);
        }
    }
}

/// Completed playback indexed by source sentence, independent of PCM storage.
#[derive(Clone, Default)]
pub struct PlayedAudio(BTreeMap<usize, Vec<u64>>);

impl PlayedAudio {
    pub fn mark(&mut self, chapter: usize, sentence: usize) {
        mark(self.0.entry(chapter).or_default(), sentence);
    }

    pub fn merge_chapter(&mut self, chapter: usize, observed: &Self) -> bool {
        let Some(source) = observed.0.get(&chapter) else { return false; };
        let target = self.0.entry(chapter).or_default();
        merge_bits(target, source)
    }

    pub fn tts_count(
        &self, chapter: usize, range: Range<usize>, active: Option<usize>,
        ready: impl IntoIterator<Item = usize>,
    ) -> usize {
        if range.is_empty() { return 0; }
        let played = self.0.get(&chapter).map_or(&[][..], Vec::as_slice);
        let additional = ready.into_iter().chain(active).filter(|sentence| {
            range.contains(sentence)
                && played.get(sentence / 64).is_none_or(|word| word & (1 << (sentence % 64)) == 0)
        }).collect::<BTreeSet<_>>();
        count_before(played, range.end) - count_before(played, range.start) + additional.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_distinct_generated_and_aligned_sentences_with_clipped_ranges() {
        let mut history = PreparationHistory::default();
        for (chapter, sentence, aligned) in [(1, 0, true), (1, 63, false), (1, 64, true), (1, 64, true), (2, 64, true)] {
            history.mark(chapter, sentence, aligned);
        }
        assert_eq!(history.counts(1, 0, 65), (3, 2));
        assert_eq!(history.counts(1, 1, 64), (1, 0));
        assert_eq!(history.counts(1, 64, 65), (1, 1));
        assert_eq!(history.counts(1, 65, 1), (0, 0));
        assert_eq!(history.counts(2, 0, 65), (1, 1));
        assert_eq!(history.counts(3, 0, 65), (0, 0));
        assert!(history.is_aligned(1, 64));
        assert!(!history.is_aligned(1, 63));
        assert!(!history.is_aligned(3, 64));
    }

    #[test]
    fn visible_generated_ranges_merge_words_and_clip_the_suppressed_title() {
        let mut from_preload = PreparationHistory::default();
        for sentence in 0..69 { from_preload.mark(2, sentence, false); }
        from_preload.mark(2, 140, false);
        let mut from_playback = PreparationHistory::default();
        for sentence in 69..129 { from_playback.mark(2, sentence, true); }
        from_playback.mark(1, 0, false);
        from_preload.merge_chapter(2, &from_playback);
        assert_eq!(from_preload.generated_ranges(2, 1..141), vec![0..128, 139..140]);
        assert_eq!(from_preload.generated_ranges(2, 63..65), vec![0..2]);
        assert!(from_preload.generated_ranges(2, 64..64).is_empty());
        assert!(from_preload.generated_ranges(1, 0..141).is_empty());
    }

    #[test]
    fn tts_counts_distinct_played_active_and_ready_sentences_across_seeks() {
        let mut prior = PlayedAudio::default();
        prior.mark(0, 1);
        prior.mark(0, 64);
        prior.mark(1, 63);
        let mut played = PlayedAudio::default();
        assert!(played.merge_chapter(0, &prior));
        assert!(!played.merge_chapter(0, &prior));
        assert_eq!(played.tts_count(0, 1..68, Some(65), [0, 64, 65, 66, 66, 68]), 4);
        assert_eq!(played.tts_count(0, 1..68, None, []), 2);
        assert_eq!(played.tts_count(1, 1..68, None, []), 0);
    }
}
