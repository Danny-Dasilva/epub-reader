//! mesm-tts: ten small English voices (Apache-2.0, mesmertech).
//!
//! All ten read the Misaki phonemes of the bundled Paradee US English frontend,
//! the British voices included, which is what they were trained on. Heart is the
//! v4 model, published only for a WebAssembly engine; `vendor/pdn` holds that
//! engine translated to C. The other nine are ONNX graphs. Every model reports
//! how long each phoneme lasts, so words are timed without an aligner.
use crate::{model_timing::{Boundaries, SpokenAudio, load_session}, paradee::{self, Paradee, Rendered}};
use ort::{session::Session, value::Tensor};
use std::{collections::HashMap, error::Error, path::{Path, PathBuf}, ptr::NonNull};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub const SAMPLE_RATE: u32 = 24_000;
pub const CONFIG_FILE: &str = "config.json";
const DURATION_TENSOR: &str = "durations";
/// Samples per duration frame.
const ENGINE_FRAME: usize = 600;
const GRAPH_FRAME: usize = 300;
/// The ONNX voices sound each phoneme this much after its reported frames: 40 ms,
/// measured with `examples/word_timing` as their median offset from Paradee's.
const GRAPH_DELAY: usize = SAMPLE_RATE as usize * 40 / 1000;
/// -35 dB.
const QUIET_BELOW_PEAK: f32 = 0.0178;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speaker {
    pub id: &'static str,
    pub name: &'static str,
    /// Name, accent and gender, as shown in the voice list.
    pub label: &'static str,
    /// Hundredths of a decibel that bring this voice to Paradee's loudness, so
    /// changing voice does not change the volume. Measured as median integrated
    /// loudness over 60 sentences of a book with `examples/mesm_vs_paradee`.
    gain: i16,
}
const fn speaker(id: &'static str, name: &'static str, label: &'static str, gain: i16) -> Speaker {
    Speaker { id, name, label, gain }
}
pub const SPEAKERS: [Speaker; 10] = [
    speaker("heart", "Heart", "Heart · US female", 40), speaker("wren", "Wren", "Wren · US female", -180),
    speaker("everly", "Everly", "Everly · US female", -260), speaker("hadley", "Hadley", "Hadley · US female", -250),
    speaker("miles", "Miles", "Miles · US male", -185), speaker("trevor", "Trevor", "Trevor · US male", -290),
    speaker("bryony", "Bryony", "Bryony · UK female", -310), speaker("maeve", "Maeve", "Maeve · UK female", -270),
    speaker("edwin", "Edwin", "Edwin · UK male", -460), speaker("hugh", "Hugh", "Hugh · UK male", -480),
];
pub const DEFAULT_SPEAKER: Speaker = SPEAKERS[0];

impl Speaker {
    /// Look up a saved voice. Settings saved for Chotu, which these voices
    /// replaced, move to the voice of the same accent and gender closest to it.
    pub fn from_id(id: &str) -> Option<Self> {
        let id = match id {
            "af_heart" => "heart", "af_bella" => "wren", "af_nicole" => "everly",
            "am_fenrir" => "trevor", "am_michael" | "am_adam" => "miles",
            "bf_emma" => "bryony", "bm_lewis" => "hugh",
            id => id,
        };
        SPEAKERS.into_iter().find(|speaker| speaker.id == id)
    }

    fn model_file(self) -> String {
        if self == DEFAULT_SPEAKER { "heart-v4.pdn".into() } else { format!("{}.onnx", self.id) }
    }
}

/// Files relative to the model directory.
pub fn files(speaker: Speaker) -> Vec<PathBuf> { vec![PathBuf::from(CONFIG_FILE), PathBuf::from(speaker.model_file())] }

enum Decoder { Engine(Engine), Graph(Session) }

pub struct Mesm {
    decoder: Decoder,
    vocab: HashMap<String, i64>,
    frontend: Paradee,
    speaker: Speaker,
}

