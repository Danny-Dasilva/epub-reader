//! Convert local chunk timings to source words without inventing boundaries.
use reader_tts::leokani::{LeokaniAudio, PartialWordTimings, WordMapping, map_words_partial};
use std::ops::Range;

/// Timing failures must not discard already-synthesized speech. Suppress the
/// chunk's highlighting when the planner did not establish provenance or the
/// model's timing data cannot be safely mapped.
pub fn best_effort(
    source: &str,
    phonemes: &str,
    range: Range<usize>,
    audio: &LeokaniAudio,
    mappings: Option<&[WordMapping]>,
    provenance_verified: bool,
) -> Option<PartialWordTimings> {
    if !provenance_verified { return None; }
    map_chunk(source, phonemes, range, audio, mappings?).ok().flatten()
}

pub fn map_chunk(
    source: &str,
    phonemes: &str,
    range: Range<usize>,
    audio: &LeokaniAudio,
    mappings: &[WordMapping],
) -> Result<Option<PartialWordTimings>, String> {
    let local_text = phonemes.get(range.clone()).ok_or("invalid chunk range")?;
    let Some(tokens) = &audio.token_timings else { return Ok(None) };
    let mut selected = Vec::new();
    for (index, word) in mappings.iter().enumerate() {
        if word.phoneme_bytes.end <= range.start || word.phoneme_bytes.start >= range.end { continue; }
        if word.phoneme_bytes.start < range.start || word.phoneme_bytes.end > range.end {
            return Err("chunk crosses a word mapping".into());
        }
        if index > 0 && mappings[index - 1].source_bytes == word.source_bytes
            && mappings[index - 1].phoneme_bytes.end <= range.start {
            return Err("chunk begins inside a source group".into());
        }
        if mappings.get(index + 1).is_some_and(|next| next.source_bytes == word.source_bytes
            && next.phoneme_bytes.start >= range.end) {
            return Err("chunk ends inside a source group".into());
        }
        selected.push(WordMapping { source_bytes: word.source_bytes.clone(),
            phoneme_bytes: word.phoneme_bytes.start - range.start..word.phoneme_bytes.end - range.start });
    }
    if selected.is_empty() { return Err("chunk has no mapped words".into()); }
    map_words_partial(source, local_text, audio.pcm.len(), tokens, &selected)
        .map(Some).map_err(|error| error.to_string())
}
