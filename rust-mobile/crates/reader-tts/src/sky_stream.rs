//! Chunk orchestration for Sky's web-compatible streaming voice.
use std::error::Error;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const MAX_CHUNK_SAMPLES: usize = 2_000_000;

/// Generate one bounded PCM chunk at a time. Returns false if cancelled or
/// the consumer stops. Model inference itself cannot be interrupted.
pub fn stream(
    text: &str, rate: u32, speed: f64,
    mut phonemize: impl FnMut(&str) -> Result<String>,
    mut infer: impl FnMut(&str, f64, u32) -> Result<Vec<f32>>,
    mut active: impl FnMut() -> bool,
    mut consume: impl FnMut(&[f32], usize, bool) -> bool,
) -> Result<bool> {
    if rate == 0 || !speed.is_finite() || speed <= 0. { return Err("invalid Sky stream parameters".into()); }
    if !active() { return Ok(false); }
    let chunks = crate::sky_frontend::split_text(text, 280)?;
    for (index, text) in chunks.iter().enumerate() {
        if !active() { return Ok(false); }
        let phonemes = phonemize(text)?;
        if !active() { return Ok(false); }
        let audio = infer(&phonemes, speed, u32::try_from(index)?)?;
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
        let mut output = Vec::new();
        output.try_reserve_exact(length)?;
        output.resize(pause, 0.);
        output.extend(audio);
        if !consume(&output, index, index + 1 == chunks.len()) { return Ok(false); }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn preserves_chunk_seeds_pauses_and_terminal_marker() {
        let mut emitted = Vec::new();
        assert!(stream("One. Two? Three!", 1000, 1.25,
            |s| Ok(s.to_owned()), |_, speed, seed| { assert_eq!(speed, 1.25); Ok(vec![seed as f32 + 1.]) },
            || true, |audio, index, last| { emitted.push((audio.to_vec(), index, last)); true }).unwrap());
        assert_eq!(emitted.len(), 3);
        assert_eq!(emitted[0], (vec![1.], 0, false));
        assert_eq!(emitted[1].0.len(), 221);
        assert!(emitted[1].0[..220].iter().all(|v| *v == 0.));
        assert_eq!(emitted[1].0[220], 2.);
        assert_eq!((emitted[2].0.len(), emitted[2].0[280], emitted[2].1, emitted[2].2), (281, 3., 2, true));
    }
    #[test]
    fn decimal_point_does_not_create_an_extra_pause_or_inference() {
        let mut requests = Vec::new();
        let mut emitted = Vec::new();
        assert!(stream("The price is 12.50 today. Next.", 1000, 1.,
            |text| { requests.push(text.to_owned()); Ok(text.to_owned()) },
            |_, _, seed| Ok(vec![seed as f32 + 1.]), || true,
            |audio, index, last| { emitted.push((audio.to_vec(), index, last)); true }).unwrap());
        assert_eq!(requests, ["The price is 12.50 today.", "Next."]);
        assert_eq!(emitted[0], (vec![1.], 0, false));
        assert_eq!(emitted[1].0.len(), 221);
        assert!(emitted[1].0[..220].iter().all(|sample| *sample == 0.));
        assert_eq!((emitted[1].0[220], emitted[1].1, emitted[1].2), (2., 1, true));
    }
    #[test]
    fn long_sentence_boundary_respects_limit_through_stream() {
        let text = format!("{},remaining", "a".repeat(280));
        let mut requests = Vec::new();
        let mut emitted = Vec::new();
        assert!(stream(&text, 1000, 1.,
            |chunk| { requests.push(chunk.to_owned()); Ok(chunk.to_owned()) },
            |_, _, seed| Ok(vec![seed as f32 + 1.]), || true,
            |_, index, last| { emitted.push((index, last)); true }).unwrap());
        assert_eq!(requests.concat(), text);
        assert!(requests.iter().all(|chunk| chunk.encode_utf16().count() <= 280));
        assert_eq!(emitted, [(0, false), (1, true)]);
    }
    #[test]
    fn cancellation_after_inference_never_emits_stale_audio() {
        let active = Cell::new(true);
        let mut emitted = 0;
        let completed = stream("One. Two.", 24000, 1., |s| Ok(s.to_owned()),
            |_, _, _| { active.set(false); Ok(vec![0.5]) }, || active.get(),
            |_, _, _| { emitted += 1; true }).unwrap();
        assert!(!completed);
        assert_eq!(emitted, 0);
    }
    #[test]
    fn consumer_stop_and_invalid_pcm_do_not_continue() {
        let calls = Cell::new(0);
        assert!(!stream("One. Two.", 24000, 1., |s| Ok(s.to_owned()), |_, _, _| {
            calls.set(calls.get() + 1); Ok(vec![0.5])
        }, || true, |_, _, _| false).unwrap());
        assert_eq!(calls.get(), 1);
        assert!(stream("One.", 24000, 1., |s| Ok(s.to_owned()), |_, _, _| Ok(vec![f32::NAN]),
            || true, |_, _, _| true).is_err());
    }
}
