//! Sky cache inventory must match both generation speed and alignment mode.
pub fn matches<K: PartialEq>(active_speed: u32, active_alignment: Option<Option<&K>>,
    cached_speed: u32, cached_alignment: Option<&K>) -> bool {
    active_speed == cached_speed && match active_alignment {
        Some(expected) => expected == cached_alignment,
        None => false,
    }
}

/// Only a known missing timing model may turn a warning into reusable,
/// explicitly unaligned audio. A failed present model or failed alignment
/// must not be silently treated as the same mode.
pub fn cache_missing_timing(precise: bool, model_missing: bool, aligner_ready: bool,
    words: usize) -> bool {
    precise && model_missing && !aligner_ready && words == 0
}

/// A deterministic transcript rejection can retain its audio under the exact
/// active alignment identity, provided the hit keeps the sentence warning.
pub fn cache_unsupported_transcript(precise: bool, aligner_ready: bool, rejected: bool, words: usize) -> bool {
    precise && aligner_ready && rejected && words == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excludes_unknown_alignment_wrong_model_and_wrong_speed() {
        assert!(matches(100, Some(Some(&7)), 100, Some(&7)));
        assert!(!matches(100, Some(Some(&7)), 125, Some(&7)));
        assert!(!matches(100, Some(Some(&7)), 100, Some(&8)));
        assert!(!matches(100, Some(Some(&7)), 100, None));
        assert!(!matches(100, None::<Option<&i32>>, 100, None));
        assert!(matches(100, Some(None::<&i32>), 100, None));
        assert!(!matches(100, Some(None::<&i32>), 100, Some(&7)));
    }
    #[test]
    fn unaligned_fallback_requires_a_known_missing_model() {
        assert!(cache_missing_timing(true, true, false, 0));
        assert!(!cache_missing_timing(false, true, false, 0));
        assert!(!cache_missing_timing(true, false, false, 0));
        assert!(!cache_missing_timing(true, true, true, 0));
        assert!(!cache_missing_timing(true, true, false, 1));
    }
    #[test]
    fn unsupported_transcript_requires_exact_active_alignment_and_no_words() {
        assert!(cache_unsupported_transcript(true, true, true, 0));
        assert!(!cache_unsupported_transcript(false, true, true, 0));
        assert!(!cache_unsupported_transcript(true, false, true, 0));
        assert!(!cache_unsupported_transcript(true, true, false, 0));
        assert!(!cache_unsupported_transcript(true, true, true, 1));
    }
}
