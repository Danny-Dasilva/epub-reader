//! Validate converted word timings before display or reuse.
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

pub fn valid(sentence: &str, source_offset: usize, frames: usize,
    words: impl IntoIterator<Item = (Range<usize>, u64, u64)>) -> bool {
    valid_after(sentence, source_offset, frames, source_offset, words)
}

/// Like `valid`, but also rejects a streamed chunk that would move the
/// highlight backward into text already mapped by a preceding chunk.
pub fn valid_after(sentence: &str, source_offset: usize, frames: usize, prior_source_end: usize,
    words: impl IntoIterator<Item = (Range<usize>, u64, u64)>) -> bool {
    // ASCII without CRLF has one-byte graphemes. For other text compute
    // boundaries once; UTF-8 boundaries alone can split combining marks,
    // emoji sequences or CRLF and would paint part of a visible character.
    let graphemes = (!sentence.is_ascii() || sentence.contains("\r\n")).then(|| {
        sentence.grapheme_indices(true).map(|(offset, _)| offset)
            .chain(std::iter::once(sentence.len())).collect::<Vec<_>>()
    });
    let mut previous_end = 0;
    let Some(mut previous_source_end) = prior_source_end.checked_sub(source_offset) else { return false; };
    let mut any = false;
    for (source, start, end) in words {
        let (Some(a), Some(b)) = (source.start.checked_sub(source_offset), source.end.checked_sub(source_offset)) else { return false; };
        if a >= b || a < previous_source_end || b > sentence.len() || !sentence.is_char_boundary(a) || !sentence.is_char_boundary(b)
            || graphemes.as_ref().is_some_and(|boundaries| boundaries.binary_search(&a).is_err() || boundaries.binary_search(&b).is_err())
            || start >= end || end > frames as u64 || start < previous_end { return false; }
        any = true;
        previous_end = end;
        previous_source_end = b;
    }
    any
}

/// Explicitly unaligned audio must carry no timings; aligned entries must
/// carry valid, nonempty ranges. Never infer timing from an empty list.
pub fn valid_for_cache(sentence: &str, source_offset: usize, frames: usize, unaligned: bool,
    words: impl IntoIterator<Item = (Range<usize>, u64, u64)>) -> bool {
    let mut words = words.into_iter().peekable();
    if unaligned { words.peek().is_none() } else { valid(sentence, source_offset, frames, words) }
}

/// Match the output transport's rejection of empty or non-finite audio before
/// retaining it for a later seek.
#[cfg(any(test, all(feature = "reader-sentence-cache", any(not(feature = "benchmark"), feature = "benchmark-sentence-cache"))))]
pub fn valid_pcm(pcm: &[f32]) -> bool {
    !pcm.is_empty() && pcm.iter().all(|sample| sample.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_real_in_range_unicode_boundaries_and_ordered_frames() {
        let good = [(10..12, 0, 5), (13..17, 5, 10)];
        assert!(valid("é test", 10, 10, good));
        assert!(!valid("é test", 10, 10, [(11..12, 0, 5)]));
        assert!(!valid("é test", 10, 10, [(10..12, 0, 11)]));
        assert!(!valid("é test", 10, 10, [(10..12, 0, 6), (13..17, 5, 10)]));
        assert!(!valid("é test", 10, 10, [(9..12, 0, 5)]));
        assert!(!valid("é test", 10, 10, [(13..17, 0, 5), (10..12, 5, 10)]));
        assert!(!valid("é test", 10, 10, [(13..17, 0, 5), (13..17, 5, 10)]));
        assert!(!valid("é test", 10, 10, []));
    }
    #[test]
    fn rejects_marks_that_split_graphemes_and_preserves_full_ranges() {
        let sentence = "e\u{301} 👩\u{200d}💻\r\nnext";
        let emoji_end = 4 + "👩\u{200d}💻".len();
        assert!(valid(sentence, 10, 20, [(10..13, 0, 5), (14..10 + emoji_end, 5, 10)]));
        assert!(!valid(sentence, 10, 20, [(10..11, 0, 5)]));
        assert!(!valid(sentence, 10, 20, [(14..18, 0, 5)]));
        assert!(!valid(sentence, 10, 20, [(10 + emoji_end..11 + emoji_end, 0, 5)]));
        assert!(valid_after(sentence, 10, 10, 13, [(14..10 + emoji_end, 0, 10)]));
    }
    #[test]
    fn streamed_chunks_cannot_move_backward_or_repeat_source_text() {
        assert!(valid_after("one two", 10, 10, 13, [(14..17, 0, 10)]));
        assert!(!valid_after("one two", 10, 10, 15, [(14..17, 0, 10)]));
        assert!(!valid_after("one two", 10, 10, 9, [(14..17, 0, 10)]));
    }
    #[test]
    fn invalid_samples_are_never_eligible_for_reuse() {
        assert!(valid_pcm(&[0.0, -1.0, 1.0]));
        assert!(!valid_pcm(&[]));
        assert!(!valid_pcm(&[0.0, f32::NAN]));
        assert!(!valid_pcm(&[f32::INFINITY]));
        assert!(!valid_pcm(&[f32::NEG_INFINITY]));
    }
    #[test]
    fn cache_requires_empty_timing_only_for_explicitly_unaligned_audio() {
        assert!(valid_for_cache("word", 0, 10, true, []));
        assert!(!valid_for_cache("word", 0, 10, false, []));
        assert!(!valid_for_cache("word", 0, 10, true, [(0..4, 0, 10)]));
        assert!(valid_for_cache("word", 0, 10, false, [(0..4, 0, 10)]));
    }
}
