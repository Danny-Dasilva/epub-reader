//! Experimental Sky model-timing stream.
use std::{error::Error, ops::Range};
use crate::{leokani::WordTiming, sky_v3::{SkyTokenTiming, SkyV3}};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const MAX_CHUNK_SAMPLES: usize = 2_000_000;

/// One generated chunk. Word ranges, if available, refer to the original
/// input text and the PCM in this chunk, including any leading pause.
pub struct TimedChunk<'a> {
    pub pcm: &'a [f32],
    pub words: Option<&'a [WordTiming]>,
    pub source: Option<Range<usize>>,
    pub index: usize,
    pub last: bool,
}

/// Resolve normalized chunks only when their original bytes are unambiguous.
/// Normalization that changes spelling or internal whitespace fails closed.
fn original_chunk_ranges(text: &str, chunks: &[String]) -> Option<Vec<Range<usize>>> {
    let mut ranges = Vec::with_capacity(chunks.len());
    let mut cursor = 0usize;
    for chunk in chunks {
        while let Some(ch) = text[cursor..].chars().next().filter(|ch| ch.is_whitespace()) {
            cursor += ch.len_utf8();
        }
        let end = cursor.checked_add(chunk.len())?;
        if text.get(cursor..end)? != chunk { return None; }
        ranges.push(cursor..end);
        cursor = end;
    }
    text[cursor..].chars().all(char::is_whitespace).then_some(ranges)
}

