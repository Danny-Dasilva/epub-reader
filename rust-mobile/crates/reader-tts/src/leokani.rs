//! Leokani ONNX decoder. Input is Kokoro-style phonemes, not raw text.
//! The frontend must provide normalized, context-sensitive phonemes separately.
use ort::{session::Session, value::Tensor};
pub use ort::session::run_options::RunOptions;
use rustfft::{Fft, FftPlanner, num_complex::Complex};
use std::{collections::HashMap, error::Error, path::Path, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const FFT: usize = 1024;
const HOP: usize = 300;
const PAD: usize = (FFT - HOP) / 2;

/// A model-token interval on the generated PCM timeline. `phonemes` is a
/// byte range in the exact input phoneme string, not a source-book word range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenTiming {
    pub phonemes: std::ops::Range<usize>,
    pub samples: std::ops::Range<usize>,
}

/// Validate model-reported durations before deriving PCM offsets. Corrupt
/// tensors must not wrap a frame count into a plausible-looking timeline.
fn token_timings_from_durations(
    ranges: Vec<std::ops::Range<usize>>,
    durations: &[i64],
    frames: usize,
) -> Result<Vec<TokenTiming>> {
    if ranges.len().checked_add(2) != Some(durations.len()) {
        return Err("duration output does not match model tokens or output frames".into());
    }
    let total = durations.iter().try_fold(0usize, |sum, duration| {
        let duration = usize::try_from(*duration).map_err(|_| "invalid model token duration")?;
        sum.checked_add(duration).ok_or("model token duration sum overflow")
    })?;
    if total != frames {
        return Err("duration output does not match model tokens or output frames".into());
    }
    let mut cursor = usize::try_from(durations[0])?.checked_mul(HOP)
        .ok_or("model token sample offset overflow")?;
    let mut timings = Vec::with_capacity(ranges.len());
    for (phonemes, duration) in ranges.into_iter().zip(&durations[1..durations.len() - 1]) {
        let duration = usize::try_from(*duration)?.checked_mul(HOP)
            .ok_or("model token sample offset overflow")?;
        let end = cursor.checked_add(duration).ok_or("model token sample offset overflow")?;
        timings.push(TokenTiming { phonemes, samples: cursor..end });
        cursor = end;
    }
    Ok(timings)
}

// At a given sample, overlap-add visits windows from the oldest frame to
// the newest. Keep the same accumulation order to preserve the PCM.
fn window_energy(window: &[f32], positions: impl Iterator<Item = usize>) -> f32 {
    positions.fold(0., |energy, position| {
        let weight = window[position];
        energy + weight * weight
    })
}

/// Interior samples see the same overlapping windows every hop. The edges
/// use only the frames actually present. Normalize the existing output in
/// place and remove padding after proving that every returned sample is finite.
fn normalize_pcm(audio: &mut Vec<f32>, frames: usize, window: &[f32], interior_energy: &[f32; HOP]) -> Result<()> {
    let end = audio.len() - PAD;
    for (index, sample) in audio[PAD..end].iter_mut().enumerate() {
        let position = index + PAD;
        let energy = if (FFT - HOP..frames * HOP).contains(&position) {
            interior_energy[position % HOP]
        } else {
            let first = position.saturating_sub(FFT - 1).div_ceil(HOP);
            let last = (position / HOP).min(frames - 1);
            window_energy(window, (first..=last).map(|frame| position - frame * HOP))
        };
        *sample /= energy.max(1e-11);
        if !sample.is_finite() { return Err("model produced non-finite audio".into()); }
    }
    audio.copy_within(PAD..end, 0);
    audio.truncate(end - PAD);
    Ok(())
}

/// Explicit provenance supplied by the text normalizer/G2P frontend. Both
/// ranges are UTF-8 byte offsets in their respective input strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordMapping {
    pub source_bytes: std::ops::Range<usize>,
    pub phoneme_bytes: std::ops::Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordTiming {
    pub source_bytes: std::ops::Range<usize>,
    pub samples: std::ops::Range<usize>,
}

/// Whether a nonempty byte range covers complete user-visible graphemes.
/// UTF-8 character boundaries alone can split combining marks or emoji.
pub fn is_grapheme_range(text: &str, range: &std::ops::Range<usize>) -> bool {
    if range.start >= range.end || range.end > text.len()
        || !text.is_char_boundary(range.start) || !text.is_char_boundary(range.end) {
        return false;
    }
    if text.is_ascii() && !text.contains("\r\n") { return true; }
    let mut boundaries = text.grapheme_indices(true).map(|(offset, _)| offset).chain(std::iter::once(text.len()));
    boundaries.any(|offset| offset == range.start)
        && boundaries.any(|offset| offset == range.end)
}

/// Complete source groups that could be mapped, plus the number omitted.
/// Several spoken words can share one original source range (for example, a
/// currency expansion). Such a group is emitted only when every member maps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartialWordTimings {
    pub words: Vec<WordTiming>,
    pub omitted_source_ranges: usize,
}

/// Retain individually complete word timings when another source word has an
/// unsupported token. This validates the complete token/mapping sequence
/// before emitting anything; malformed ordering or source boundaries are hard
/// errors. An omitted or zero-duration pronunciation suppresses its entire
/// source group. No missing range or duration is interpolated.
pub fn map_words_partial(
    source_text: &str,
    phonemes: &str,
    sample_count: usize,
    tokens: &[TokenTiming],
    words: &[WordMapping],
) -> Result<PartialWordTimings> {
    if sample_count == 0 || words.is_empty() {
        return Err("empty PCM or word mapping".into());
    }
    let mut previous_phoneme_end = 0;
    let mut previous_sample_end = 0;
    for token in tokens {
        if token.phonemes.is_empty()
            || token.phonemes.start < previous_phoneme_end
            || token.phonemes.end > phonemes.len()
            || !phonemes.is_char_boundary(token.phonemes.start)
            || !phonemes.is_char_boundary(token.phonemes.end)
            || token.samples.start > token.samples.end
            || token.samples.start < previous_sample_end
            || token.samples.end > sample_count
        {
            return Err("invalid or unordered token timing".into());
        }
        previous_phoneme_end = token.phonemes.end;
        previous_sample_end = token.samples.end;
    }
    let mut previous_phoneme_end = 0;
    let mut previous_source: Option<&std::ops::Range<usize>> = None;
    for word in words {
        if word.source_bytes.is_empty()
            || word.source_bytes.end > source_text.len()
            || !source_text.is_char_boundary(word.source_bytes.start)
            || !source_text.is_char_boundary(word.source_bytes.end)
            || word.phoneme_bytes.is_empty()
            || word.phoneme_bytes.start < previous_phoneme_end
            || word.phoneme_bytes.end > phonemes.len()
            || !phonemes.is_char_boundary(word.phoneme_bytes.start)
            || !phonemes.is_char_boundary(word.phoneme_bytes.end)
            || previous_source.is_some_and(|prev| {
                *prev != word.source_bytes && word.source_bytes.start < prev.end
            })
        {
            return Err("invalid or unordered source word mapping".into());
        }
        previous_phoneme_end = word.phoneme_bytes.end;
        previous_source = Some(&word.source_bytes);
    }

    let mut result = PartialWordTimings {
        words: Vec::new(),
        omitted_source_ranges: 0,
    };
    // A UTF-8 character boundary can still bisect a user-visible grapheme,
    // e.g. between `e` and its combining accent. Never paint a partial
    // grapheme; retain other independently mapped source groups. ASCII text
    // without CRLF needs no allocation because each byte is a boundary.
    let grapheme_starts = (!source_text.is_ascii() || source_text.contains("\r\n")).then(|| {
        let mut starts: Vec<_> = source_text.grapheme_indices(true).map(|(i, _)| i).collect();
        starts.push(source_text.len());
        starts
    });
    let mut start = 0;
    let mut token_start = 0;
    while start < words.len() {
        let source = &words[start].source_bytes;
        let mut end = start + 1;
        while end < words.len() && words[end].source_bytes == *source {
            end += 1;
        }
        if grapheme_starts.as_ref().is_some_and(|starts| {
            starts.binary_search(&source.start).is_err() || starts.binary_search(&source.end).is_err()
        }) {
            result.omitted_source_ranges += 1;
            start = end;
            continue;
        }
        let mut group_start = None;
        let mut group_end = None;
        let mut complete = true;
        for word in &words[start..end] {
            let mut expected = word.phoneme_bytes.start;
            let mut found = false;
            // Both sequences were checked for monotonic non-overlap. Advance
            // only past tokens ending before this word, then stop at its end;
            // a token crossing a word boundary must still be rejected below.
            while token_start < tokens.len()
                && tokens[token_start].phonemes.end <= word.phoneme_bytes.start
            {
                token_start += 1;
            }
            for token in tokens[token_start..]
                .iter()
                .take_while(|token| token.phonemes.start < word.phoneme_bytes.end)
            {
                if token.phonemes.start != expected
                    || token.phonemes.end > word.phoneme_bytes.end
                    || token.samples.is_empty()
                {
                    complete = false;
                    break;
                }
                found = true;
                expected = token.phonemes.end;
                group_start.get_or_insert(token.samples.start);
                group_end = Some(token.samples.end);
            }
            if !found || expected != word.phoneme_bytes.end {
                complete = false;
            }
            if !complete {
                break;
            }
        }
        if complete {
            let start_sample = group_start.expect("complete group has a token");
            let end_sample = group_end.expect("complete group has a token");
            result.words.push(WordTiming {
                source_bytes: source.clone(),
                samples: start_sample..end_sample,
            });
        } else {
            result.omitted_source_ranges += 1;
        }
        start = end;
    }
    Ok(result)
}

