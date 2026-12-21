//! Chotu-TTS v0.3 streaming ONNX decoder (Apache-2.0, KingNish).
//!
//! The graph consumes Kokoro/Misaki phoneme ids in committed windows and carries
//! its encoder, decoder and vocoder state between calls. Text normalization and
//! pronunciation reuse the bundled Paradee US English Misaki frontend, which is
//! the phoneme set this model was trained on. The graph returns PCM only; word
//! timing comes from the app's independent acoustic aligner.
use crate::paradee::Paradee;
use ort::{session::Session, value::{DynValue, Tensor}};
use std::{collections::HashMap, error::Error, path::{Path, PathBuf}};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub const SAMPLE_RATE: u32 = 24_000;
pub const MODEL_FILE: &str = "chotu_tts_v0_3_int8_mm.onnx";
pub const VOCAB_FILE: &str = "vocab.json";
pub const CONFIG_FILE: &str = "config.json";
const VOICE_DIM: usize = 224;
/// Upstream `OnnxBackend` defaults: first commit of two phonemes, growing by
/// eight per call, with a two-phoneme lookahead halo.
const FIRST_COMMIT: usize = 2;
const COMMIT_GROWTH: usize = 8;
const LOOKAHEAD: usize = 2;
/// Bound one sentence's input; the stream itself has no context limit.
const MAX_TOKENS: usize = 4_000;
/// Raw Chotu speech measures about 5 dB above Paradee's active-speech RMS
/// (0.097–0.111 vs 0.057 on the same phonemes) and peaks reach 0.95. A fixed
/// per-model gain keeps the voices at a consistent level without flattening
/// sentence-to-sentence dynamics; see `level_matches_bundled_voice`.
pub const OUTPUT_GAIN: f32 = 0.6;
/// Sample ceiling after gain (about -1.5 dBFS).
const PEAK_CEILING: f32 = 0.84;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speaker {
    pub id: &'static str,
    pub name: &'static str,
}
const fn speaker(id: &'static str, name: &'static str) -> Speaker { Speaker { id, name } }
/// US English voices. The British vectors (bf_emma, bm_lewis) expect British
/// Misaki pronunciation, which this US frontend does not provide.
pub const SPEAKERS: [Speaker; 6] = [
    speaker("af_heart", "Heart"), speaker("af_bella", "Bella"), speaker("af_nicole", "Nicole"),
    speaker("am_fenrir", "Fenrir"), speaker("am_michael", "Michael"), speaker("am_adam", "Adam"),
];
pub const DEFAULT_SPEAKER: Speaker = SPEAKERS[0];

/// Files relative to the Chotu model directory.
pub fn files(speaker: Speaker) -> Vec<PathBuf> {
    vec![PathBuf::from(MODEL_FILE), PathBuf::from(VOCAB_FILE), PathBuf::from(CONFIG_FILE),
        PathBuf::from(format!("voices/{}.bin", speaker.id))]
}

struct StateInput {
    name: String,
    output: String,
    shape: Vec<i64>,
    int64: bool,
}

enum State {
    F32(Vec<i64>, Vec<f32>),
    I64(Vec<i64>, Vec<i64>),
}

pub struct Chotu {
    session: Session,
    vocab: HashMap<char, i64>,
    voice: Vec<f32>,
    states: Vec<StateInput>,
    frontend: Option<Paradee>,
    speaker: Speaker,
}

fn read_voice(path: &Path) -> Result<Vec<f32>> {
    let bytes = std::fs::read(path)?;
    if bytes.len() != VOICE_DIM * 4 {
        return Err(format!("Chotu voice {} has {} bytes, expected {}", path.display(), bytes.len(), VOICE_DIM * 4).into());
    }
    let voice: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    if voice.iter().any(|v| !v.is_finite()) { return Err("Chotu voice vector is not finite".into()); }
    Ok(voice)
}

