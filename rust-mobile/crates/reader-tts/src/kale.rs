//! Kale 1 Nano's int8 decoder and its published US and UK pronunciation frontend.
use base64::Engine;
use ort::{session::Session, value::Tensor};
use rquickjs::{Context, Function, Object, Runtime};
use std::{collections::HashMap, error::Error, fs, path::{Path, PathBuf}};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const MAX_TOKENS: usize = 510;
const STYLE_WIDTH: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speaker {
    pub id: &'static str,
    pub name: &'static str,
    pub british: bool,
}
const fn speaker(id: &'static str, name: &'static str, british: bool) -> Speaker {
    Speaker { id, name, british }
}
pub const SPEAKERS: [Speaker; 10] = [
    speaker("s057b", "Kenzie", false), speaker("f06", "Simone", false),
    speaker("d03", "Amy", true), speaker("w165", "Frankie", false),
    speaker("w602", "Darlene", false), speaker("m3", "Owen", false),
    speaker("t071", "Toby", false), speaker("d13", "Jack", true),
    speaker("x328", "Earl", false), speaker("h013f", "Magnus", false),
];
pub const DEFAULT_SPEAKER: Speaker = SPEAKERS[0];

fn frontend_files(speaker: Speaker) -> [PathBuf; 4] {
    let root = if speaker.british { "frontend/words/en-gb" } else { "frontend/words" };
    ["lexicon.tsv", "override.public.tsv", "terms.tsv", "g2p.bin"].map(|name| Path::new(root).join(name))
}
pub fn files(speaker: Speaker) -> Vec<PathBuf> {
    let mut files = ["kale-tts-1-nano.onnx", "voices.json", "tokenizer.json", "python/kale_frontend.js"]
        .map(PathBuf::from).to_vec();
    files.extend(frontend_files(speaker));
    files.push(PathBuf::from(format!("voices/{}.bin", speaker.id)));
    files.push(PathBuf::from(format!("voices/{}.extra.bin", speaker.id)));
    files
}
impl Speaker {
    pub fn accent(self) -> &'static str { if self.british { "en-gb" } else { "en-us" } }
}

pub struct Kale {
    session: Session,
    frontend: Context,
    tokenizer: HashMap<char, i64>,
    style: Vec<f32>,
    extra: [f32; 84],
    speaker: Speaker,
}

impl Kale {
    pub fn load(path: &Path, speaker: Speaker) -> Result<Self> {
        let manifest: serde_json::Value = serde_json::from_slice(&fs::read(path.join("voices.json"))?)?;
        if manifest["phonemes"] != "kokoro-native" || !manifest["voices"].as_array().is_some_and(|voices|
            voices.iter().any(|voice| voice["id"] == speaker.id && voice["accent"] == speaker.accent()))
        {
            return Err("Unexpected Kale speaker manifest".into());
        }
        let tokenizer: serde_json::Value = serde_json::from_slice(&fs::read(path.join("tokenizer.json"))?)?;
        let tokenizer = tokenizer["model"]["vocab"].as_object().ok_or("Missing Kale vocabulary")?
            .iter().filter_map(|(symbol, id)| {
                let mut chars = symbol.chars();
                let c = chars.next()?;
                chars.next().is_none().then_some((c, id.as_i64()?))
            }).collect::<HashMap<_, _>>();
        if tokenizer.is_empty() { return Err("Empty Kale vocabulary".into()); }
        let style = voice_floats(&path.join(format!("voices/{}.bin", speaker.id)), MAX_TOKENS * STYLE_WIDTH)?;
        let extra = voice_floats(&path.join(format!("voices/{}.extra.bin", speaker.id)), 84)?
            .try_into().map_err(|_| "Invalid Kale speaker prosody")?;

        let runtime = Runtime::new()?;
        runtime.set_memory_limit(192 * 1024 * 1024);
        runtime.set_max_stack_size(1024 * 1024);
        let frontend = Context::full(&runtime)?;
        let [lexicon, overrides, terms, g2p] = frontend_files(speaker).map(|relative| path.join(relative));
        let args = (fs::read_to_string(lexicon)?, fs::read_to_string(overrides)?,
            fs::read_to_string(terms)?, base64::engine::general_purpose::STANDARD.encode(fs::read(g2p)?));
        let script = fs::read(path.join("python/kale_frontend.js"))?;
        frontend.with(|ctx| -> rquickjs::Result<()> {
            ctx.eval::<(), _>(script)?;
            let frontend: Object = ctx.globals().get("kaleFrontEnd")?;
            let init: Function = frontend.get(if speaker.british { "initGb" } else { "init" })?;
            init.call::<_, bool>(args)?;
            Ok(())
        }).map_err(|error| format!("Kale pronunciation setup failed: {error}"))?;
        let session = Session::builder()?.with_intra_threads(1)?
            .commit_from_file(path.join("kale-tts-1-nano.onnx"))?;
        Ok(Self { session, frontend, tokenizer, style, extra, speaker })
    }