/// Map only words whose phoneme bytes are fully covered by valid tokens. The
/// tokenizer deliberately omits unknown graphemes to match the model frontend;
/// a partial pronunciation must not be presented as a complete word timing.
/// No proportional estimate is substituted
/// for unmapped or absent words; errors force the caller to preserve provenance.
/// Adjacent spoken words from one normalized source span are merged so an amount
/// such as `$12.50` remains highlighted through its whole spoken expansion.
pub fn map_words(tokens: &[TokenTiming], words: &[WordMapping]) -> Result<Vec<WordTiming>> {
    let mut previous_token_end = 0;
    let mut previous_sample_end = 0;
    for token in tokens {
        if token.phonemes.is_empty()
            || token.phonemes.start < previous_token_end
            || token.samples.start < previous_sample_end
        {
            return Err("token timings must be ordered and non-overlapping".into());
        }
        previous_token_end = token.phonemes.end;
        previous_sample_end = token.samples.end;
    }
    let mut output: Vec<WordTiming> = Vec::with_capacity(words.len());
    let mut previous_phoneme_end = 0;
    let mut previous_source_end = 0;
    for word in words {
        let same_source = output
            .last()
            .is_some_and(|entry| entry.source_bytes == word.source_bytes);
        if word.phoneme_bytes.start < previous_phoneme_end
            || (word.source_bytes.start < previous_source_end && !same_source)
            || word.phoneme_bytes.is_empty()
            || word.source_bytes.is_empty()
        {
            return Err("word mappings must be ordered, non-overlapping, and non-empty".into());
        }
        let overlapping: Vec<_> = tokens
            .iter()
            .filter(|token| {
                token.phonemes.start < word.phoneme_bytes.end
                    && token.phonemes.end > word.phoneme_bytes.start
            })
            .collect();
        if overlapping.is_empty()
            || overlapping.iter().any(|token| {
                token.phonemes.start < word.phoneme_bytes.start
                    || token.phonemes.end > word.phoneme_bytes.end
                    || token.samples.is_empty()
            })
        {
            return Err("word mapping has no token or cuts a phoneme token".into());
        }
        let mut next = word.phoneme_bytes.start;
        for token in &overlapping {
            if token.phonemes.start != next {
                return Err("word pronunciation includes unsupported phonemes".into());
            }
            next = token.phonemes.end;
        }
        if next != word.phoneme_bytes.end {
            return Err("word pronunciation includes unsupported phonemes".into());
        }
        let interval = overlapping[0].samples.start..overlapping[overlapping.len() - 1].samples.end;
        if same_source {
            output.last_mut().unwrap().samples.end = interval.end;
        } else {
            output.push(WordTiming {
                source_bytes: word.source_bytes.clone(),
                samples: interval,
            });
        }
        previous_phoneme_end = word.phoneme_bytes.end;
        previous_source_end = word.source_bytes.end;
    }
    Ok(output)
}

pub struct LeokaniAudio {
    pub pcm: Vec<f32>,
    /// Present only for the explicitly instrumented model. These are model
    /// frame assignments, not independently verified acoustic word boundaries.
    pub token_timings: Option<Vec<TokenTiming>>,
}

/// A generated sentence and only those source-word intervals justified by the
/// frontend provenance and model timings. Incomplete mappings stay explicit.
pub struct MappedSentence {
    pub pcm: Vec<f32>,
    pub words: Option<Vec<WordTiming>>,
    pub incomplete: bool,
}

pub fn map_generated_sentence(source: &str, phonemized: &crate::espeak::Phonemized,
    audio: LeokaniAudio) -> MappedSentence {
    let (words, incomplete) = match (&audio.token_timings, &phonemized.provenance) {
        (Some(tokens), Some(words)) => match map_words_partial(
            source, &phonemized.phonemes, audio.pcm.len(), tokens, words,
        ) {
            Ok(mapped) => (Some(mapped.words), !phonemized.provenance_complete || mapped.omitted_source_ranges > 0),
            Err(_) => (None, true),
        },
        _ => (None, true),
    };
    MappedSentence { pcm: audio.pcm, words, incomplete }
}

/// Find contiguous, grapheme-safe chunks without cutting a mapped word.
/// Punctuation is preferred over an arbitrary word boundary when it falls in
/// the latter half of the available model context. No bytes are removed.
fn phoneme_chunks(
    phonemes: &str,
    vocab: &HashMap<String, i64>,
    mappings: &[WordMapping],
) -> Result<Vec<std::ops::Range<usize>>> {
    let mut previous_end = 0;
    for word in mappings {
        let range = &word.phoneme_bytes;
        if range.is_empty()
            || range.start < previous_end
            || range.end > phonemes.len()
            || !phonemes.is_char_boundary(range.start)
            || !phonemes.is_char_boundary(range.end)
        {
            return Err("invalid or unordered phoneme mapping".into());
        }
        previous_end = range.end;
    }
    let mut candidates = Vec::new();
    let mut tokens = 0usize;
    let mut mapping_index = 0usize;
    let mut last_non_space = None;
    for (offset, grapheme) in phonemes.grapheme_indices(true) {
        tokens += usize::from(vocab.contains_key(grapheme));
        let end = offset + grapheme.len();
        if grapheme.chars().all(char::is_whitespace) {
            while mapping_index < mappings.len() && mappings[mapping_index].phoneme_bytes.end <= end
            {
                mapping_index += 1;
            }
            let inside_word = mappings.get(mapping_index).is_some_and(|mapping| {
                mapping.phoneme_bytes.start < end && end < mapping.phoneme_bytes.end
            });
            // Expansions may map several spoken words to one displayed
            // range. Cutting between them would let a chunk emit only part of
            // that group as a supposedly complete highlight.
            let inside_source_group = mapping_index > 0
                && mappings.get(mapping_index).is_some_and(|next| {
                    mappings[mapping_index - 1].source_bytes == next.source_bytes
                });
            if !inside_word && !inside_source_group {
                let punctuation = last_non_space
                    .is_some_and(|c| matches!(c, ',' | ';' | ':' | '.' | '!' | '?' | '—'));
                candidates.push((end, tokens, punctuation));
            }
        } else {
            last_non_space = grapheme.chars().last();
        }
    }
    if tokens == 0 {
        return Err("no recognized phonemes".into());
    }
    let mut chunks = Vec::new();
    let (mut start, mut start_tokens, mut candidate_index) = (0, 0, 0);
    while tokens - start_tokens > 400 {
        let mut latest = None;
        let mut punctuation = None;
        while candidate_index < candidates.len() {
            let (end, count, is_punctuation) = candidates[candidate_index];
            if count - start_tokens > 400 {
                break;
            }
            if end > start && count > start_tokens {
                latest = Some((end, count));
                if is_punctuation && count - start_tokens >= 200 {
                    punctuation = Some((end, count));
                }
            }
            candidate_index += 1;
        }
        let (end, count) = punctuation
            .or(latest)
            .ok_or("phoneme phrase has no safe word boundary within 400 tokens")?;
        chunks.push(start..end);
        start = end;
        start_tokens = count;
        // Punctuation preference can select an earlier candidate; reconsider
        // later candidates in the next chunk.
        candidate_index = candidates.partition_point(|(end, _, _)| *end <= start);
    }
    if tokens == start_tokens {
        // Preserve trailing unknown graphemes without making a tokenless call.
        if let Some(last) = chunks.last_mut() {
            last.end = phonemes.len();
        }
    } else {
        chunks.push(start..phonemes.len());
    }
    Ok(chunks)
}

/// A deliberately conservative separator set. Anything else must be inside
/// a supplied word range before a long utterance may be split.
fn is_unmapped_separator(grapheme: &str) -> bool {
    grapheme.chars().all(|c| {
        c.is_whitespace()
            || c.is_ascii_punctuation()
            || matches!(c, '—' | '–' | '‘' | '’' | '“' | '”' | '…')
    })
}

fn validate_chunk_provenance(source: &str, phonemes: &str, mappings: &[WordMapping]) -> Result<()> {
    if mappings.is_empty() {
        return Err("long phrase requires complete word provenance".into());
    }
    let mut previous_source: Option<&std::ops::Range<usize>> = None;
    let mut previous_phoneme_end = 0;
    for word in mappings {
        let source_range = &word.source_bytes;
        let phoneme_range = &word.phoneme_bytes;
        if source_range.is_empty()
            || source_range.end > source.len()
            || !source.is_char_boundary(source_range.start)
            || !source.is_char_boundary(source_range.end)
            || previous_source.is_some_and(|p| *p != *source_range && source_range.start < p.end)
            || phoneme_range.is_empty()
            || phoneme_range.start < previous_phoneme_end
            || phoneme_range.end > phonemes.len()
            || !phonemes.is_char_boundary(phoneme_range.start)
            || !phonemes.is_char_boundary(phoneme_range.end)
        {
            return Err("invalid or unordered long-phrase provenance".into());
        }
        previous_source = Some(source_range);
        previous_phoneme_end = phoneme_range.end;
    }
    for (text, source_side) in [(source, true), (phonemes, false)] {
        let mut index = 0;
        for (start, grapheme) in text.grapheme_indices(true) {
            let end = start + grapheme.len();
            while index < mappings.len() {
                let range = if source_side {
                    &mappings[index].source_bytes
                } else {
                    &mappings[index].phoneme_bytes
                };
                if range.end > start {
                    break;
                }
                index += 1;
            }
            let covered = mappings.get(index).is_some_and(|word| {
                let range = if source_side {
                    &word.source_bytes
                } else {
                    &word.phoneme_bytes
                };
                range.start <= start && end <= range.end
            });
            if !covered && !is_unmapped_separator(grapheme) {
                return Err("long phrase has incomplete word provenance".into());
            }
        }
    }
    Ok(())
}

