//! Experimental Sky v3 duration and decoder graphs.
//!
//! This accepts already phonemized input. An instrumented compatible graph
//! can expose optional token timings; mapping these to source words and
//! validating their acoustic accuracy are separate tasks.
use ort::{session::Session, value::Tensor};
use std::{collections::HashMap, error::Error, ops::Range, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkyTokenTiming { pub phonemes: Range<usize>, pub samples: Range<usize> }

pub struct SkyAudio {
    pub pcm: Vec<f32>, pub tokens: usize, pub frames: usize,
    /// Model-derived phoneme token estimates, not verified word boundaries.
    pub token_timings: Option<Vec<SkyTokenTiming>>,
}

pub struct SkyV3 {
    duration: Session,
    decoder: Session,
    symbols: HashMap<char, i64>,
    add_blank: bool,
    channels: usize,
    sample_rate: u32,
    hop_length: Option<usize>,
}

/// Convert token-frame durations into ranges on the actual PCM timeline.
/// Blank tokens consume time but are not assigned to adjacent phonemes.
fn token_timings(phonemes: &str, add_blank: bool, durations: &[f32],
    frames: usize, hop: usize, samples: usize) -> Option<Vec<SkyTokenTiming>> {
    let count = phonemes.chars().count();
    let expected = if add_blank { count.checked_mul(2)?.checked_add(1)? } else { count };
    if count == 0 || durations.len() != expected || hop == 0 || frames.checked_mul(hop)? != samples {
        return None;
    }
    let mut checked = Vec::with_capacity(durations.len());
    let mut total = 0usize;
    for &duration in durations {
        if !duration.is_finite() || duration < 0. || duration.fract() != 0. || duration > frames as f32 {
            return None;
        }
        let duration = duration as usize;
        total = total.checked_add(duration)?;
        checked.push(duration);
    }
    if total != frames { return None; }
    let mut cursor = 0usize;
    let mut result = Vec::with_capacity(count);
    for (index, (start, ch)) in phonemes.char_indices().enumerate() {
        if add_blank { cursor = cursor.checked_add(checked[index * 2].checked_mul(hop)?)?; }
        let duration = checked[if add_blank { index * 2 + 1 } else { index }].checked_mul(hop)?;
        let end = cursor.checked_add(duration)?;
        result.push(SkyTokenTiming { phonemes: start..start + ch.len_utf8(), samples: cursor..end });
        cursor = end;
    }
    Some(result)
}

fn token_ids(symbols: &HashMap<char, i64>, add_blank: bool, phonemes: &str) -> Result<Vec<i64>> {
    let mut ids = Vec::new();
    for ch in phonemes.chars() {
        let id = *symbols.get(&ch).ok_or("unsupported phoneme")?;
        if add_blank { ids.push(0); }
        ids.push(id);
        if ids.len() > 2048 { return Err("invalid token count".into()); }
    }
    if ids.is_empty() { return Err("invalid token count".into()); }
    if add_blank { ids.push(0); }
    if ids.len() > 2048 { return Err("invalid token count".into()); }
    Ok(ids)
}

impl SkyV3 {
    pub fn load(root: impl AsRef<Path>, threads: usize) -> Result<Self> {
        Self::load_reporting(root, threads, |_| {})
    }

    pub fn load_reporting(root: impl AsRef<Path>, threads: usize, mut report: impl FnMut(crate::LoadStage)) -> Result<Self> {
        if !(1..=8).contains(&threads) { return Err("unsupported thread count".into()); }
        let root = root.as_ref();
        report(crate::LoadStage { label: "Loading Sky metadata", completed: 0, total: 3 });
        let config: serde_json::Value = serde_json::from_slice(&std::fs::read(root.join("config.json"))?)?;
        let inventory: serde_json::Value = serde_json::from_slice(&std::fs::read(root.join("symbols.json"))?)?;
        let entries = inventory["symbols"].as_array().ok_or("missing symbols")?;
        if inventory["count"].as_u64() != Some(entries.len() as u64) { return Err("invalid inventory".into()); }
        let mut symbols = HashMap::new();
        for (index, entry) in entries.iter().enumerate() {
            let symbol = entry.as_str().ok_or("invalid symbol")?;
            let mut chars = symbol.chars();
            let ch = chars.next().ok_or("empty symbol")?;
            if chars.next().is_some() { return Err("multi-character symbol".into()); }
            symbols.entry(ch).or_insert(i64::try_from(index)?);
        }
        let sample_rate = u32::try_from(config["data"]["sampling_rate"].as_u64().ok_or("missing sample rate")?)?;
        if !(8_000..=96_000).contains(&sample_rate) { return Err("invalid sample rate".into()); }
        let channels = usize::try_from(config["model"]["inter_channels"].as_u64().ok_or("missing channels")?)?;
        if channels == 0 || channels > 1024 { return Err("invalid channel count".into()); }
        let add_blank = config["data"]["add_blank"].as_bool().ok_or("missing blank setting")?;
        let hop_length = config["data"]["hop_length"].as_u64().and_then(|n| usize::try_from(n).ok())
            .filter(|&hop| (1..=4096).contains(&hop));
        report(crate::LoadStage { label: "Loading Sky duration model", completed: 1, total: 3 });
        let duration = Session::builder()?.with_intra_threads(threads)?.commit_from_file(root.join("onnx/duration.onnx"))?;
        report(crate::LoadStage { label: "Loading Sky decoder", completed: 2, total: 3 });
        let decoder = Session::builder()?.with_intra_threads(threads)?.commit_from_file(root.join("onnx/decode.onnx"))?;
        Ok(Self { duration, decoder, symbols, add_blank, channels, sample_rate, hop_length })
    }

    pub fn sample_rate(&self) -> u32 { self.sample_rate }

    /// Presence alone does not validate timings; each tensor is checked
    /// against generated frames and PCM before being exposed.
    pub fn has_token_timing_output(&self) -> bool {
        self.hop_length.is_some() && self.duration.outputs().iter().any(|output| output.name() == "/Ceil_output_0")
    }

    /// Generate bounded web-style chunks without claiming word timings.
    pub fn stream_text(&mut self, text: &str, speed: f64,
        phonemize: impl FnMut(&str) -> Result<String>, active: impl FnMut() -> bool,
        consume: impl FnMut(&[f32], usize, bool) -> bool) -> Result<bool> {
        crate::sky_stream::stream(text, self.sample_rate, speed, phonemize,
            |phonemes, speed, seed| Ok(self.synthesize_phonemes(phonemes, speed, seed)?.pcm), active, consume)
    }

    /// One already-phonemized chunk. Unknown symbols are rejected so callers
    /// cannot silently generate speech inconsistent with source highlighting.
    pub fn synthesize_phonemes(&mut self, phonemes: &str, speed: f64, seed: u32) -> Result<SkyAudio> {
        if !speed.is_finite() || speed <= 0. { return Err("invalid generation speed".into()); }
        let ids = token_ids(&self.symbols, self.add_blank, phonemes)?;
        let tokens = ids.len();
        let outputs = self.duration.run(ort::inputs![
            "tokens" => Tensor::from_array(([1usize, tokens], ids))?,
            "lengths" => Tensor::from_array(([1usize], vec![tokens as i64]))?,
            "length_scale" => Tensor::from_array((Vec::<usize>::new(), vec![(1. / speed.clamp(0.5, 2.)) as f32]))?
        ])?;
        let extract = |name: &str| -> Result<(Vec<usize>, usize)> {
            let (shape, values) = outputs.get(name).ok_or("missing duration output")?.try_extract_tensor::<f32>()?;
            let shape = shape.iter().map(|v| usize::try_from(*v)).collect::<std::result::Result<Vec<_>, _>>()?;
            if values.is_empty() || values.iter().any(|v| !v.is_finite()) { return Err("invalid duration output".into()); }
            Ok((shape, values.len()))
        };
        let (shape, m_len) = extract("m_p_exp")?;
        let (logs_shape, _) = extract("logs_p_exp")?;
        let (mask_shape, _) = extract("y_mask")?;
        if shape.len() != 3 || shape[0] != 1 || shape[1] != self.channels || shape != logs_shape
            || shape[2] == 0 || shape[2] > 5625 || mask_shape != [1, 1, shape[2]] {
            return Err("unexpected duration dimensions".into());
        }
        let frames = shape[2];
        let noise = crate::sky_math::gaussian_noise(m_len, seed);
        let output = self.decoder.run(ort::inputs![
            "m_p_exp" => outputs.get("m_p_exp").ok_or("missing duration output")?,
            "logs_p_exp" => outputs.get("logs_p_exp").ok_or("missing duration output")?,
            "y_mask" => outputs.get("y_mask").ok_or("missing duration output")?,
            "zp_noise" => Tensor::from_array((shape, noise))?,
            "noise_scale" => Tensor::from_array((Vec::<usize>::new(), vec![0.667f32]))?
        ])?;
        let (_, pcm) = output.get("waveform").ok_or("missing waveform")?.try_extract_tensor::<f32>()?;
        if pcm.is_empty() || pcm.len() > 2_000_000 || pcm.iter().any(|v| !v.is_finite()) { return Err("invalid PCM".into()); }
        let mut pcm: Vec<f32> = pcm.iter().map(|v| v.clamp(-1., 1.)).collect();
        crate::sky_math::edge_fade(&mut pcm, self.sample_rate);
        let token_timings = self.hop_length.and_then(|hop| {
            let (shape, durations) = outputs.get("/Ceil_output_0")?.try_extract_tensor::<f32>().ok()?;
            if !shape.iter().copied().eq([1, 1, i64::try_from(tokens).ok()?]) { return None; }
            token_timings(phonemes, self.add_blank, durations, frames, hop, pcm.len())
        });
        Ok(SkyAudio { pcm, tokens, frames, token_timings })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tokenization_inserts_blanks_and_rejects_unsupported_or_oversized_input() {
        let symbols = HashMap::from([('a', 1), ('ɪ', 2)]);
        assert_eq!(token_ids(&symbols, true, "aɪ").unwrap(), [0, 1, 0, 2, 0]);
        assert_eq!(token_ids(&symbols, false, "aɪ").unwrap(), [1, 2]);
        assert!(token_ids(&symbols, true, "").is_err());
        assert!(token_ids(&symbols, true, "a?").is_err());
        assert!(token_ids(&symbols, true, &"a".repeat(1024)).is_err());
    }

    #[test]
    fn token_durations_preserve_utf8_ranges_and_leave_blanks_unassigned() {
        let timings = token_timings("aɪ", true, &[1., 2., 3., 4., 5.], 15, 10, 150).unwrap();
        assert_eq!(timings, vec![
            SkyTokenTiming { phonemes: 0..1, samples: 10..30 },
            SkyTokenTiming { phonemes: 1..3, samples: 60..100 },
        ]);
        assert_eq!(token_timings("aɪ", false, &[2., 4.], 6, 10, 60).unwrap(), vec![
            SkyTokenTiming { phonemes: 0..1, samples: 0..20 },
            SkyTokenTiming { phonemes: 1..3, samples: 20..60 },
        ]);
    }

    #[test]
    fn malformed_durations_never_produce_timing_metadata() {
        assert!(token_timings("a", true, &[1., 2.], 3, 10, 30).is_none());
        assert!(token_timings("a", true, &[1., f32::NAN, 2.], 3, 10, 30).is_none());
        assert!(token_timings("a", true, &[1., -1., 3.], 3, 10, 30).is_none());
        assert!(token_timings("a", true, &[1., 0.5, 1.5], 3, 10, 30).is_none());
        assert!(token_timings("a", true, &[1., 1., 1.], 4, 10, 40).is_none());
        assert!(token_timings("a", true, &[1., 1., 1.], 3, 10, 29).is_none());
        assert!(token_timings("a", true, &[1., 1., 1.], 3, 0, 0).is_none());
    }
}