/// Experimental model-timing stream. Missing or unverified timing is reported
/// per chunk and must use the caller's existing CTC/sentence fallback. PCM,
/// chunking, seeds and pauses follow `stream`; inference remains cancellable
/// only between calls.
pub fn stream_with_timing(
    text: &str, rate: u32, speed: f64,
    mut phonemize: impl FnMut(&str) -> Result<String>,
    mut infer: impl FnMut(&str, f64, u32) -> Result<(Vec<f32>, Option<Vec<SkyTokenTiming>>)>,
    mut active: impl FnMut() -> bool,
    mut consume: impl FnMut(TimedChunk<'_>) -> bool,
) -> Result<bool> {
    if rate == 0 || !speed.is_finite() || speed <= 0. { return Err("invalid Sky stream parameters".into()); }
    if !active() { return Ok(false); }
    let chunks = crate::sky_frontend::split_text(text, 280)?;
    let sources = original_chunk_ranges(text, &chunks);
    for (index, chunk) in chunks.iter().enumerate() {
        if !active() { return Ok(false); }
        let phonemes = phonemize(chunk)?;
        if !active() { return Ok(false); }
        let (audio, tokens) = infer(&phonemes, speed, u32::try_from(index)?)?;
        if !active() { return Ok(false); }
        if audio.is_empty() || audio.len() > MAX_CHUNK_SAMPLES || audio.iter().any(|v| !v.is_finite()) {
            return Err("invalid Sky stream audio".into());
        }
        let pause = if index == 0 { 0 } else {
            let ms = crate::sky_frontend::boundary_pause_ms(&chunks[index - 1]);
            usize::try_from((rate as u64 * ms as u64 + 500) / 1000)?
        };
        let length = pause.checked_add(audio.len()).ok_or("Sky stream size overflow")?;
        if length > MAX_CHUNK_SAMPLES { return Err("Sky stream chunk too large".into()); }
        let source = sources.as_ref().and_then(|ranges| ranges.get(index)).cloned();
        let words = source.as_ref().zip(tokens.as_ref()).and_then(|(source, tokens)| {
            let words = crate::sky_provenance::simple_word_timings(chunk, &phonemes, audio.len(), tokens, &mut phonemize).ok().flatten()?;
            words.into_iter().map(|word| Some(WordTiming {
                source_bytes: source.start.checked_add(word.source_bytes.start)?..source.start.checked_add(word.source_bytes.end)?,
                samples: pause.checked_add(word.samples.start)?..pause.checked_add(word.samples.end)?,
            })).collect::<Option<Vec<_>>>()
        });
        if !active() { return Ok(false); }
        let mut output = Vec::new();
        output.try_reserve_exact(length)?;
        output.resize(pause, 0.);
        output.extend(audio);
        if !consume(TimedChunk { pcm: &output, words: words.as_deref(), source,
            index, last: index + 1 == chunks.len() }) { return Ok(false); }
    }
    Ok(true)
}

/// Run the experimental stream with a loaded Sky model. The caller remains
/// responsible for CTC fallback and must not treat model estimates as verified.
pub fn stream_sky(
    model: &mut SkyV3, text: &str, speed: f64,
    phonemize: impl FnMut(&str) -> Result<String>, active: impl FnMut() -> bool,
    consume: impl FnMut(TimedChunk<'_>) -> bool,
) -> Result<bool> {
    stream_with_timing(text, model.sample_rate(), speed, phonemize,
        |phonemes, speed, seed| {
            let audio = model.synthesize_phonemes(phonemes, speed, seed)?;
            Ok((audio.pcm, audio.token_timings))
        }, active, consume)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn infer(phonemes: &str, _speed: f64, seed: u32) -> Result<(Vec<f32>, Option<Vec<SkyTokenTiming>>)> {
        let tokens = phonemes.char_indices().enumerate().map(|(index, (start, ch))| SkyTokenTiming {
            phonemes: start..start + ch.len_utf8(), samples: index * 10..(index + 1) * 10,
        }).collect();
        Ok((vec![seed as f32 + 0.25; phonemes.chars().count() * 10], Some(tokens)))
    }

    #[test]
    fn timing_stream_preserves_audio_pauses_and_original_word_offsets() {
        let text = "One. Two?";
        let mut plain = Vec::new();
        crate::sky_stream::stream(text, 1000, 1., |s| Ok(s.to_ascii_lowercase()),
            |p, speed, seed| Ok(infer(p, speed, seed)?.0), || true,
            |pcm, index, last| { plain.push((pcm.to_vec(), index, last)); true }).unwrap();
        let mut timed = Vec::new();
        stream_with_timing(text, 1000, 1., |s| Ok(s.to_ascii_lowercase()), infer, || true,
            |chunk| { timed.push((chunk.pcm.to_vec(), chunk.words.map(|words| words.to_vec()),
                chunk.source, chunk.index, chunk.last)); true }).unwrap();
        assert_eq!(timed.iter().map(|x| (x.0.clone(), x.3, x.4)).collect::<Vec<_>>(), plain);
        assert_eq!(timed[0].2, Some(0..4));
        assert_eq!(timed[1].2, Some(5..9));
        let first = timed[0].1.as_ref().unwrap();
        let second = timed[1].1.as_ref().unwrap();
        assert_eq!(first[0].source_bytes, 0..3);
        assert_eq!(first[0].samples, 0..30);
        assert_eq!(second[0].source_bytes, 5..8);
        assert_eq!(second[0].samples, 220..250);
        assert!(timed[1].0[..220].iter().all(|v| *v == 0.));
    }

    #[test]
    fn changed_normalization_or_missing_metadata_preserves_pcm_with_fallback() {
        for text in ["One  word.", "The café.  Next."] {
            let mut plain = Vec::new();
            crate::sky_stream::stream(text, 1000, 1., |s| Ok(s.to_ascii_lowercase()),
                |p, speed, seed| Ok(infer(p, speed, seed)?.0), || true,
                |pcm, _, _| { plain.push(pcm.to_vec()); true }).unwrap();
            let mut actual = Vec::new();
            stream_with_timing(text, 1000, 1., |s| Ok(s.to_ascii_lowercase()),
                |p, speed, seed| Ok((infer(p, speed, seed)?.0, None)), || true,
                |chunk| { assert!(chunk.words.is_none()); actual.push(chunk.pcm.to_vec()); true }).unwrap();
            assert_eq!(actual, plain);
        }
        let chunks = crate::sky_frontend::split_text("One  word.", 280).unwrap();
        assert!(original_chunk_ranges("One  word.", &chunks).is_none());
        let chunks = crate::sky_frontend::split_text("café. Next.", 280).unwrap();
        assert_eq!(original_chunk_ranges("café. Next.", &chunks), Some(vec![0..6, 7..12]));
        for text in ["One  word.", "cafe\u{301}."] {
            let mut seen = 0;
            stream_with_timing(text, 1000, 1., |s| Ok(s.to_ascii_lowercase()), infer, || true,
                |chunk| { assert!(chunk.source.is_none()); assert!(chunk.words.is_none()); seen += 1; true }).unwrap();
            assert_eq!(seen, 1);
        }
    }

    #[test]
    fn cancellation_after_inference_does_not_emit_audio_or_timing() {
        let live = Cell::new(true);
        let mut emitted = 0;
        let completed = stream_with_timing("One.", 1000, 1., |s| Ok(s.to_ascii_lowercase()),
            |p, speed, seed| { live.set(false); infer(p, speed, seed) }, || live.get(),
            |_| { emitted += 1; true }).unwrap();
        assert!(!completed);
        assert_eq!(emitted, 0);

        let live = Cell::new(true);
        let calls = Cell::new(0);
        let mut emitted = 0;
        let completed = stream_with_timing("One.", 1000, 1., |s| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 { live.set(false); }
            Ok(s.to_ascii_lowercase())
        }, infer, || live.get(), |_| { emitted += 1; true }).unwrap();
        assert!(!completed);
        assert_eq!(emitted, 0);
    }
}