/// Plan all cuts before producing audio. If complete provenance cannot be
/// established, cuts are based only on phoneme whitespace and *none* of the
/// resulting chunks may be associated with source word highlights.
fn plan_chunks_with_audio_fallback(
    source: &str,
    phonemes: &str,
    vocab: &HashMap<String, i64>,
    mappings: Option<&[WordMapping]>,
) -> Result<(Vec<std::ops::Range<usize>>, bool)> {
    if let Some(words) = mappings {
        if validate_chunk_provenance(source, phonemes, words).is_ok() {
            if let Ok(chunks) = phoneme_chunks(phonemes, vocab, words) {
                return Ok((chunks, true));
            }
        }
    }
    Ok((phoneme_chunks(phonemes, vocab, &[])?, false))
}

/// One independently synthesized chunk. Its token phoneme offsets are local
/// to `phoneme_bytes`, and sample offsets are local to this chunk's PCM.
pub struct LeokaniStreamChunk {
    pub phoneme_bytes: std::ops::Range<usize>,
    pub start_sample: usize,
    /// Number of chunks still to synthesize after this one.
    pub remaining_chunks: usize,
    pub audio: LeokaniAudio,
}

/// Number of samples delivered and whether the consumer accepted every chunk.
#[derive(Debug, PartialEq, Eq)]
pub struct LeokaniStreamProgress {
    pub samples: usize,
    pub completed: bool,
}

fn stream_chunks<F, G>(
    phonemes: &str,
    chunks: &[std::ops::Range<usize>],
    mut synthesize: F,
    mut emit: G,
) -> Result<LeokaniStreamProgress>
where
    F: FnMut(&str) -> Result<LeokaniAudio>,
    G: FnMut(LeokaniStreamChunk) -> Result<bool>,
{
    let mut samples = 0usize;
    for (index, chunk) in chunks.iter().enumerate() {
        let audio = synthesize(&phonemes[chunk.clone()])?;
        let next = samples
            .checked_add(audio.pcm.len())
            .ok_or("sample offset overflow")?;
        let accepted = emit(LeokaniStreamChunk {
            phoneme_bytes: chunk.clone(),
            start_sample: samples,
            remaining_chunks: chunks.len() - index - 1,
            audio,
        })?;
        samples = next;
        if !accepted {
            return Ok(LeokaniStreamProgress {
                samples,
                completed: false,
            });
        }
    }
    Ok(LeokaniStreamProgress {
        samples,
        completed: true,
    })
}

fn synthesize_chunks<F>(
    phonemes: &str,
    chunks: &[std::ops::Range<usize>],
    mut synthesize: F,
) -> Result<LeokaniAudio>
where
    F: FnMut(&str) -> Result<LeokaniAudio>,
{
    let mut pcm = Vec::new();
    let mut combined = Some(Vec::new());
    for chunk in chunks {
        let audio = synthesize(&phonemes[chunk.clone()])?;
        let sample_offset = pcm.len();
        if let (Some(all), Some(local)) = (&mut combined, audio.token_timings) {
            for token in local {
                if token.phonemes.end > chunk.len()
                    || token.samples.end > audio.pcm.len()
                    || token.phonemes.start > token.phonemes.end
                    || token.samples.start > token.samples.end
                {
                    return Err("invalid chunk token timing".into());
                }
                all.push(TokenTiming {
                    phonemes: (chunk.start + token.phonemes.start)
                        ..(chunk.start + token.phonemes.end),
                    samples: (sample_offset + token.samples.start)
                        ..(sample_offset + token.samples.end),
                });
            }
        } else {
            combined = None;
        }
        pcm.extend(audio.pcm);
    }
    Ok(LeokaniAudio {
        pcm,
        token_timings: combined,
    })
}

/// The int8 graph emits phase in steps of 1/128 radian. Cache the frequent
/// range [-64, 64) in a 128 KiB table and evaluate other values normally.
#[derive(Default)]
struct PhaseCache {
    trig: Vec<Complex<f32>>,
}

impl PhaseCache {
    fn polar(&mut self, magnitude: f32, phase: f32) -> Complex<f32> {
        const HALF_SPAN: i16 = 8_192;
        let scaled = phase * 128.0;
        let tick = scaled as i16;
        // Signed zero and non-grid phases must use their original values.
        if phase == 0.0 || f32::from(tick) != scaled || !(-HALF_SPAN..HALF_SPAN).contains(&tick) {
            return Complex::from_polar(magnitude, phase);
        }
        if self.trig.is_empty() {
            self.trig.resize(usize::from(HALF_SPAN as u16) * 2, Complex::new(f32::NAN, 0.0));
        }
        let trig = &mut self.trig[(tick + HALF_SPAN) as usize];
        if trig.re.is_nan() {
            *trig = Complex::new(phase.cos(), phase.sin());
        }
        Complex::new(magnitude * trig.re, magnitude * trig.im)
    }
}

pub struct Leokani {
    session: Session,
    vocab: HashMap<String, i64>,
    inverse: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    interior_energy: [f32; HOP],
    phase_cache: PhaseCache,
}

/// Match the tokenizer's grapheme-level vocabulary check without changing its
/// existing compatibility behavior of omitting unknown graphemes.
fn has_unsupported_phonemes(vocab: &HashMap<String, i64>, phonemes: &str) -> bool {
    phonemes.graphemes(true).any(|grapheme| !vocab.contains_key(grapheme))
}

impl Leokani {
    pub fn load(model: impl AsRef<Path>, config: impl AsRef<Path>) -> Result<Self> {
        Self::load_reporting(model, config, |_| {})
    }

    pub fn load_reporting(model: impl AsRef<Path>, config: impl AsRef<Path>, report: impl FnMut(crate::LoadStage)) -> Result<Self> {
        Self::load_reporting_with_threads(model, config, 1, report)
    }

    pub fn load_reporting_with_threads(model: impl AsRef<Path>, config: impl AsRef<Path>, threads: usize,
        report: impl FnMut(crate::LoadStage)) -> Result<Self> {
        Self::load_with_session(config, threads, report, |builder| builder.commit_from_file(model))
    }

    pub fn load_graph_reporting_with_threads(model: &[u8], config: impl AsRef<Path>, threads: usize,
        report: impl FnMut(crate::LoadStage)) -> Result<Self> {
        Self::load_with_session(config, threads, report, |builder| builder.commit_from_memory(model))
    }

    fn load_with_session(
        config: impl AsRef<Path>,
        threads: usize,
        mut report: impl FnMut(crate::LoadStage),
        commit: impl FnOnce(ort::session::builder::SessionBuilder) -> ort::Result<Session>,
    ) -> Result<Self> {
        if threads == 0 { return Err("Leokani inference needs at least one thread".into()); }
        report(crate::LoadStage { label: "Loading Leokani vocabulary", completed: 0, total: 2 });
        let config: serde_json::Value = serde_json::from_slice(&std::fs::read(config)?)?;
        let vocab = serde_json::from_value(config["vocab"].clone())?;
        report(crate::LoadStage { label: "Loading Leokani speech model", completed: 1, total: 2 });
        let builder = Session::builder()?.with_intra_threads(threads)?;
        let builder = if threads > 1 { builder.with_intra_op_spinning(false)? } else { builder };
        let session = commit(builder)?;
        let inverse = FftPlanner::<f32>::new().plan_fft_inverse(FFT);
        let window: Vec<_> = (0..FFT)
            .map(|i| 0.5 - 0.5 * (2. * std::f32::consts::PI * i as f32 / FFT as f32).cos())
            .collect();
        let interior_energy = std::array::from_fn(|phase| window_energy(&window, (phase..FFT).step_by(HOP).rev()));
        Ok(Self {
            session,
            vocab,
            inverse,
            window,
            interior_energy,
            phase_cache: PhaseCache::default(),
        })
    }

    pub fn sample_rate(&self) -> u32 {
        24_000
    }

    /// Exact count of the vocabulary tokens that synthesize_phonemes will use,
    /// excluding its two padding tokens. Unknown graphemes are omitted by both.
    pub fn token_count(&self, phonemes: &str) -> usize {
        phonemes
            .graphemes(true)
            .filter(|g| self.vocab.contains_key(*g))
            .count()
    }

    /// Whether synthesis will omit any grapheme in this phoneme sequence.
    /// A caller can warn about possible mispronunciation without changing the
    /// model's historical tokenizer behavior or guessing its audible output.
    pub fn has_unsupported_phonemes(&self, phonemes: &str) -> bool {
        has_unsupported_phonemes(&self.vocab, phonemes)
    }