impl Mesm {
    /// `frontend` is a Paradee model directory, whose US English dictionaries
    /// provide the pronunciation.
    pub fn load(dir: &Path, speaker: Speaker, frontend: &Path) -> Result<Self> {
        let config: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(CONFIG_FILE))?)?;
        if config["model_type"] != "mesm-tts" || config["sample_rate"] != SAMPLE_RATE {
            return Err("unexpected mesm-tts model configuration".into());
        }
        let vocab: HashMap<String, i64> = serde_json::from_value(config["vocab"].clone())?;
        let model = dir.join(speaker.model_file());
        let (decoder, frontend) = std::thread::scope(|scope| {
            let frontend = scope.spawn(|| Paradee::load_english_frontend(frontend).map_err(|error| error.to_string()));
            let decoder = if speaker == DEFAULT_SPEAKER {
                std::fs::read(&model).map_err(|error| format!("{}: {error}", model.display()))
                    .and_then(|bytes| Engine::new(&bytes).map_err(|error| error.to_string())).map(Decoder::Engine)
            } else { load_session(&model, DURATION_TENSOR).map(Decoder::Graph) };
            (decoder, frontend.join().unwrap_or_else(|_| Err("pronunciation loader stopped unexpectedly".into())))
        });
        Ok(Self { decoder: decoder?, vocab, frontend: frontend?, speaker })
    }

    pub fn speaker(&self) -> Speaker { self.speaker }

    /// Normalize, phonemize and speak one sentence.
    pub fn synthesize(&mut self, text: &str, speed: f32) -> Result<SpokenAudio> {
        if !speed.is_finite() || !(0.25..=4.0).contains(&speed) { return Err("invalid mesm-tts speed".into()); }
        let Self { decoder, vocab, frontend, speaker } = self;
        let gain = 10f32.powf(f32::from(speaker.gain) / 2000.);
        let delay = if matches!(decoder, Decoder::Graph(_)) { GRAPH_DELAY } else { 0 };
        let mut speech = frontend.speak_with(text, |phonemes| {
            let ids = paradee::token_ids(vocab, phonemes)?;
            let (mut pcm, boundaries) = match decoder {
                Decoder::Engine(engine) => engine.speak(&ids, speed)?,
                Decoder::Graph(session) => run_graph(session, ids, speed)?,
            };
            if pcm.is_empty() || pcm.iter().any(|x| !x.is_finite()) { return Err("invalid mesm-tts waveform".into()); }
            for sample in &mut pcm { *sample = soft_knee(*sample * gain); }
            // These models breathe quietly between sentences, some for over half
            // a second. Upstream counts speech as within 35 dB of the loudest.
            let quiet = pcm.iter().fold(0f32, |peak, x| peak.max(x.abs())) * QUIET_BELOW_PEAK;
            Ok(Rendered { pcm, boundaries, quiet })
        })?;
        let end = speech.pcm.len();
        for word in &mut speech.words { word.samples = (word.samples.start + delay).min(end - 1)..(word.samples.end + delay).min(end); }
        Ok(speech)
    }
}

/// Upstream's limiter: unchanged up to 0.9, and never past 1.
fn soft_knee(x: f32) -> f32 {
    if x.abs() <= 0.9 { x } else { x.signum() * (0.9 + 0.1 * ((x.abs() - 0.9) / 0.1).tanh()) }
}

fn run_graph(session: &mut Session, ids: Vec<i64>, speed: f32) -> Result<(Vec<f32>, Option<Boundaries>)> {
    let count = ids.len();
    let outputs = session.run(ort::inputs![
        "input_ids" => Tensor::from_array(([1usize, count], ids))?,
        "speed" => Tensor::from_array(([1usize], vec![speed]))?,
    ])?;
    let (_, samples) = outputs.get("waveform").ok_or("missing mesm-tts waveform")?.try_extract_tensor::<f32>()?;
    let boundaries = outputs.get(DURATION_TENSOR).and_then(|value| value.try_extract_tensor::<i64>().ok())
        .and_then(|(_, frames)| timed(frames, count, GRAPH_FRAME, samples.len()));
    Ok((samples.to_vec(), boundaries))
}

/// Durations are used only if they account for the rendered audio. The graphs
/// round it up to an even number of frames.
fn timed(frames: &[i64], count: usize, hop: usize, samples: usize) -> Option<Boundaries> {
    let mut boundaries = Boundaries::new(hop);
    (frames.len() == count && boundaries.extend(frames) && (boundaries.end()..=boundaries.end() + hop).contains(&samples)).then_some(boundaries)
}

#[repr(C)]
struct RawEngine { _private: [u8; 0] }
unsafe extern "C" {
    fn mesm_engine_new(weights: *const u8, weights_size: u32, tensors: *const u8, tensor_count: u32,
        ints: *const i32, int_count: u32, floats: *const f32, float_count: u32, capacity: u32) -> *mut RawEngine;
    fn mesm_engine_free(engine: *mut RawEngine);
    fn mesm_engine_speak(engine: *mut RawEngine, ids: *const i32, count: u32, speed: f32, seed: i32,
        wave: *mut *const f32, map: *mut *const i32, frames: *mut u32) -> u32;
}