impl Chotu {
    /// Load the model and one voice. `frontend` is a Paradee model directory
    /// whose US Misaki dictionaries and fallback G2P provide pronunciation;
    /// without one, only `synthesize_phonemes` is available.
    pub fn load(dir: &Path, speaker: Speaker, frontend: Option<&Path>) -> Result<Self> {
        let config: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(CONFIG_FILE))?)?;
        if config["model"] != "Chotu-TTS-v0.3" || config["sample_rate"] != SAMPLE_RATE
            || config["predictor_config"]["voice_dim"] != VOICE_DIM
        {
            return Err("unexpected Chotu model configuration".into());
        }
        let raw: HashMap<String, i64> = serde_json::from_slice(&std::fs::read(dir.join(VOCAB_FILE))?)?;
        let mut vocab = HashMap::with_capacity(raw.len());
        for (key, id) in raw {
            let mut chars = key.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => { vocab.insert(c, id); }
                _ => return Err("Chotu vocabulary entries must be single characters".into()),
            }
        }
        let voice = read_voice(&dir.join(format!("voices/{}.bin", speaker.id)))?;
        let session = Session::builder()?.with_intra_threads(1)?.commit_from_file(dir.join(MODEL_FILE))?;
        let schema = config["io_schema"]["inputs"].as_array().ok_or("Chotu config lacks io_schema")?;
        let mut states = Vec::new();
        for input in schema {
            let name = input["name"].as_str().ok_or("invalid Chotu input name")?;
            if matches!(name, "phoneme_chunk" | "voice_vec" | "commit_len") { continue; }
            let shape = input["shape"].as_array().ok_or("invalid Chotu state shape")?
                .iter().map(|d| d.as_i64().ok_or("dynamic Chotu state shape")).collect::<std::result::Result<Vec<_>, _>>()?;
            let int64 = input["type"] == "tensor(int64)";
            if !int64 && input["type"] != "tensor(float)" { return Err("unexpected Chotu state type".into()); }
            states.push(StateInput { name: name.into(), output: format!("new_{name}"), shape, int64 });
        }
        if states.is_empty() { return Err("Chotu graph exposes no streaming state".into()); }
        let frontend = frontend.map(Paradee::load_english_frontend).transpose()?;
        Ok(Self { session, vocab, voice, states, frontend, speaker })
    }

    pub fn speaker(&self) -> Speaker { self.speaker }
    pub fn sample_rate(&self) -> u32 { SAMPLE_RATE }

    /// Convert Misaki phonemes to ids; unsupported characters are rejected
    /// rather than silently dropped so a mispronunciation cannot go unnoticed.
    fn ids(&self, phonemes: &str) -> Result<Vec<i64>> {
        let mut ids = vec![0];
        for c in phonemes.chars() {
            ids.push(*self.vocab.get(&c).ok_or_else(|| format!("unsupported Chotu phoneme {c:?}"))?);
            if ids.len() > MAX_TOKENS + 1 { return Err("Chotu sentence exceeds its token bound".into()); }
        }
        if ids.len() == 1 { return Err("empty Chotu phonemes".into()); }
        ids.push(0);
        Ok(ids)
    }

    /// Stream one utterance through the stateful graph and return raw PCM.
    pub fn synthesize_phonemes(&mut self, phonemes: &str) -> Result<Vec<f32>> {
        let ids = self.ids(phonemes)?;
        let mut state: Vec<State> = self.states.iter().map(|input| {
            let count = input.shape.iter().product::<i64>().max(0) as usize;
            if input.int64 { State::I64(input.shape.clone(), vec![0; count]) }
            else { State::F32(input.shape.clone(), vec![0.; count]) }
        }).collect();
        let mut pcm = Vec::new();
        let (mut position, mut commit) = (0usize, FIRST_COMMIT);
        while position < ids.len() {
            let committed = commit.min(ids.len() - position);
            let window = ids[position..(position + committed + LOOKAHEAD).min(ids.len())].to_vec();
            let mut inputs: Vec<(String, DynValue)> = vec![
                ("phoneme_chunk".into(), Tensor::from_array(([1usize, window.len()], window))?.into_dyn()),
                ("voice_vec".into(), Tensor::from_array(([1usize, VOICE_DIM], self.voice.clone()))?.into_dyn()),
                ("commit_len".into(), Tensor::from_array(([1usize], vec![committed as i64]))?.into_dyn()),
            ];
            for (input, value) in self.states.iter().zip(state.drain(..)) {
                let tensor = match value {
                    State::F32(shape, data) => Tensor::from_array((shape, data))?.into_dyn(),
                    State::I64(shape, data) => Tensor::from_array((shape, data))?.into_dyn(),
                };
                inputs.push((input.name.clone(), tensor));
            }
            let outputs = self.session.run(inputs)?;
            let (_, audio) = outputs.get("audio_chunk").ok_or("Chotu graph returned no audio")?
                .try_extract_tensor::<f32>()?;
            if audio.iter().any(|x| !x.is_finite()) { return Err("Chotu produced non-finite audio".into()); }
            pcm.extend_from_slice(audio);
            for input in &self.states {
                let value = outputs.get(input.output.as_str()).ok_or("Chotu graph omitted a state output")?;
                state.push(if input.int64 {
                    let (shape, data) = value.try_extract_tensor::<i64>()?;
                    State::I64(shape.to_vec(), data.to_vec())
                } else {
                    let (shape, data) = value.try_extract_tensor::<f32>()?;
                    State::F32(shape.to_vec(), data.to_vec())
                });
            }
            position += committed;
            commit += COMMIT_GROWTH;
        }
        if pcm.is_empty() { return Err("Chotu produced no audio".into()); }
        Ok(pcm)
    }

    /// Normalize, phonemize and speak one sentence. Chotu has no speed input:
    /// it always generates at its natural rate, and playback speed is applied
    /// by the audio output instead.
    pub fn synthesize(&mut self, text: &str) -> Result<Vec<f32>> {
        if crate::paradee::is_nonverbal(text) {
            return Ok(vec![0.; SAMPLE_RATE as usize / 20]);
        }
        let frontend = self.frontend.as_mut().ok_or("Chotu needs the bundled English pronunciation frontend")?;
        let pieces = frontend.english_phoneme_pieces(text)?;
        if pieces.is_empty() { return Err("empty Chotu text".into()); }
        let raw = self.synthesize_phonemes(&pieces.join(" "))?;
        Ok(finish_pcm(crate::paradee::compact_waveform_edges(&raw, 180)))
    }
}