    /// Experimental long-phrase fallback. Cuts only at safe whitespace and
    /// returns token coordinates on the original input and concatenated PCM.
    /// This collecting helper buffers the whole output and does not establish
    /// complete source provenance; do not use it for unbounded mobile input.
    /// Model context resets at each cut; prosody and audible seams require
    /// listening validation before enabling this in a reader.
    pub fn synthesize_phonemes_chunked(
        &mut self,
        phonemes: &str,
        speed: f32,
        mappings: &[WordMapping],
    ) -> Result<LeokaniAudio> {
        if !speed.is_finite() || speed <= 0. {
            return Err("speed must be positive and finite".into());
        }
        let chunks = phoneme_chunks(phonemes, &self.vocab, mappings)?;
        synthesize_chunks(phonemes, &chunks, |part| {
            self.synthesize_phonemes(part, speed)
        })
    }

    /// Experimental bounded-PCM alternative. If splitting is needed, require
    /// complete source and phoneme word provenance before synthesizing anything.
    /// The callback owns each chunk and returns false to stop after that chunk.
    /// Model-internal allocations and input/chunk metadata are not bounded by
    /// this API. Context resets at cuts; listening validation is still needed.
    /// An inference or callback failure may occur after earlier chunks were
    /// delivered; the caller is responsible for handling partial playback.
    pub fn stream_phonemes_chunked<F>(
        &mut self,
        source: &str,
        phonemes: &str,
        speed: f32,
        mappings: &[WordMapping],
        emit: F,
    ) -> Result<LeokaniStreamProgress>
    where
        F: FnMut(LeokaniStreamChunk) -> Result<bool>,
    {
        if !speed.is_finite() || speed <= 0. {
            return Err("speed must be positive and finite".into());
        }
        let chunks = phoneme_chunks(phonemes, &self.vocab, mappings)?;
        if chunks.len() > 1 {
            validate_chunk_provenance(source, phonemes, mappings)?;
        }
        stream_chunks(
            phonemes,
            &chunks,
            |part| self.synthesize_phonemes(part, speed),
            emit,
        )
    }

    /// Experimental benchmark-only fallback for long phrases whose source
    /// provenance is incomplete or has no safe mapped split. Preserves all
    /// input bytes across whitespace/grapheme-safe chunks, but model context
    /// resets at cuts and may change speech or prosody. The boolean passed to
    /// every callback is false unless complete provenance was validated and
    /// all cuts respect mapped words and shared source groups. If false, the
    /// caller must suppress all source-word highlighting for the phrase.
    /// Planning happens before any output; inference or callback errors can
    /// still occur after earlier chunks were delivered.
    pub fn stream_phonemes_chunked_audio_fallback<F>(
        &mut self,
        source: &str,
        phonemes: &str,
        speed: f32,
        mappings: Option<&[WordMapping]>,
        emit: F,
    ) -> Result<LeokaniStreamProgress>
    where
        F: FnMut(LeokaniStreamChunk, bool) -> Result<bool>,
    {
        self.stream_phonemes_chunked_audio_fallback_with_options(source, phonemes, speed, mappings, None, emit)
    }

    /// Run the same chunk plan with options that can terminate an active ONNX call.
    /// Termination returns an error; callers must discard any earlier chunks.
    pub fn stream_phonemes_chunked_audio_fallback_with_options<F>(
        &mut self, source: &str, phonemes: &str, speed: f32,
        mappings: Option<&[WordMapping]>, options: Option<&RunOptions>, mut emit: F,
    ) -> Result<LeokaniStreamProgress>
    where F: FnMut(LeokaniStreamChunk, bool) -> Result<bool>,
    {
        if !speed.is_finite() || speed <= 0. {
            return Err("speed must be positive and finite".into());
        }
        let (chunks, mapped) = plan_chunks_with_audio_fallback(source, phonemes, &self.vocab, mappings)?;
        stream_chunks(
            phonemes, &chunks,
            |part| self.synthesize_phonemes_with_options(part, speed, options),
            |chunk| emit(chunk, mapped),
        )
    }

    /// Decode one short phrase of model-specific phonemes into PCM.
    /// A maximum of 400 vocabulary tokens matches the upstream limit.
    /// Shared whole-sentence path for playback and chapter preparation.
    /// Long sentences still require the bounded streaming path.
    pub fn synthesize_sentence(&mut self, source: &str, phonemized: &crate::espeak::Phonemized,
        speed: f32) -> Result<MappedSentence> {
        self.synthesize_sentence_with_options(source, phonemized, speed, None)
    }

    /// Use the same sentence synthesis and mapping with cancellable ONNX options.
    pub fn synthesize_sentence_with_options(&mut self, source: &str, phonemized: &crate::espeak::Phonemized,
        speed: f32, options: Option<&RunOptions>) -> Result<MappedSentence> {
        let audio = self.synthesize_phonemes_with_options(&phonemized.phonemes, speed, options)?;
        Ok(map_generated_sentence(source, phonemized, audio))
    }

    pub fn synthesize_phonemes(&mut self, phonemes: &str, speed: f32) -> Result<LeokaniAudio> {
        self.synthesize_phonemes_with_options(phonemes, speed, None)
    }