    pub fn synthesize(&mut self, text: &str, speed: f32) -> Result<Vec<f32>> {
        if !speed.is_finite() || !(0.25..=4.0).contains(&speed) || text.len() > 64 * 1024 {
            return Err("Unsupported Kale input length or speed".into());
        }
        if crate::paradee::is_nonverbal(text) {
            return Ok(vec![0.0; crate::paradee::SAMPLE_RATE as usize / 20]);
        }
        let accent = self.speaker.accent();
        let sentences: String = self.frontend.with(|ctx| {
            let frontend: Object = ctx.globals().get("kaleFrontEnd")?;
            let run: Function = frontend.get("run")?;
            run.call((text, accent))
        }).map_err(|error| format!("Kale pronunciation failed: {error}"))?;
        let sentences: Vec<serde_json::Value> = serde_json::from_str(&sentences)?;
        let mut result = Vec::new();
        for sentence in sentences {
            let ipa = sentence["ipa"].as_str().ok_or("Invalid Kale pronunciation output")?;
            let phones: Vec<char> = ipa.chars().filter(|c| self.tokenizer.contains_key(c)).collect();
            let phones = kokoro_symbols(&phones, self.speaker.british);
            let mut remaining: &[char] = &phones;
            while !remaining.is_empty() {
                let end = if remaining.len() <= MAX_TOKENS { remaining.len() }
                    else { remaining[..MAX_TOKENS].iter().rposition(|&c| c == ' ').filter(|&at| at > 0).unwrap_or(MAX_TOKENS) };
                let tokens: Vec<_> = remaining[..end].iter().filter_map(|c| self.tokenizer.get(c).copied()).collect();
                if !tokens.is_empty() {
                    let samples = self.synthesize_ids(tokens, speed)?;
                    if result.len() + samples.len() > 10_000_000 { return Err("Kale output exceeds the sentence limit".into()); }
                    result.extend_from_slice(crate::paradee::compact_waveform_edges(&samples, 180));
                }
                remaining = &remaining[end..];
                if remaining.first() == Some(&' ') { remaining = &remaining[1..]; }
            }
        }
        if result.is_empty() { return Err("Kale returned no speech".into()); }
        Ok(result)
    }

    fn synthesize_ids(&mut self, mut ids: Vec<i64>, speed: f32) -> Result<Vec<f32>> {
        let start = (ids.len() - 1) * STYLE_WIDTH;
        let style = &self.style[start..start + STYLE_WIDTH];
        ids.insert(0, 0);
        ids.push(0);
        let e = &self.extra;
        let outputs = self.session.run(ort::inputs![
            "input_ids" => Tensor::from_array(([1usize, ids.len()], ids))?,
            "style" => Tensor::from_array(([1usize, STYLE_WIDTH], style.to_vec()))?,
            "speed" => Tensor::from_array(([1usize], vec![speed]))?,
            "voice_prosody" => Tensor::from_array(([1usize, 32], e[..32].to_vec()))?,
            "voice_prosody_col" => Tensor::from_array(([1usize, 32, 1], e[32..64].to_vec()))?,
            "voice_sound" => Tensor::from_array(([1usize, 16], e[64..80].to_vec()))?,
            "voice_pitch_floor" => Tensor::from_array(([1usize, 1], vec![e[80]]))?,
            "voice_clamp_tail" => Tensor::from_array(([1usize, 1], vec![e[81]]))?,
            "voice_clamp_thr" => Tensor::from_array(([1usize, 1], vec![e[82]]))?,
            "voice_unvoice_hz" => Tensor::from_array(([1usize, 1], vec![e[83]]))?,
        ])?;
        let (shape, samples) = outputs.get("waveform").ok_or("Missing Kale waveform")?.try_extract_tensor::<f32>()?;
        if shape.len() != 2 || shape[0] != 1 || samples.is_empty()
            || samples.len() > 10_000_000 || samples.iter().any(|x| !x.is_finite()) {
            return Err("Invalid Kale waveform".into());
        }
        Ok(samples.to_vec())
    }
}

fn voice_floats(path: &Path, expected: usize) -> Result<Vec<f32>> {
    let data = fs::read(path)?;
    if data.len() != expected * 4 { return Err("Invalid Kale voice byte length".into()); }
    let values: Vec<_> = data.chunks_exact(4).map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap())).collect();
    if values.iter().any(|n| !n.is_finite()) { return Err("Invalid Kale voice value".into()); }
    Ok(values)
}

// Kokoro-native symbols used in the published release's kn_ipa conversion.
fn kokoro_symbols(ipa: &[char], british: bool) -> Vec<char> {
    let mut output = Vec::with_capacity(ipa.len());
    let mut chars = ipa.iter().copied().peekable();
    while let Some(c) = chars.next() {
        let pair = match (c, chars.peek().copied()) {
            ('e', Some('ɪ')) => Some('A'), ('a', Some('ɪ')) => Some('I'),
            ('a', Some('ʊ')) => Some('W'), ('ɔ', Some('ɪ')) => Some('Y'),
            ('t', Some('ʃ')) => Some('ʧ'), ('d', Some('ʒ')) => Some('ʤ'),
            ('ə', Some('ʊ')) if british => Some('Q'),
            ('o', Some('ʊ')) if !british => Some('O'),
            _ => None,
        };
        if let Some(symbol) = pair {
            chars.next();
            output.push(symbol);
        } else if british {
            output.push(c);
        } else {
            match c {
                'ː' => (),
                'ɚ' => output.extend(['ə', 'ɹ']),
                'ɝ' => output.extend(['ɜ', 'ɹ']),
                'ɾ' => output.push('T'),
                _ => output.push(c),
            }
        }
    }
    for index in 1..output.len().saturating_sub(1) {
        if output[index] == 'ə' && "lnm".contains(output[index + 1])
            && output.get(index + 2).is_none_or(|&c| " .,!?;:".contains(c))
            && !"aeiouɑɐɒæəɘɚɛɜɝɞɪɨʊʉʌɔøœɤɯʏyAIWOYᵊᵻˈˌ".contains(output[index - 1])
            && !output[index - 1].is_whitespace()
        {
            output[index] = 'ᵊ';
        }
    }
    output
}