/// Apply the fixed level match and a sample ceiling.
fn finish_pcm(samples: &[f32]) -> Vec<f32> {
    samples.iter().map(|s| (s * OUTPUT_GAIN).clamp(-PEAK_CEILING, PEAK_CEILING)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speakers_are_us_english_and_heart_is_default() {
        assert_eq!(DEFAULT_SPEAKER.id, "af_heart");
        assert!(SPEAKERS.iter().all(|s| s.id.starts_with("af_") || s.id.starts_with("am_")));
        let files = files(DEFAULT_SPEAKER);
        assert!(files.contains(&PathBuf::from("voices/af_heart.bin")));
        assert!(files.contains(&PathBuf::from(MODEL_FILE)));
    }

    #[test]
    fn level_match_scales_and_bounds_peaks() {
        let out = finish_pcm(&[0.1, -0.5, 1.0, -1.0]);
        assert!((out[0] - 0.06).abs() < 1e-6);
        assert!((out[1] + 0.3).abs() < 1e-6);
        assert_eq!(out[2], 0.6);
        assert_eq!(out[3], -0.6);
        assert_eq!(finish_pcm(&[2.0])[0], PEAK_CEILING);
    }

    fn model_dir() -> Option<PathBuf> {
        let dir = std::env::var_os("CHOTU_MODEL_DIR").map(PathBuf::from)?;
        dir.join(MODEL_FILE).is_file().then_some(dir)
    }

    /// Requires CHOTU_MODEL_DIR, PARADEE_MODEL_DIR and ORT_DYLIB_PATH.
    #[test]
    #[ignore = "requires Chotu, Paradee frontend assets and ONNX Runtime"]
    fn speaks_a_sentence_with_the_bundled_frontend() {
        let dir = model_dir().expect("CHOTU_MODEL_DIR");
        let frontend = PathBuf::from(std::env::var_os("PARADEE_MODEL_DIR").expect("PARADEE_MODEL_DIR"));
        let mut tts = Chotu::load(&dir, DEFAULT_SPEAKER, Some(&frontend)).unwrap();
        let pcm = tts.synthesize("It was 1984, and the old lighthouse keeper climbed the stairs.").unwrap();
        let seconds = pcm.len() as f32 / SAMPLE_RATE as f32;
        assert!((2.0..8.0).contains(&seconds), "{seconds}s");
        assert!(pcm.iter().all(|s| s.is_finite() && s.abs() <= PEAK_CEILING));
        let rms = (pcm.iter().map(|s| s * s).sum::<f32>() / pcm.len() as f32).sqrt();
        assert!(rms > 0.01, "rms {rms}");
        assert!(tts.synthesize_phonemes("ʕ").is_err());
    }
}
