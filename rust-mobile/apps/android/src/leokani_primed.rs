//! Benchmark-only safeguards for grouping two adjacent Leokani sentences.
//! The caller must synthesize the first sentence independently at every start
//! or seek, and may use this module only after that initial sentence.
use reader_tts::{
    chunking::{Chunk, SentencePlaybackRange, sentence_playback_ranges},
    leokani::{LeokaniAudio, WordTiming, is_grapheme_range, map_words},
};
use std::ops::Range;

#[derive(Clone, Copy, Debug)]
pub struct SentenceInfo<'a> {
    pub text: &'a str,
    pub chapter: usize,
    pub sentence: usize,
    pub source_offset: usize,
    pub paragraph: bool,
    pub block_start: bool,
    pub block_end: bool,
    pub image_before: bool,
    /// The original chapter body confirms exactly one space between the
    /// validated source spans. Missing or stale offsets must be false.
    pub verified_space_before: bool,
}

#[derive(Clone, Copy)]
pub struct BodySpan<'a> {
    pub text: &'a str,
    /// UTF-8 offsets in the body with its synthetic title prepended.
    pub start: usize,
    pub end: usize,
}

/// Verify the original body text, not just optional block flags. Both the
/// current and legacy import formats prepend a title followed by either
/// `\n\n` or `.\n\n`; accepting both offsets is safe only if both sentence
/// spans match the actual body and the separator is exactly one ASCII space.
pub fn verified_body_space(
    body: &str,
    title_len: usize,
    first: BodySpan<'_>,
    next: BodySpan<'_>,
) -> bool {
    if first.end.checked_add(1) != Some(next.start) {
        return false;
    }
    [2usize, 3].into_iter().any(|suffix| {
        let Some(prefix) = title_len.checked_add(suffix) else {
            return false;
        };
        let (Some(a), Some(b), Some(c), Some(d)) = (
            first.start.checked_sub(prefix),
            first.end.checked_sub(prefix),
            next.start.checked_sub(prefix),
            next.end.checked_sub(prefix),
        ) else {
            return false;
        };
        body.get(a..b) == Some(first.text)
            && body.get(c..d) == Some(next.text)
            && body.get(b..c) == Some(" ")
    })
}

/// The first sentence of each new playback/chapter stays independent.
/// A failed pair defers its second sentence and forces it to be independent.
#[derive(Default)]
pub struct Priming {
    chapter: Option<usize>,
}
impl Priming {
    pub fn may_group(&mut self, chapter: usize, was_deferred: bool) -> bool {
        let result = !was_deferred && self.chapter == Some(chapter);
        self.chapter = Some(chapter);
        result
    }
}

/// Require paragraph metadata and a verified single-space body separator;
/// never knowingly cross an image, block or chapter. Missing formatting fails
/// closed, but flattened legacy content can conceal an original block break.
pub fn eligible(first: SentenceInfo<'_>, next: SentenceInfo<'_>) -> bool {
    first.paragraph
        && next.paragraph
        && !first.block_end
        && !next.block_start
        && !next.image_before
        && next.verified_space_before
        && first.chapter == next.chapter
        && first.sentence.checked_add(1) == Some(next.sentence)
        && first
            .source_offset
            .checked_add(first.text.len())
            .and_then(|n| n.checked_add(1))
            == Some(next.source_offset)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Segment {
    pub chapter: usize,
    pub sentence: usize,
    /// Chunk-relative PCM, split without changing samples.
    pub samples: Range<usize>,
    /// Chapter-relative UTF-8 source ranges and segment-relative samples.
    pub words: Vec<WordTiming>,
}

/// Validate all word provenance before returning any queued output. A caller
/// must discard the grouped audio and synthesize the pair separately on error.
/// Sentence boundaries use model-derived first-word onsets and are not an
/// acoustic-quality guarantee.
pub fn split_pair(
    first: SentenceInfo<'_>,
    second: SentenceInfo<'_>,
    chunk: &Chunk,
    audio: &LeokaniAudio,
) -> Result<[Segment; 2], &'static str> {
    if !eligible(first, second)
        || chunk.sentences.len() != 2
        || audio.pcm.is_empty()
        || audio.pcm.len() > 24_000 * 20
        || audio.pcm.iter().any(|sample| !sample.is_finite())
    {
        return Err("pair is not safely groupable");
    }
    for (info, span) in [first, second].iter().zip(&chunk.sentences) {
        let trimmed = info.text.trim();
        let start = info
            .source_offset
            .checked_add(info.text.len() - info.text.trim_start().len())
            .ok_or("source overflow")?;
        let end = start.checked_add(trimmed.len()).ok_or("source overflow")?;
        if span.source_bytes != (start..end) {
            return Err("sentence source mismatch");
        }
    }
    let words = map_words(
        audio
            .token_timings
            .as_ref()
            .ok_or("missing model durations")?,
        chunk.words.as_ref().ok_or("missing word provenance")?,
    )
    .map_err(|_| "invalid word timing")?;
    let ranges = sentence_playback_ranges(chunk, &words, audio.pcm.len())
        .map_err(|_| "incomplete sentence timing")?;
    let build =
        |info: SentenceInfo<'_>, range: &SentencePlaybackRange| -> Result<Segment, &'static str> {
            let mut segment_words = Vec::new();
            for word in &words {
                if range.source_bytes.start <= word.source_bytes.start
                    && word.source_bytes.end <= range.source_bytes.end
                {
                    let local_source_start = word
                        .source_bytes
                        .start
                        .checked_sub(info.source_offset)
                        .ok_or("source underflow")?;
                    let local_source_end = word
                        .source_bytes
                        .end
                        .checked_sub(info.source_offset)
                        .ok_or("source underflow")?;
                    if !is_grapheme_range(info.text, &(local_source_start..local_source_end))
                        || word.samples.start < range.samples.start
                        || word.samples.end > range.samples.end
                    {
                        return Err("word outside segment");
                    }
                    segment_words.push(WordTiming {
                        source_bytes: word.source_bytes.clone(),
                        samples: word.samples.start - range.samples.start
                            ..word.samples.end - range.samples.start,
                    });
                }
            }
            if segment_words.is_empty() {
                return Err("sentence has no mapped words");
            }
            Ok(Segment {
                chapter: info.chapter,
                sentence: info.sentence,
                samples: range.samples.clone(),
                words: segment_words,
            })
        };
    Ok([build(first, &ranges[0])?, build(second, &ranges[1])?])
}