/// The model's own engine with one set of weights loaded.
struct Engine { raw: NonNull<RawEngine>, capacity: usize }
// SAFETY: an engine owns all its memory and is only used through `&mut`.
unsafe impl Send for Engine {}
impl Drop for Engine {
    // SAFETY: `raw` came from `mesm_engine_new` and is freed once.
    fn drop(&mut self) { unsafe { mesm_engine_free(self.raw.as_ptr()) } }
}

#[derive(serde::Deserialize)]
struct Header { cfg: EngineConfig, tensors: Vec<TensorEntry> }
#[derive(serde::Deserialize)]
struct EngineConfig { text: TextConfig, icfg: Vec<i32>, fcfg: Vec<f32> }
#[derive(serde::Deserialize)]
struct TextConfig { max_pos: usize }
#[derive(serde::Deserialize)]
struct TensorEntry {
    name: String,
    dtype: String,
    #[serde(default)] shape: Option<Vec<i32>>,
    #[serde(default)] rows: i32,
    #[serde(default)] cols: i32,
    off: i32,
    #[serde(default)] bits: i32,
    #[serde(default)] group: i32,
    #[serde(default)] ngroups: i32,
    #[serde(default)] soff: i32,
}

impl TensorEntry {
    /// The engine's 64-byte description of a tensor: a name and nine integers.
    fn describe(&self) -> Result<[u8; 64]> {
        let kind = match self.dtype.as_str() {
            "f32" => 0, "f16" => 1, "q8" => 2, "q4" => 3, "i32" => 4, "q6" => 5,
            other => return Err(format!("unknown mesm-tts tensor type {other}").into()),
        };
        let count = self.shape.as_ref().map_or(self.rows * self.cols, |shape| shape.iter().product());
        let (rows, cols) = if self.rows != 0 { (self.rows, self.cols) } else { (1, count) };
        let mut out = [0; 64];
        let name = &self.name.as_bytes()[..self.name.len().min(23)];
        out[..name.len()].copy_from_slice(name);
        for (at, value) in [kind, rows, cols, self.off, self.bits, self.group, self.ngroups, self.soff, count].into_iter().enumerate() {
            out[24 + 4 * at..28 + 4 * at].copy_from_slice(&value.to_le_bytes());
        }
        Ok(out)
    }
}

impl Engine {
    fn new(file: &[u8]) -> Result<Self> {
        let header = file.strip_prefix(b"PDN1").and_then(|rest| rest.split_first_chunk::<4>()).and_then(|(size, rest)|
            rest.split_at_checked(u32::from_le_bytes(*size) as usize));
        let (json, weights) = header.ok_or("not a mesm-tts engine model")?;
        let Header { cfg, tensors } = serde_json::from_slice(json)?;
        let mut described = Vec::with_capacity(64 * tensors.len());
        for tensor in &tensors { described.extend(tensor.describe()?); }
        // The engine reads a few optional settings past the published ones.
        let mut ints = cfg.icfg;
        ints.extend([0; 8]);
        let capacity = cfg.text.max_pos;
        // SAFETY: every pointer is valid for the length passed with it, and the
        // engine copies them all before returning.
        let raw = unsafe {
            mesm_engine_new(weights.as_ptr(), u32::try_from(weights.len())?, described.as_ptr(), u32::try_from(tensors.len())?,
                ints.as_ptr(), u32::try_from(ints.len())?, cfg.fcfg.as_ptr(), u32::try_from(cfg.fcfg.len())?, u32::try_from(capacity)?)
        };
        Ok(Self { raw: NonNull::new(raw).ok_or("the mesm-tts engine rejected its model")?, capacity })
    }

    fn speak(&mut self, ids: &[i64], speed: f32) -> Result<(Vec<f32>, Option<Boundaries>)> {
        let ids = ids.iter().map(|&id| i32::try_from(id)).collect::<std::result::Result<Vec<_>, _>>()?;
        if ids.len() > self.capacity { return Err("mesm-tts input is too long".into()); }
        let (mut wave, mut map, mut frames) = (std::ptr::null(), std::ptr::null(), 0);
        // The same seed every time: a sentence always sounds the same.
        // SAFETY: `ids` is valid for its length and the outputs are written
        // before a nonzero return.
        let samples = unsafe {
            mesm_engine_speak(self.raw.as_ptr(), ids.as_ptr(), ids.len() as u32, speed, 1, &mut wave, &mut map, &mut frames)
        } as usize;
        if samples == 0 || samples > 10_000_000 || wave.is_null() { return Err("the mesm-tts engine failed".into()); }
        // SAFETY: the shim checked both ranges against the engine's memory,
        // which does not change before they are copied here.
        let (pcm, map) = unsafe {
            (std::slice::from_raw_parts(wave, samples).to_vec(),
                if map.is_null() { &[][..] } else { std::slice::from_raw_parts(map, frames as usize) })
        };
        Ok((pcm, durations(map, ids.len()).and_then(|frames| timed(&frames, ids.len(), ENGINE_FRAME, samples))))
    }
}