    fn synthesize_phonemes_with_options(&mut self, phonemes: &str, speed: f32, options: Option<&RunOptions>) -> Result<LeokaniAudio> {
        if !speed.is_finite() || speed <= 0. {
            return Err("speed must be positive and finite".into());
        }
        let mut ids = vec![0i64];
        let mut ranges = Vec::new();
        for (offset, grapheme) in phonemes.grapheme_indices(true) {
            if let Some(id) = self.vocab.get(grapheme) {
                ids.push(*id);
                ranges.push(offset..offset + grapheme.len());
            }
        }
        if ids.len() == 1 {
            return Err("no recognized phonemes".into());
        }
        if ids.len() > 401 {
            return Err("phoneme phrase exceeds 400 tokens; split at a phrase boundary".into());
        }
        ids.push(0);
        let count = ids.len();
        let inputs = ort::inputs![
            "ids" => Tensor::from_array(([1usize, count], ids))?,
            "speed" => Tensor::from_array(([1usize], vec![speed]))?
        ];
        let outputs = match options {
            Some(options) => self.session.run_with_options(inputs, options)?,
            None => self.session.run(inputs)?,
        };
        // Preserve the model's output order while rejecting an incompatible
        // graph rather than panicking on a missing positional output.
        let mut output_values = outputs.values();
        let magnitude = output_values.next().ok_or("speech model did not return magnitude")?;
        let phase_output = output_values.next().ok_or("speech model did not return phase")?;
        let (mag_shape, mag) = magnitude.try_extract_tensor::<f32>()?;
        let (phase_shape, phase) = phase_output.try_extract_tensor::<f32>()?;
        if mag_shape.len() != 3
            || mag_shape[0] != 1
            || mag_shape[1] != (FFT / 2 + 1) as i64
            || phase_shape != mag_shape
        {
            return Err(format!(
                "unexpected spectrum dimensions: magnitude {mag_shape:?}, phase {phase_shape:?}"
            )
            .into());
        }
        let frames = usize::try_from(mag_shape[2])?;
        if frames == 0 {
            return Err("model returned no audio frames".into());
        }
        let token_timings = if let Some(output) = outputs.get("/Mul_18_output_0") {
            let (_, durations) = output.try_extract_tensor::<i64>()?;
            Some(token_timings_from_durations(ranges, durations, frames)?)
        } else {
            None
        };
        let size = (frames - 1).checked_mul(HOP).and_then(|size| size.checked_add(FFT))
            .ok_or("model audio size overflow")?;
        let mut audio = vec![0.0f32; size];
        let mut spectrum = vec![Complex::new(0., 0.); FFT];
        let mut scratch = vec![Complex::new(0., 0.); self.inverse.get_inplace_scratch_len()];
        for frame in 0..frames {
            for bin in 0..=FFT / 2 {
                let index = bin * frames + frame;
                spectrum[bin] = self.phase_cache.polar(mag[index], phase[index]);
            }
            // Real inverse FFT requires conjugate symmetric negative frequency bins.
            for bin in 1..FFT / 2 {
                spectrum[FFT - bin] = spectrum[bin].conj();
            }
            self.inverse.process_with_scratch(&mut spectrum, &mut scratch);
            for i in 0..FFT {
                let at = frame * HOP + i;
                let window = self.window[i];
                audio[at] += spectrum[i].re / FFT as f32 * window;
            }
        }
        normalize_pcm(&mut audio, frames, &self.window, &self.interior_energy)?;
        Ok(LeokaniAudio { pcm: audio, token_timings })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_cache_preserves_polar_values_and_bounds_storage() {
        let mut cache = PhaseCache::default();
        let outside_grid = [-0.0, f32::from_bits(1), 0.1, -70.1, 256.0, -257.0, f32::INFINITY, f32::NAN];
        let phases = (i16::MIN..=i16::MAX).map(|tick| f32::from(tick) / 128.0).chain(outside_grid);
        for phase in phases {
            for magnitude in [0.25, 280.0] {
                let expected = Complex::from_polar(magnitude, phase);
                let actual = cache.polar(magnitude, phase);
                assert_eq!(actual.re.to_bits(), expected.re.to_bits(), "phase {phase}");
                assert_eq!(actual.im.to_bits(), expected.im.to_bits(), "phase {phase}");
            }
        }
        assert_eq!(std::mem::size_of_val(cache.trig.as_slice()), 128 * 1024);
    }

    #[test]
    fn prepared_sentence_keeps_only_proven_word_intervals_and_pcm() {
        let mut phonemized = crate::espeak::Phonemized {
            phonemes: "a b".into(), provenance_complete: true,
            provenance: Some(vec![WordMapping { source_bytes: 0..1, phoneme_bytes: 0..1 },
                WordMapping { source_bytes: 2..3, phoneme_bytes: 2..3 }]),
        };
        let audio = || LeokaniAudio { pcm: vec![0.25; 10], token_timings: Some(vec![
            TokenTiming { phonemes: 0..1, samples: 1..4 },
            TokenTiming { phonemes: 2..3, samples: 5..9 },
        ]) };
        let mapped = map_generated_sentence("a b", &phonemized, audio());
        assert_eq!(mapped.pcm, vec![0.25; 10]);
        assert!(!mapped.incomplete);
        assert_eq!(mapped.words.unwrap(), vec![WordTiming { source_bytes: 0..1, samples: 1..4 },
            WordTiming { source_bytes: 2..3, samples: 5..9 }]);
        phonemized.provenance_complete = false;
        assert!(map_generated_sentence("a b", &phonemized, audio()).incomplete);
        phonemized.provenance.as_mut().unwrap()[1].source_bytes = 2..9;
        let malformed = map_generated_sentence("a b", &phonemized, audio());
        assert!(malformed.incomplete);
        assert!(malformed.words.is_none());
        let missing = map_generated_sentence("a b", &phonemized, LeokaniAudio { pcm: vec![0.; 3], token_timings: None });
        assert!(missing.incomplete);
        assert!(missing.words.is_none());
    }

    #[test]
    fn detects_omitted_graphemes_using_the_same_segmentation_as_tokenization() {
        let vocab: HashMap<String, i64> = [("a", 1), (" ", 2), ("e\u{301}", 3)]
            .into_iter().map(|(key, id)| (key.to_string(), id)).collect();
        assert!(!has_unsupported_phonemes(&vocab, "a e\u{301}"));
        assert!(has_unsupported_phonemes(&vocab, "a ʕ"));
        assert!(has_unsupported_phonemes(&vocab, "a -"));
        assert!(has_unsupported_phonemes(&vocab, "a é"));
        assert!(!has_unsupported_phonemes(&vocab, ""));
    }

    #[test]
    #[ignore = "requires a provisioned ONNX Runtime dynamic library"]
    fn incompatible_speech_model_missing_phase_returns_error() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut engine = Leokani::load(fixture.join("missing-phase.onnx"), fixture.join("minimal-leokani-config.json")).unwrap();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| engine.synthesize_phonemes("a", 1.0)));
        let error = result.expect("incompatible model must not panic").err().expect("missing phase must fail");
        assert_eq!(error.to_string(), "speech model did not return phase");
    }

    #[test]
    fn duration_tensor_validates_before_building_token_timeline() {
        let ranges = vec![0..1, 1..2];
        let expected = vec![
            TokenTiming { phonemes: 0..1, samples: HOP..3 * HOP },
            TokenTiming { phonemes: 1..2, samples: 3 * HOP..3 * HOP },
        ];
        assert_eq!(token_timings_from_durations(ranges.clone(), &[1, 2, 0, 1], 4).unwrap(), expected);
        assert!(token_timings_from_durations(ranges.clone(), &[1, -1, 3, 1], 4).is_err());
        assert!(token_timings_from_durations(ranges.clone(), &[1, 2, 0], 3).is_err());
        assert!(token_timings_from_durations(ranges.clone(), &[1, 2, 0, 1], 5).is_err());
        // This total wrapped to 1 on 64-bit release builds before the fix.
        assert!(token_timings_from_durations(vec![0..1], &[i64::MAX, i64::MAX, 3], 1).is_err());
        // Even a mathematically valid duration total can overflow samples.
        if let Ok(large) = usize::try_from(i64::MAX) {
            assert!(token_timings_from_durations(vec![0..1], &[i64::MAX, 0, 0], large).is_err());
        }
    }

    #[test]
    fn overlap_normalization_preserves_accumulated_window_gains() {
        let window: Vec<_> = (0..FFT)
            .map(|i| 0.5 - 0.5 * (2. * std::f32::consts::PI * i as f32 / FFT as f32).cos())
            .collect();
        let interior_energy = std::array::from_fn(|phase| window_energy(&window, (phase..FFT).step_by(HOP).rev()));
        for frames in [1, 2, 3, 4, 5, 11, 128] {
            let size = (frames - 1) * HOP + FFT;
            let mut audio: Vec<_> = (0..size).map(|i| (i % 31) as f32 / 7. - 2.).collect();
            let mut envelope = vec![0.; size];
            for frame in 0..frames {
                for i in 0..FFT { envelope[frame * HOP + i] += window[i] * window[i]; }
            }
            let expected: Vec<_> = (PAD..size - PAD)
                .map(|i| (audio[i] / envelope[i].max(1e-11)).to_bits()).collect();
            normalize_pcm(&mut audio, frames, &window, &interior_energy).unwrap();
            assert_eq!(audio.iter().map(|sample| sample.to_bits()).collect::<Vec<_>>(), expected, "{frames} frames");
        }
    }

    #[test]
    fn overlap_normalization_rejects_nonfinite_audio_without_returning_partial_pcm() {
        let window = [0.; FFT];
        let interior_energy = [0.; HOP];
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let mut audio = vec![0.; FFT];
            audio[PAD + 2] = bad;
            assert!(normalize_pcm(&mut audio, 1, &window, &interior_energy).is_err());
        }
        let mut quiet = vec![0.; FFT];
        quiet[PAD] = 1e-20;
        normalize_pcm(&mut quiet, 1, &window, &interior_energy).unwrap();
        assert_eq!(quiet[0], 1e-20 / 1e-11);
    }

    #[test]
    fn displayed_ranges_must_cover_complete_graphemes() {
        let text = "e\u{301} 👩\u{200d}💻!\r\n";
        assert!(is_grapheme_range(text, &(0..3)));
        assert!(!is_grapheme_range(text, &(0..1)));
        let emoji = "👩\u{200d}💻";
        assert!(is_grapheme_range(text, &(4..4 + emoji.len())));
        assert!(!is_grapheme_range(text, &(4..8)));
        assert!(!is_grapheme_range(text, &(text.len() - 2..text.len() - 1)));
        assert!(!is_grapheme_range(text, &(1..2)));
    }

    fn test_vocab() -> HashMap<String, i64> {
        ["a", " ", ",", "e\u{301}"]
            .into_iter()
            .enumerate()
            .map(|(i, item)| (item.to_owned(), i as i64 + 1))
            .collect()
    }

    #[test]
    fn long_chunks_preserve_bytes_and_word_and_grapheme_boundaries() {
        let vocab = test_vocab();
        let text = format!("{}{}, {}", "a ".repeat(125), "e\u{301}", "a ".repeat(160));
        let first_word = 200..220;
        let mappings = vec![WordMapping {
            source_bytes: 0..1,
            phoneme_bytes: first_word.clone(),
        }];
        let chunks = phoneme_chunks(&text, &vocab, &mappings).unwrap();
        assert!(chunks.len() > 1);
        assert_eq!(
            chunks.iter().map(|c| &text[c.clone()]).collect::<String>(),
            text
        );
        assert!(chunks.iter().all(|c| {
            text[c.clone()]
                .graphemes(true)
                .filter(|g| vocab.contains_key(*g))
                .count()
                <= 400
        }));
        for chunk in &chunks {
            assert!(!(first_word.start < chunk.end && chunk.end < first_word.end));
        }
        assert!(
            chunks
                .iter()
                .all(|c| c.start == 0 || text.grapheme_indices(true).any(|(i, _)| i == c.start))
        );
        assert!(chunks[0].end >= text.find(',').unwrap());
    }

    #[test]
    fn long_chunks_fail_closed_without_a_safe_boundary() {
        let vocab = test_vocab();
        assert!(phoneme_chunks(&"a".repeat(401), &vocab, &[]).is_err());
        let s = "a ".repeat(250);
        let mapping = WordMapping {
            source_bytes: 0..1,
            phoneme_bytes: 0..s.len(),
        };
        assert!(phoneme_chunks(&s, &vocab, &[mapping]).is_err());
        assert!(phoneme_chunks("???", &vocab, &[]).is_err());
    }

    #[test]
    fn split_never_separates_words_with_the_same_displayed_source() {
        let text = "a ".repeat(210);
        let mappings: Vec<_> = (0..210).map(|i| WordMapping {
            source_bytes: if (195..205).contains(&i) { 390..410 } else { i * 2..i * 2 + 1 },
            phoneme_bytes: i * 2..i * 2 + 1,
        }).collect();
        let chunks = phoneme_chunks(&text, &test_vocab(), &mappings).unwrap();
        assert!(chunks.len() > 1);
        assert!(chunks.iter().all(|chunk| !(390 < chunk.end && chunk.end < 409)));
    }

    #[test]
    fn streaming_split_rejects_partial_or_invalid_word_provenance() {
        let text = "a ".repeat(220);
        let mut mappings: Vec<_> = (0..220)
            .map(|i| WordMapping {
                source_bytes: i * 2..i * 2 + 1,
                phoneme_bytes: i * 2..i * 2 + 1,
            })
            .collect();
        assert!(
            phoneme_chunks(&text, &test_vocab(), &mappings)
                .unwrap()
                .len()
                > 1
        );
        assert!(validate_chunk_provenance(&text, &text, &mappings).is_ok());
        let missing = mappings.remove(50);
        assert!(validate_chunk_provenance(&text, &text, &mappings).is_err());
        mappings.insert(50, missing);
        mappings[50].source_bytes = 900..901;
        assert!(validate_chunk_provenance(&text, &text, &mappings).is_err());
        assert!(validate_chunk_provenance(&text, &text, &[]).is_err());
        let unicode = "e\u{301}";
        let bad = [WordMapping {
            source_bytes: 0..1,
            phoneme_bytes: 0..unicode.len(),
        }];
        assert!(validate_chunk_provenance(unicode, unicode, &bad).is_err());
    }

    #[test]
    fn audio_fallback_retains_all_phonemes_and_never_trusts_incomplete_mapping() {
        let text = format!("{}e\u{301} {}", "a ".repeat(215), "a ".repeat(5));
        let words: Vec<_> = text.grapheme_indices(true).filter(|(_, g)| *g != " ")
            .map(|(start, g)| WordMapping { source_bytes: start..start + g.len(),
                phoneme_bytes: start..start + g.len() }).collect();
        let (safe, mapped) = plan_chunks_with_audio_fallback(&text, &text, &test_vocab(), Some(&words)).unwrap();
        assert!(mapped);
        let partial = &words[1..];
        for mapping in [Some(partial), None] {
            let (chunks, mapped) = plan_chunks_with_audio_fallback(&text, &text, &test_vocab(), mapping).unwrap();
            assert!(!mapped);
            assert!(chunks.len() > 1);
            assert_eq!(chunks.iter().map(|r| &text[r.clone()]).collect::<String>(), text);
            assert!(chunks.iter().all(|r| text[r.clone()].graphemes(true)
                .filter(|g| test_vocab().contains_key(*g)).count() <= 400));
        }
        assert_eq!(safe.iter().map(|r| &text[r.clone()]).collect::<String>(), text);
        // A single displayed source group can itself exceed the model's
        // capacity. It cannot be highlighted piecemeal, but speech still has
        // a whitespace-split audio-only plan.
        let group = [WordMapping { source_bytes: 0..text.len(), phoneme_bytes: 0..text.len() }];
        assert!(validate_chunk_provenance(&text, &text, &group).is_ok());
        let (chunks, mapped) = plan_chunks_with_audio_fallback(&text, &text, &test_vocab(), Some(&group)).unwrap();
        assert!(!mapped);
        assert_eq!(chunks.iter().map(|r| &text[r.clone()]).collect::<String>(), text);
        assert!(plan_chunks_with_audio_fallback(&"a".repeat(401), &"a".repeat(401), &test_vocab(), None).is_err());
    }

    #[test]
    #[ignore = "requires local Leokani model and ONNX Runtime"]
    fn real_model_audio_fallback_for_missing_provenance() {
        let root = std::env::var("READER_LEOKANI_DIR").unwrap();
        let mut model = Leokani::load(format!("{root}/leokani-aligned.onnx"), format!("{root}/config.json")).unwrap();
        let phonemes = "a ".repeat(405);
        assert!(model.token_count(&phonemes) > 400);
        let mut ranges = Vec::new();
        let mut samples = 0;
        let progress = model.stream_phonemes_chunked_audio_fallback(
            &phonemes, &phonemes, 1., None, |chunk, mapped| {
                assert!(!mapped);
                assert_eq!(chunk.start_sample, samples);
                assert!(!chunk.audio.pcm.is_empty());
                samples += chunk.audio.pcm.len();
                ranges.push(chunk.phoneme_bytes);
                Ok(true)
            }).unwrap();
        assert!(progress.completed && ranges.len() > 1);
        assert_eq!(progress.samples, samples);
        assert_eq!(ranges.iter().map(|r| &phonemes[r.clone()]).collect::<String>(), phonemes);
    }

    #[test]
    fn streaming_chunks_deliver_in_order_and_stop_without_producing_more() {
        let mut calls = 0;
        let mut seen = Vec::new();
        let progress = stream_chunks(
            "a a a",
            &[0..2, 2..4, 4..5],
            |_| {
                calls += 1;
                Ok(LeokaniAudio {
                    pcm: vec![calls as f32; calls],
                    token_timings: None,
                })
            },
            |chunk| {
                seen.push((chunk.phoneme_bytes, chunk.start_sample, chunk.remaining_chunks, chunk.audio.pcm));
                Ok(seen.len() < 2)
            },
        )
        .unwrap();
        assert_eq!(calls, 2);
        assert_eq!(seen, vec![(0..2, 0, 2, vec![1.]), (2..4, 1, 1, vec![2., 2.])]);
        assert_eq!(
            progress,
            LeokaniStreamProgress {
                samples: 3,
                completed: false
            }
        );
        let error = stream_chunks(
            "a",
            &[0..1],
            |_| -> Result<LeokaniAudio> { Err("synthesis failed".into()) },
            |_| Ok(true),
        );
        assert!(error.is_err());
    }

    #[test]
    fn chunk_assembly_keeps_pcm_and_token_coordinates_and_never_invents_timings() {
        let text = "a a a";
        let chunks = vec![0..2, 2..4, 4..5];
        let mut n = 0;
        let out = synthesize_chunks(text, &chunks, |_part| {
            n += 1;
            Ok(LeokaniAudio {
                pcm: vec![n as f32; n],
                token_timings: Some(vec![TokenTiming {
                    phonemes: 0..1,
                    samples: 0..n,
                }]),
            })
        })
        .unwrap();
        assert_eq!(out.pcm, vec![1., 2., 2., 3., 3., 3.]);
        assert_eq!(
            out.token_timings.unwrap(),
            vec![
                TokenTiming {
                    phonemes: 0..1,
                    samples: 0..1
                },
                TokenTiming {
                    phonemes: 2..3,
                    samples: 1..3
                },
                TokenTiming {
                    phonemes: 4..5,
                    samples: 3..6
                },
            ]
        );
        let mut call = 0;
        let out = synthesize_chunks(text, &chunks, |_| {
            call += 1;
            Ok(LeokaniAudio {
                pcm: vec![0.],
                token_timings: (call != 2).then(Vec::new),
            })
        })
        .unwrap();
        assert!(out.token_timings.is_none());
        assert!(synthesize_chunks(text, &chunks, |_| Err("inference failed".into())).is_err());
    }

    #[test]
    #[ignore = "requires local Leokani and G2P models and ONNX Runtime"]
    fn real_model_long_chunks_preserve_mapped_words() {
        let root = std::env::var("READER_LEOKANI_DIR").unwrap();
        let mut frontend = crate::g2p_context::ContextG2p::load(format!("{root}/g2p")).unwrap();
        let mut model = Leokani::load(
            format!("{root}/leokani-aligned.onnx"),
            format!("{root}/config.json"),
        )
        .unwrap();
        let text = "The old lighthouse stood above the harbor. Every evening the keeper climbed the winding stairs, lit the lantern, and watched the fishing boats return safely through the darkness.";
        let phrase = frontend.phrase_words(text).unwrap();
        let mut source = String::new();
        let mut phonemes = String::new();
        let mut mappings = Vec::new();
        for _ in 0..3 {
            let source_offset = source.len();
            let phoneme_offset = phonemes.len();
            source.push_str(text);
            phonemes.push_str(&phrase.phonemes);
            mappings.extend(phrase.words.iter().map(|word| WordMapping {
                source_bytes: (word.source.start + source_offset)
                    ..(word.source.end + source_offset),
                phoneme_bytes: (word.phonemes.start + phoneme_offset)
                    ..(word.phonemes.end + phoneme_offset),
            }));
            source.push(' ');
            phonemes.push(' ');
        }
        assert!(model.token_count(&phonemes) > 400);
        let chunks = phoneme_chunks(&phonemes, &model.vocab, &mappings).unwrap();
        assert!(chunks.len() > 1);
        assert_eq!(
            chunks
                .iter()
                .map(|part| &phonemes[part.clone()])
                .collect::<String>(),
            phonemes
        );
        let output = model
            .synthesize_phonemes_chunked(&phonemes, 1., &mappings)
            .unwrap();
        let timings = output.token_timings.unwrap();
        let words =
            map_words_partial(&source, &phonemes, output.pcm.len(), &timings, &mappings).unwrap();
        assert_eq!(words.omitted_source_ranges, 0);
        assert_eq!(words.words.len(), mappings.len());
        assert!(
            words
                .words
                .windows(2)
                .all(|pair| pair[0].samples.end <= pair[1].samples.start)
        );
        let mut streamed = Vec::new();
        let mut streamed_ranges = Vec::new();
        let mut streamed_tokens = Vec::new();
        let progress = model
            .stream_phonemes_chunked(&source, &phonemes, 1., &mappings, |chunk| {
                assert_eq!(chunk.start_sample, streamed.len());
                for token in chunk.audio.token_timings.expect("model token timings") {
                    streamed_tokens.push(TokenTiming {
                        phonemes: (chunk.phoneme_bytes.start + token.phonemes.start)
                            ..(chunk.phoneme_bytes.start + token.phonemes.end),
                        samples: (chunk.start_sample + token.samples.start)
                            ..(chunk.start_sample + token.samples.end),
                    });
                }
                streamed_ranges.push(chunk.phoneme_bytes);
                streamed.extend(chunk.audio.pcm);
                Ok(true)
            })
            .unwrap();
        assert!(progress.completed);
        assert_eq!(progress.samples, streamed.len());
        assert_eq!(streamed_ranges, chunks);
        let mapped = map_words_partial(
            &source,
            &phonemes,
            streamed.len(),
            &streamed_tokens,
            &mappings,
        )
        .unwrap();
        assert_eq!(mapped.omitted_source_ranges, 0);
        assert_eq!(mapped.words.len(), mappings.len());
        if let Some(dir) = std::env::var_os("LEOKANI_CHUNK_EVAL_DIR") {
            // Paired input fits the model, so continuous and split synthesis
            // can be compared by ear without changing text or phonemes.
            let two_text = format!("{} {}", phrase.phonemes, phrase.phonemes);
            assert!(model.token_count(&two_text) <= 400);
            let boundary = phrase.phonemes.len() + 1;
            let continuous = model.synthesize_phonemes(&two_text, 1.).unwrap();
            let split = synthesize_chunks(
                &two_text,
                &[0..boundary, boundary..two_text.len()],
                |part| model.synthesize_phonemes(part, 1.),
            )
            .unwrap();
            fn wav(path: &Path, pcm: &[f32]) {
                use std::io::Write;
                let mut f = std::fs::File::create(path).unwrap();
                let len = (pcm.len() * 2) as u32;
                f.write_all(b"RIFF").unwrap();
                f.write_all(&(36 + len).to_le_bytes()).unwrap();
                f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0").unwrap();
                f.write_all(&24_000u32.to_le_bytes()).unwrap();
                f.write_all(&48_000u32.to_le_bytes()).unwrap();
                f.write_all(b"\x02\0\x10\0data").unwrap();
                f.write_all(&len.to_le_bytes()).unwrap();
                for sample in pcm {
                    f.write_all(&((sample.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes())
                        .unwrap();
                }
            }
            let path = Path::new(&dir);
            std::fs::create_dir_all(path).unwrap();
            wav(&path.join("continuous.wav"), &continuous.pcm);
            wav(&path.join("split.wav"), &split.pcm);
            std::fs::write(path.join("phonemes.txt"), two_text).unwrap();
            std::fs::write(path.join("source.txt"), format!("{text} {text}")).unwrap();
        }
        println!(
            "{} tokens, {} chunks, {} words, {} PCM samples",
            model.token_count(&phonemes),
            chunks.len(),
            words.words.len(),
            output.pcm.len()
        );
    }

    // The original full scan is retained as a test oracle, including invalid
    // boundaries and omissions. Production uses the linear-time cursor.
    fn reference_partial(
        source_text: &str,
        phonemes: &str,
        sample_count: usize,
        tokens: &[TokenTiming],
        words: &[WordMapping],
    ) -> Result<PartialWordTimings> {
        if sample_count == 0 || words.is_empty() {
            return Err("empty PCM or word mapping".into());
        }
        let mut previous_phoneme_end = 0;
        let mut previous_sample_end = 0;
        for token in tokens {
            if token.phonemes.is_empty()
                || token.phonemes.start < previous_phoneme_end
                || token.phonemes.end > phonemes.len()
                || !phonemes.is_char_boundary(token.phonemes.start)
                || !phonemes.is_char_boundary(token.phonemes.end)
                || token.samples.start > token.samples.end
                || token.samples.start < previous_sample_end
                || token.samples.end > sample_count
            {
                return Err("invalid or unordered token timing".into());
            }
            previous_phoneme_end = token.phonemes.end;
            previous_sample_end = token.samples.end;
        }
        let mut previous_phoneme_end = 0;
        let mut previous_source: Option<&std::ops::Range<usize>> = None;
        for word in words {
            if word.source_bytes.is_empty()
                || word.source_bytes.end > source_text.len()
                || !source_text.is_char_boundary(word.source_bytes.start)
                || !source_text.is_char_boundary(word.source_bytes.end)
                || word.phoneme_bytes.is_empty()
                || word.phoneme_bytes.start < previous_phoneme_end
                || word.phoneme_bytes.end > phonemes.len()
                || !phonemes.is_char_boundary(word.phoneme_bytes.start)
                || !phonemes.is_char_boundary(word.phoneme_bytes.end)
                || previous_source.is_some_and(|prev| {
                    *prev != word.source_bytes && word.source_bytes.start < prev.end
                })
            {
                return Err("invalid or unordered source word mapping".into());
            }
            previous_phoneme_end = word.phoneme_bytes.end;
            previous_source = Some(&word.source_bytes);
        }

        let mut result = PartialWordTimings {
            words: Vec::new(),
            omitted_source_ranges: 0,
        };
        let mut start = 0;
        while start < words.len() {
            let source = &words[start].source_bytes;
            let mut end = start + 1;
            while end < words.len() && words[end].source_bytes == *source {
                end += 1;
            }
            let mut group_start = None;
            let mut group_end = None;
            let mut complete = true;
            for word in &words[start..end] {
                let mut expected = word.phoneme_bytes.start;
                let mut found = false;
                for token in tokens.iter().filter(|token| {
                    token.phonemes.start < word.phoneme_bytes.end
                        && token.phonemes.end > word.phoneme_bytes.start
                }) {
                    if token.phonemes.start != expected
                        || token.phonemes.end > word.phoneme_bytes.end
                        || token.samples.is_empty()
                    {
                        complete = false;
                        break;
                    }
                    found = true;
                    expected = token.phonemes.end;
                    group_start.get_or_insert(token.samples.start);
                    group_end = Some(token.samples.end);
                }
                if !found || expected != word.phoneme_bytes.end {
                    complete = false;
                }
                if !complete {
                    break;
                }
            }
            if complete {
                let start_sample = group_start.expect("complete group has a token");
                let end_sample = group_end.expect("complete group has a token");
                result.words.push(WordTiming {
                    source_bytes: source.clone(),
                    samples: start_sample..end_sample,
                });
            } else {
                result.omitted_source_ranges += 1;
            }
            start = end;
        }
        Ok(result)
    }

    #[test]
    fn partial_mapping_omits_broken_graphemes_but_retains_other_words() {
        let source = "cafe\u{301} next";
        let phonemes = "a b";
        let tokens = [
            TokenTiming { phonemes: 0..1, samples: 0..10 },
            TokenTiming { phonemes: 2..3, samples: 10..20 },
        ];
        // The first source range is valid UTF-8 but excludes the combining
        // accent from its visible grapheme; the second word is unaffected.
        let words = [
            WordMapping { source_bytes: 0..4, phoneme_bytes: 0..1 },
            WordMapping { source_bytes: 7..11, phoneme_bytes: 2..3 },
        ];
        let partial = map_words_partial(source, phonemes, 20, &tokens, &words).unwrap();
        assert_eq!(partial.omitted_source_ranges, 1);
        assert_eq!(partial.words, vec![WordTiming { source_bytes: 7..11, samples: 10..20 }]);

        // A complete decomposed grapheme is allowed, rather than rejecting
        // non-ASCII text wholesale.
        let whole = [WordMapping { source_bytes: 0..6, phoneme_bytes: 0..1 }, words[1].clone()];
        let full = map_words_partial(source, phonemes, 20, &tokens, &whole).unwrap();
        assert_eq!(full.omitted_source_ranges, 0);
        assert_eq!(full.words.len(), 2);

        // Even ASCII CRLF is a single extended grapheme cluster.
        let crlf = [WordMapping { source_bytes: 0..1, phoneme_bytes: 0..1 }];
        let result = map_words_partial("\r\n", "a", 10, &tokens[..1], &crlf).unwrap();
        assert_eq!(result.omitted_source_ranges, 1);
        assert!(result.words.is_empty());
    }

    #[test]
    fn partial_mapping_cursor_matches_full_scan_with_gaps_and_crossings() {
        let source = "a ".repeat(100);
        let phonemes = "a ".repeat(100);
        for seed in 0..64 {
            let tokens: Vec<_> = (0..100)
                .filter(|i| (i + seed) % 9 != 0)
                .map(|i| {
                    TokenTiming {
                        // Some tokens include a separator and cross the word boundary.
                        phonemes: i * 2..i * 2 + if (i + seed) % 13 == 0 { 2 } else { 1 },
                        samples: i * 10..i * 10 + if (i + seed) % 11 == 0 { 0 } else { 10 },
                    }
                })
                .collect();
            let words: Vec<_> = (0..100)
                .map(|i| WordMapping {
                    source_bytes: i * 2..i * 2 + 1,
                    phoneme_bytes: i * 2..i * 2 + 1,
                })
                .collect();
            assert_eq!(
                map_words_partial(&source, &phonemes, 1000, &tokens, &words).unwrap(),
                reference_partial(&source, &phonemes, 1000, &tokens, &words).unwrap()
            );
        }
    }

    #[test]
    #[ignore = "requires local Leokani and G2P models and ONNX Runtime"]
    fn real_model_partial_mapping_matches_full_scan() {
        use std::{hint::black_box, time::Instant};
        let root = std::env::var("READER_LEOKANI_DIR").unwrap();
        let mut frontend = crate::g2p_context::ContextG2p::load(format!("{root}/g2p")).unwrap();
        let mut model = Leokani::load(
            format!("{root}/leokani-aligned.onnx"),
            format!("{root}/config.json"),
        )
        .unwrap();
        let text = "The old lighthouse stood above the harbor. Every evening the keeper climbed the winding stairs, lit the lantern, and watched the fishing boats return safely through the darkness.";
        let phrase = frontend.phrase_words(text).unwrap();
        let mappings: Vec<_> = phrase
            .words
            .iter()
            .map(|w| WordMapping {
                source_bytes: w.source.clone(),
                phoneme_bytes: w.phonemes.clone(),
            })
            .collect();
        let audio = model.synthesize_phonemes(&phrase.phonemes, 1.).unwrap();
        let tokens = audio.token_timings.unwrap();
        let old =
            reference_partial(text, &phrase.phonemes, audio.pcm.len(), &tokens, &mappings).unwrap();
        let new =
            map_words_partial(text, &phrase.phonemes, audio.pcm.len(), &tokens, &mappings).unwrap();
        assert_eq!(new, old);
        assert!(!new.words.is_empty());
        println!(
            "model frames={} tokens={} mapped={} omitted={}",
            audio.pcm.len(),
            tokens.len(),
            new.words.len(),
            new.omitted_source_ranges
        );
        for (name, function) in [
            (
                "full scan",
                reference_partial
                    as fn(
                        &str,
                        &str,
                        usize,
                        &[TokenTiming],
                        &[WordMapping],
                    ) -> Result<PartialWordTimings>,
            ),
            (
                "cursor",
                map_words_partial
                    as fn(
                        &str,
                        &str,
                        usize,
                        &[TokenTiming],
                        &[WordMapping],
                    ) -> Result<PartialWordTimings>,
            ),
        ] {
            let start = Instant::now();
            for _ in 0..10000 {
                black_box(function(
                    black_box(text),
                    black_box(&phrase.phonemes),
                    audio.pcm.len(),
                    black_box(&tokens),
                    black_box(&mappings),
                ))
                .unwrap();
            }
            println!("{name}: {:?} per call", start.elapsed() / 10000);
        }
    }
    #[test]
    fn partial_mapping_keeps_complete_neighbors_and_omits_incomplete_groups() {
        let tokens = vec![
            TokenTiming {
                phonemes: 0..1,
                samples: 0..100,
            },
            TokenTiming {
                phonemes: 2..3,
                samples: 120..220,
            },
            // Missing phoneme 3..4 within the second word.
            TokenTiming {
                phonemes: 4..5,
                samples: 220..320,
            },
            TokenTiming {
                phonemes: 6..7,
                samples: 350..450,
            },
        ];
        let words = vec![
            WordMapping {
                source_bytes: 0..3,
                phoneme_bytes: 0..1,
            },
            WordMapping {
                source_bytes: 4..7,
                phoneme_bytes: 2..5,
            },
            WordMapping {
                source_bytes: 8..11,
                phoneme_bytes: 6..7,
            },
        ];
        let result = map_words_partial("one two six", "a bcd e", 500, &tokens, &words).unwrap();
        assert_eq!(result.omitted_source_ranges, 1);
        assert_eq!(
            result.words,
            vec![
                WordTiming {
                    source_bytes: 0..3,
                    samples: 0..100
                },
                WordTiming {
                    source_bytes: 8..11,
                    samples: 350..450
                },
            ]
        );
    }
    #[test]
    fn partial_mapping_never_emits_half_a_shared_expansion() {
        let tokens = vec![
            TokenTiming {
                phonemes: 0..1,
                samples: 0..100,
            },
            // 2..3 belongs to the same displayed amount but is missing.
            TokenTiming {
                phonemes: 4..5,
                samples: 200..300,
            },
        ];
        let words = vec![
            WordMapping {
                source_bytes: 0..3,
                phoneme_bytes: 0..1,
            },
            WordMapping {
                source_bytes: 0..3,
                phoneme_bytes: 2..3,
            },
            WordMapping {
                source_bytes: 4..7,
                phoneme_bytes: 4..5,
            },
        ];
        let result = map_words_partial("$12 cat", "a b c", 300, &tokens, &words).unwrap();
        assert_eq!(result.omitted_source_ranges, 1);
        assert_eq!(
            result.words,
            vec![WordTiming {
                source_bytes: 4..7,
                samples: 200..300
            }]
        );
    }
    #[test]
    fn partial_mapping_rejects_invalid_global_boundaries_and_clocks() {
        let word = WordMapping {
            source_bytes: 0..2,
            phoneme_bytes: 0..2,
        };
        let token = TokenTiming {
            phonemes: 0..2,
            samples: 0..100,
        };
        assert!(
            map_words_partial(
                "é",
                "é",
                100,
                std::slice::from_ref(&token),
                std::slice::from_ref(&word)
            )
            .is_ok()
        );
        let invalid_source = WordMapping {
            source_bytes: 0..1,
            phoneme_bytes: 0..2,
        };
        assert!(
            map_words_partial(
                "é",
                "é",
                100,
                std::slice::from_ref(&token),
                &[invalid_source]
            )
            .is_err()
        );
        let reversed = TokenTiming {
            phonemes: 0..2,
            samples: 10..9,
        };
        assert!(
            map_words_partial("é", "é", 100, &[reversed], std::slice::from_ref(&word)).is_err()
        );
        let beyond_pcm = TokenTiming {
            phonemes: 0..2,
            samples: 0..101,
        };
        assert!(
            map_words_partial("é", "é", 100, &[beyond_pcm], std::slice::from_ref(&word)).is_err()
        );
        let zero = TokenTiming {
            phonemes: 0..2,
            samples: 10..10,
        };
        let result = map_words_partial("é", "é", 100, &[zero], &[word]).unwrap();
        assert!(result.words.is_empty());
        assert_eq!(result.omitted_source_ranges, 1);
    }
    #[test]
    fn rejects_partial_pronunciations_and_bad_timing_without_guessing() {
        let word = WordMapping {
            source_bytes: 0..4,
            phoneme_bytes: 0..4,
        };
        let complete = vec![
            TokenTiming {
                phonemes: 0..2,
                samples: 0..100,
            },
            TokenTiming {
                phonemes: 2..4,
                samples: 100..200,
            },
        ];
        assert!(map_words(&complete, std::slice::from_ref(&word)).is_ok());

        // A tokenizer may silently omit an unsupported grapheme within a word.
        let gap = vec![
            TokenTiming {
                phonemes: 0..1,
                samples: 0..100,
            },
            TokenTiming {
                phonemes: 2..4,
                samples: 100..200,
            },
        ];
        assert!(map_words(&gap, std::slice::from_ref(&word)).is_err());
        assert!(map_words(&complete[..1], std::slice::from_ref(&word)).is_err());
        assert!(map_words(&complete[1..], std::slice::from_ref(&word)).is_err());

        let mut zero = complete.clone();
        zero[0].samples = 0..0;
        assert!(map_words(&zero, std::slice::from_ref(&word)).is_err());
        let mut backwards = complete.clone();
        backwards[1].samples = 50..200;
        assert!(map_words(&backwards, std::slice::from_ref(&word)).is_err());
    }
    #[test]
    fn word_mapping_retains_utf8_source_and_pcm_offsets() {
        let tokens = vec![
            TokenTiming {
                phonemes: 0..2,
                samples: 300..600,
            },
            TokenTiming {
                phonemes: 2..3,
                samples: 600..900,
            },
            TokenTiming {
                phonemes: 4..5,
                samples: 1200..1500,
            },
        ];
        let words = vec![
            WordMapping {
                source_bytes: 0..5,
                phoneme_bytes: 0..3,
            },
            WordMapping {
                source_bytes: 6..11,
                phoneme_bytes: 4..5,
            },
        ];
        assert_eq!(
            map_words(&tokens, &words).unwrap(),
            vec![
                WordTiming {
                    source_bytes: 0..5,
                    samples: 300..900
                },
                WordTiming {
                    source_bytes: 6..11,
                    samples: 1200..1500
                }
            ]
        );
        assert!(
            map_words(
                &tokens,
                &[WordMapping {
                    source_bytes: 0..1,
                    phoneme_bytes: 1..2
                }]
            )
            .is_err()
        );
    }
    #[test]
    fn merges_spoken_expansion_into_original_amount_range() {
        let tokens = vec![
            TokenTiming {
                phonemes: 0..2,
                samples: 0..300,
            },
            TokenTiming {
                phonemes: 3..5,
                samples: 350..600,
            },
            TokenTiming {
                phonemes: 6..8,
                samples: 700..900,
            },
        ];
        let words = vec![
            WordMapping {
                source_bytes: 8..14,
                phoneme_bytes: 0..2,
            },
            WordMapping {
                source_bytes: 8..14,
                phoneme_bytes: 3..5,
            },
            WordMapping {
                source_bytes: 15..20,
                phoneme_bytes: 6..8,
            },
        ];
        let got = map_words(&tokens, &words).unwrap();
        assert_eq!(
            got,
            vec![
                WordTiming {
                    source_bytes: 8..14,
                    samples: 0..600
                },
                WordTiming {
                    source_bytes: 15..20,
                    samples: 700..900
                }
            ]
        );
    }
}