/// Frames per phoneme, from the phoneme each frame belongs to.
fn durations(map: &[i32], count: usize) -> Option<Vec<i64>> {
    if !map.is_sorted() { return None; }
    let mut frames = vec![0; count];
    for &phoneme in map { *frames.get_mut(usize::try_from(phoneme).ok()?)? += 1; }
    Some(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ten_voices_and_every_chotu_voice_has_a_successor() {
        assert_eq!(DEFAULT_SPEAKER.id, "heart");
        let mut ids: Vec<_> = SPEAKERS.iter().map(|speaker| speaker.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 10);
        for speaker in SPEAKERS { assert_eq!(Speaker::from_id(speaker.id), Some(speaker)); }
        for old in ["af_heart", "af_bella", "af_nicole", "am_fenrir", "am_michael", "am_adam", "bf_emma", "bm_lewis"] {
            let new = Speaker::from_id(old).unwrap();
            let kind = format!(" · {} {}", if old.starts_with('b') { "UK" } else { "US" }, if old[1..].starts_with('m') { "male" } else { "female" });
            assert_eq!(new.label, format!("{}{kind}", new.name), "{old}");
        }
        assert_eq!(Speaker::from_id("nobody"), None);
    }

    #[test]
    fn frame_maps_become_durations() {
        assert_eq!(durations(&[0, 0, 1, 2, 2, 2], 3), Some(vec![2, 1, 3]));
        assert_eq!(durations(&[0, 2], 3), Some(vec![1, 0, 1]));
        for bad in [&[0, 1, 0, 2][..], &[1, 3], &[-1, 0]] { assert_eq!(durations(bad, 3), None, "{bad:?}"); }
        assert!(timed(&[1, 2], 2, 300, 900).is_some());
        assert!(timed(&[1, 2], 2, 300, 1200).is_some());
        assert!(timed(&[1, 2], 2, 300, 1500).is_none());
        assert!(timed(&[1, 2], 3, 300, 900).is_none());
    }

    #[test]
    fn peaks_are_rounded_off_below_full_scale() {
        assert_eq!(soft_knee(0.5), 0.5);
        assert!(soft_knee(3.) <= 1. && soft_knee(-3.) >= -1.);
        assert!(soft_knee(1.) > 0.9);
    }

    #[test]
    fn a_damaged_model_is_an_error() {
        assert!(Engine::new(b"PDN1").is_err());
        assert!(Engine::new(b"nope").is_err());
        let json = br#"{"cfg":{"text":{"max_pos":512},"icfg":[1,2,3],"fcfg":[1.0]},"tensors":[]}"#;
        let mut file = b"PDN1".to_vec();
        file.extend((json.len() as u32).to_le_bytes());
        file.extend(json);
        assert!(Engine::new(&file).is_err());
    }

    /// Requires MESM_MODEL_DIR, PARADEE_MODEL_DIR and ORT_DYLIB_PATH.
    #[test]
    #[ignore = "requires mesm-tts, Paradee frontend assets and ONNX Runtime"]
    fn every_voice_times_its_own_words() {
        let dir = |name| PathBuf::from(std::env::var_os(name).expect(name));
        let text = "It was 1984, and the old lighthouse keeper climbed the stairs.";
        for speaker in SPEAKERS {
            let mut tts = Mesm::load(&dir("MESM_MODEL_DIR"), speaker, &dir("PARADEE_MODEL_DIR")).unwrap();
            let SpokenAudio { pcm, words } = tts.synthesize(text, 1.).unwrap();
            let displayed: Vec<&str> = words.iter().map(|word| &text[word.source_bytes.clone()]).collect();
            assert_eq!(displayed, ["It", "was", "1984", "and", "the", "old", "lighthouse", "keeper", "climbed", "the", "stairs"], "{}", speaker.id);
            assert!(words.windows(2).all(|pair| pair[0].samples.end <= pair[1].samples.start));
            assert!(words.last().unwrap().samples.end <= pcm.len());
            let seconds = |pcm: &[f32]| pcm.len() as f32 / SAMPLE_RATE as f32;
            assert!((2.0..8.0).contains(&seconds(&pcm)), "{} {}s", speaker.id, seconds(&pcm));
            assert!(pcm.iter().all(|x| x.abs() <= 1.));
            let faster = tts.synthesize(text, 1.5).unwrap();
            assert!(seconds(&faster.pcm) < seconds(&pcm) * 0.8, "{}", speaker.id);
            assert_eq!(faster.words.len(), words.len());
        }
    }
}
