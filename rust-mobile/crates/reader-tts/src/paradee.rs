//! Paradee 1.3's ONNX decoder. Word timings come from the durations the graph
//! predicts for its own phonemes.
use flate2::read::GzDecoder;
use ort::{session::Session, value::Tensor};
use serde::Deserialize;
use serde_json::value::RawValue;
use std::{collections::HashMap, error::Error, io::Read, path::Path, sync::Arc};
use crate::{leokani::WordTiming, lexicon::Lexicon, paradee_frontend::normalize_mapped};
use crate::model_timing::{Boundaries, PhonemePiece, SpokenAudio, Utterance, load_session, word_source};
use unicode_categories::UnicodeCategories;
pub use crate::paradee_frontend::{is_nonverbal, spoken_words};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub const SAMPLE_RATE: u32 = 24_000;
const MAX_PHONEMES: usize = 510;
/// About two minutes of speech. Longer unbroken text is data, not a word.
const MAX_WORD_PARTS: usize = 4;
/// Frames per phoneme after rounding, as rendered by the decoder.
const DURATION_TENSOR: &str = "/Cast_output_0";
/// Samples per duration frame.
const FRAME: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Speaker {
    pub id: &'static str,
    pub name: &'static str,
    pub locale: &'static str,
}
const fn speaker(id: &'static str, name: &'static str, locale: &'static str) -> Speaker {
    Speaker { id, name, locale }
}
pub const SPEAKERS: [Speaker; 8] = [
    speaker("af_heart", "Heart", "en-us"), speaker("bf_isabella", "Isabella", "en-gb"),
    speaker("am_puck", "Puck", "en-us"), speaker("bm_fable", "Fable", "en-gb"),
    speaker("hf_alpha", "Alpha", "hi"), speaker("hm_omega", "Omega", "hi"),
    speaker("ff_siwis", "Siwis", "fr"), speaker("em_alex", "Alex", "es"),
];
pub const DEFAULT_SPEAKER: Speaker = SPEAKERS[0];
pub const AMERICAN_DICTIONARIES: [&str; 2] = ["us_gold.json", "us_silver.json"];
pub const BRITISH_DICTIONARIES: [&str; 2] = ["gb_gold.json", "gb_silver.json"];
impl Speaker {
    pub fn english(self) -> bool { self.locale.starts_with("en-") }
}

pub struct Paradee {
    /// None when only the English pronunciation frontend was loaded.
    session: Option<Session>,
    vocab: Arc<HashMap<String, i64>>,
    gold: Lexicon,
    silver: Lexicon,
    fallback: Session,
    fallback_in: HashMap<String, i64>,
    fallback_out: Vec<String>,
    fallback_words: Lexicon,
    fallback_context: Lexicon,
    /// Pronunciations already inferred by the fallback model. Names missing
    /// from the dictionaries recur throughout a book.
    inferred: HashMap<String, String>,
    numbers: HashMap<String, String>,
    speaker: Speaker,
    speaker_index: i64,
}

const MAX_INFERRED_WORDS: usize = 4096;
/// The fallback model's input bound, in characters.
const MAX_FALLBACK_CHARS: usize = 60;

/// `g2p.json.gz` covers every language; only the speaker's is materialized.
#[derive(Deserialize)]
struct FallbackData<'a> {
    vocab: FallbackVocab,
    #[serde(borrow)]
    lexicon: HashMap<&'a str, &'a RawValue>,
    #[serde(borrow)]
    numbers: HashMap<&'a str, &'a RawValue>,
}
#[derive(Deserialize)]
struct FallbackVocab { #[serde(rename = "in")] input: Vec<String>, #[serde(rename = "out")] output: Vec<String> }
#[derive(Deserialize)]
struct FallbackWords { w: Lexicon, #[serde(default)] c: Lexicon }

/// `Box<dyn Error>` cannot cross the loader threads.
fn text_error(error: impl std::fmt::Display) -> String { error.to_string() }

fn load_dictionary(path: &Path) -> std::result::Result<Lexicon, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

type Fallback = (FallbackVocab, FallbackWords, HashMap<String, String>);
fn load_fallback(path: &Path, speaker: Speaker) -> std::result::Result<Fallback, String> {
    let mut text = String::new();
    GzDecoder::new(std::fs::File::open(path).map_err(text_error)?).read_to_string(&mut text).map_err(text_error)?;
    let data: FallbackData = serde_json::from_str(&text).map_err(text_error)?;
    let words = data.lexicon.get(speaker.locale).ok_or("G2P data lacks this language")?;
    let words = serde_json::from_str(words.get()).map_err(text_error)?;
    let numbers = if speaker.english() { HashMap::new() } else {
        let numbers = data.numbers.get(speaker.locale).ok_or("G2P data lacks this language's numbers")?;
        serde_json::from_str(numbers.get()).map_err(text_error)?
    };
    Ok((data.vocab, words, numbers))
}

/// One run of phonemes as spoken by a model. Samples under `quiet` at either
/// end are padding.
pub(crate) struct Rendered { pub pcm: Vec<f32>, pub boundaries: Option<Boundaries>, pub quiet: f32 }

impl Paradee {
    /// Load the upstream v1.3 config and int8 graph from a local directory.
    pub fn load(path: &Path) -> Result<Self> {
        Self::load_speaker(path, DEFAULT_SPEAKER)
    }

    pub fn load_speaker(path: &Path, speaker: Speaker) -> Result<Self> {
        let config: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path.join("config.json"))?)?;
        if config["model_type"] != "paradee"
            || config["version"] != "1.3"
            || config["sample_rate"] != SAMPLE_RATE
            || config["languages"][speaker.id] != if speaker.locale == "fr" { "fr-fr" } else { speaker.locale }
        {
            return Err("unexpected Paradee model configuration".into());
        }
        let speaker_index = config["voices"].as_array()
            .and_then(|voices| voices.iter().position(|voice| voice == speaker.id))
            .ok_or("Paradee speaker is missing from the model")? as i64;
        let vocab: HashMap<String, i64> = serde_json::from_value(config["vocab"].clone())?;
        if vocab.is_empty() {
            return Err("empty Paradee vocabulary".into());
        }
        let session = Some(load_session(&path.join("paradee_int8.onnx"), DURATION_TENSOR)?);
        Self::with_session(path, speaker, speaker_index, vocab, session)
    }

    /// Load only the US English Misaki frontend (dictionaries, fallback G2P
    /// and number normalization) for another Kokoro-phoneme decoder.
    pub fn load_english_frontend(path: &Path) -> Result<Self> {
        Self::load_frontend(path, DEFAULT_SPEAKER)
    }

    /// The frontend for one English accent, named by any of its speakers.
    pub fn load_frontend(path: &Path, speaker: Speaker) -> Result<Self> {
        let config: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path.join("config.json"))?)?;
        if config["model_type"] != "paradee" || config["version"] != "1.3" {
            return Err("unexpected Paradee frontend configuration".into());
        }
        let vocab: HashMap<String, i64> = serde_json::from_value(config["vocab"].clone())?;
        if vocab.is_empty() {
            return Err("empty Paradee vocabulary".into());
        }
        Self::with_session(path, speaker, 0, vocab, None)
    }

    fn with_session(path: &Path, speaker: Speaker, speaker_index: i64,
        vocab: HashMap<String, i64>, session: Option<Session>) -> Result<Self> {
        let names = match speaker.locale {
            "en-us" => Some(AMERICAN_DICTIONARIES),
            "en-gb" => Some(BRITISH_DICTIONARIES),
            _ => None,
        };
        // Independent files, parsed concurrently: this is most of a voice's
        // startup time.
        let (dictionaries, data, fallback) = std::thread::scope(|scope| {
            let dictionaries = names.map(|names| names.map(|name| {
                let path = path.join(name);
                scope.spawn(move || load_dictionary(&path))
            }));
            let data = scope.spawn(|| load_fallback(&path.join("g2p.json.gz"), speaker));
            let fallback = Session::builder().and_then(|builder| builder.with_intra_threads(1)?
                .commit_from_file(path.join("g2p.onnx")));
            let crashed = |_| Err("pronunciation loader stopped unexpectedly".to_string());
            (dictionaries.map(|threads| threads.map(|thread| thread.join().unwrap_or_else(crashed))),
                data.join().unwrap_or_else(|_| Err("pronunciation loader stopped unexpectedly".into())), fallback)
        });
        let [gold, silver] = match dictionaries {
            Some([gold, silver]) => [gold?, silver?],
            None => Default::default(),
        };
        let (symbols, words, numbers) = data?;
        Ok(Self {
            session,
            vocab: Arc::new(vocab),
            gold,
            silver,
            fallback: fallback?,
            fallback_in: symbols.input.into_iter().zip(0..).collect(),
            fallback_out: symbols.output,
            fallback_words: words.w,
            fallback_context: words.c,
            inferred: HashMap::new(),
            numbers, speaker, speaker_index,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    /// Speak one sentence. Context-dependent Misaki entries use their explicit
    /// DEFAULT pronunciation.
    pub fn synthesize(&mut self, text: &str, speed: f32) -> Result<SpokenAudio> {
        if !speed.is_finite() || !(0.25..=4.0).contains(&speed) {
            return Err("invalid Paradee speed".into());
        }
        let mut session = self.session.take().ok_or("Paradee decoder was not loaded")?;
        let (vocab, speaker_index) = (self.vocab.clone(), self.speaker_index);
        let result = self.speak_with(text, |phonemes| synthesize_phonemes(&mut session, &vocab, speaker_index, phonemes, speed));
        self.session = Some(session);
        result
    }

    /// Lay a sentence out as phonemes, have `render` speak them, and join the
    /// results with the timing of each displayed word.
    pub(crate) fn speak_with(&mut self, text: &str, mut render: impl FnMut(&str) -> Result<Rendered>) -> Result<SpokenAudio> {
        if is_nonverbal(text) {
            return Ok(SpokenAudio { pcm: vec![0.; SAMPLE_RATE as usize / 20], words: Vec::new() });
        }
        let mut lines = vec![Utterance::default()];
        for piece in self.phoneme_pieces(text)? {
            for part in word_parts(piece)? {
                let count = part.phonemes.chars().count();
                let used = lines.last().map_or(0, Utterance::characters);
                if used > 0 && used + 1 + count > MAX_PHONEMES { lines.push(Utterance::default()); }
                if let Some(line) = lines.last_mut() { line.push(text, &part); }
            }
        }
        if lines[0].phonemes.is_empty() {
            return Ok(SpokenAudio { pcm: unpronounceable_pause(), words: Vec::new() });
        }
        let mut result = SpokenAudio::default();
        let count = lines.len();
        for (index, line) in lines.into_iter().enumerate() {
            let Rendered { pcm: waveform, boundaries, quiet } = render(&line.phonemes)?;
            let trailing_ms = if index + 1 == count { 180 } else { 55 };
            let kept = waveform_edges(&waveform, trailing_ms, quiet);
            let offset = result.pcm.len();
            for (tokens, source) in line.words {
                let Some(span) = boundaries.as_ref().and_then(|boundaries| boundaries.span(&tokens)) else { break; };
                let samples = offset + span.start.max(kept.start) - kept.start
                    ..offset + span.end.min(kept.end).saturating_sub(kept.start);
                if samples.is_empty() { continue; }
                match result.words.last_mut() {
                    // A long expansion split between two model inputs.
                    Some(word) if source.start < word.source_bytes.end => {
                        word.source_bytes.end = word.source_bytes.end.max(source.end);
                        word.samples.end = samples.end;
                    }
                    _ => result.words.push(WordTiming { source_bytes: source, samples }),
                }
            }
            result.pcm.extend_from_slice(&waveform[kept]);
        }
        Ok(result)
    }

    /// Misaki phonemes for each whitespace-separated piece that has a sound or
    /// a pause, with the displayed word it came from.
    pub fn phoneme_pieces(&mut self, text: &str) -> Result<Vec<PhonemePiece>> {
        if self.speaker.english() { self.english_phonemes(text) } else { self.localized_phonemes(text) }
    }

    fn english_phonemes(&mut self, text: &str) -> Result<Vec<PhonemePiece>> {
        let (normalized, steps) = normalize_mapped(text)?;
        let pieces: Vec<&str> = normalized.split_whitespace().collect();
        let mut phonemes = Vec::with_capacity(pieces.len());
        for piece in &pieces {
            phonemes.push(self.phonemize_piece(piece)?);
        }
        // Misaki uses a vowel-sensitive definite article. Examine the next
        // pronounced piece rather than its spelling ("hour", "university").
        for i in 0..pieces.len().saturating_sub(1) {
            if pieces[i].eq_ignore_ascii_case("the") {
                let first = phonemes[i + 1].chars().find(|c| !matches!(c, 'ˈ' | 'ˌ'));
                if first.is_some_and(|c| "AIOQWYaiuæɑɒɔəɛɜɪʊʌᵻ".contains(c)) {
                    phonemes[i] = "ði".into();
                }
            }
        }
        // Brackets and lone quotes are pieces without any sound.
        Ok(pieces.into_iter().zip(phonemes).filter(|(_, phonemes)| !phonemes.is_empty()).map(|(piece, phonemes)| {
            let start = piece.as_ptr() as usize - normalized.as_ptr() as usize;
            let first = steps.partition_point(|&(output, _)| output <= start).saturating_sub(1);
            let end = steps.partition_point(|&(output, _)| output < start + piece.len());
            let source = piece.contains(char::is_alphabetic).then(|| steps[first].1..steps[end].1)
                .and_then(|span| word_source(text, span));
            PhonemePiece { phonemes, source }
        }).collect())
    }

    fn localized_phonemes(&mut self, text: &str) -> Result<Vec<PhonemePiece>> {
        // Each displayed word with its cleaned spelling and source.
        let raw: Vec<(String, std::ops::Range<usize>)> = text.split_whitespace().map(|raw| {
            let start = raw.as_ptr() as usize - text.as_ptr() as usize;
            let cleaned = raw.chars().filter_map(|c| Some(match c {
                '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}' => return None,
                '०'..='९' => char::from_u32(c as u32 - '०' as u32 + '0' as u32)?,
                '«' => '“', '»' => '”', '।' | '॥' => '.',
                c => c,
            })).collect();
            (cleaned, start..start + raw.len())
        }).filter(|(cleaned, _): &(String, _)| !cleaned.is_empty()).collect();
        let pieces: Vec<_> = raw.iter().map(|(raw, source)| {
            let word = raw.trim_matches(|c: char| c.is_punctuation() || c.is_symbol());
            let offset = raw.find(word).unwrap_or(0);
            (&raw[..offset], word, &raw[offset + word.len()..], source)
        }).collect();
        let mut output = Vec::with_capacity(pieces.len());
        for (i, &(leading, word, trailing, source)) in pieces.iter().enumerate() {
            let before = leading.is_empty().then(|| i.checked_sub(1).and_then(|j| pieces.get(j))
                .filter(|piece| piece.2.is_empty()).and_then(|piece| piece.1.chars().next_back())).flatten();
            let after = trailing.is_empty().then(|| pieces.get(i + 1).filter(|piece| piece.0.is_empty())
                .and_then(|piece| piece.1.chars().next())).flatten();
            let mut spoken = if word.is_empty() {
                String::new()
            } else if word.bytes().all(|b| b.is_ascii_digit()) {
                if word.len() < 10 {
                    self.localized_number(word.parse()?)?
                } else {
                    word.bytes().map(|b| self.localized_number(u32::from(b - b'0')))
                        .collect::<Result<Vec<_>>>()?.join(" ")
                }
            } else {
                self.fallback_word(word, before.unwrap_or('#'), after.unwrap_or('#'))?
            };
            if trailing.contains('%') {
                let percent = match self.speaker.locale { "hi" => "प्रतिशत", "fr" => "pour cent", _ => "por ciento" };
                for part in percent.split_whitespace() {
                    spoken.push(' ');
                    spoken.push_str(&self.fallback_word(part, '#', '#')?);
                }
            }
            let supported = |c: char| c != '-' && self.vocab.contains_key(&c.to_string());
            let mut phonemes: String = leading.chars().filter(|&c| supported(c)).collect();
            phonemes.extend(spoken.chars().filter(|&c| supported(c)));
            phonemes.extend(trailing.chars().filter(|&c| supported(c)));
            let source = (!spoken.is_empty()).then(|| word_source(text, source.clone())).flatten();
            if !phonemes.is_empty() { output.push(PhonemePiece { phonemes, source }); }
        }
        Ok(output)
    }

    fn localized_number(&self, n: u32) -> Result<String> {
        let get = |key: &str| self.numbers.get(key).cloned().ok_or("Paradee number vocabulary missing");
        if let Some(value) = self.numbers.get(&n.to_string()) { return Ok(value.clone()); }
        let locale = self.speaker.locale;
        let scales: &[(u32, &str, &str)] = match locale {
            "hi" => &[(10_000_000, "crore", "crore"), (100_000, "lakh", "lakh"), (1000, "thousand", "thousand")],
            "fr" => &[(1_000_000_000, "milliard", "milliards"), (1_000_000, "million", "millions"), (1000, "thousand", "thousand")],
            _ => &[(1_000_000, "millón", "millones"), (1000, "thousand", "thousand")],
        };
        let mut parts = Vec::new();
        let mut remain = n;
        for &(divisor, singular, plural) in scales {
            let count = remain / divisor;
            if count == 0 { continue; }
            if !(count == 1 && (divisor == 1000 && locale != "hi" || locale == "es" && divisor == 1_000_000)) {
                parts.push(if locale == "fr" && count == 1 { "œ̃".into() } else { self.localized_number(count)? });
            }
            parts.push(get(if count == 1 { singular } else { plural })?);
            remain %= divisor;
        }
        if remain >= 100 {
            let hundred = remain / 100 * 100;
            parts.push(if locale == "es" && hundred == 100 && remain != 100 { get("100+")? } else { get(&hundred.to_string())? });
            remain %= 100;
        }
        if remain > 0 || parts.is_empty() { parts.push(get(&remain.to_string())?); }
        if locale == "fr" {
            if let Some((_, prefix)) = parts.split_last_mut() {
                for part in prefix { part.retain(|c| !matches!(c, 'ˈ' | 'ˌ')); }
            }
        }
        Ok(parts.join(" "))
    }

    fn phonemize_piece(&mut self, piece: &str) -> Result<String> {
        let mut out = String::new();
        let mut word = String::new();
        for ch in piece.chars().chain(std::iter::once(' ')) {
            if ch.is_alphabetic() || ch == '\'' {
                word.push(ch);
                continue;
            }
            if !word.is_empty() {
                out.push_str(&self.english_token(&word)?);
                word.clear();
            }
            // `normalize_text` has already turned spoken symbols into words;
            // anything else outside the vocabulary has no sound.
            if self.vocab.contains_key(ch.encode_utf8(&mut [0; 4]) as &str) && !matches!(ch, ' ' | '(' | ')') {
                out.push(ch);
            }
        }
        Ok(out)
    }

    /// Pronounce letters and apostrophes. An apostrophe at either edge may
    /// belong to the word ("'tis", "o'") or be a quotation mark, so prefer the
    /// longest spelling the dictionaries know.
    fn english_token(&mut self, token: &str) -> Result<String> {
        for word in [token, token.trim_end_matches('\''), token.trim_start_matches('\''), token.trim_matches('\'')] {
            if let Some(phonemes) = self.known_word(word) { return Ok(phonemes.to_owned()); }
        }
        let word = token.trim_matches('\'');
        if word.is_empty() { return Ok(String::new()); }
        let letters: Vec<char> = word.chars().collect();
        letters.chunks(MAX_FALLBACK_CHARS)
            .map(|part| self.fallback_word(&part.iter().collect::<String>(), '#', '#')).collect()
    }

    fn known_word(&self, word: &str) -> Option<&str> {
        let lower = word.to_lowercase();
        match lower.as_str() {
            "" => return None,
            "the" => return Some("ðə"),
            "a" => return Some("ɐ"),
            "an" => return Some("ɐn"),
            _ => (),
        }
        [&self.gold, &self.silver].into_iter()
            .find_map(|dictionary| dictionary.get(word).or_else(|| dictionary.get(&lower)).filter(|v| !v.is_empty()))
    }

    fn fallback_word(&mut self, word: &str, before: char, after: char) -> Result<String> {
        let lower = word.to_lowercase();
        let before = before.to_lowercase().to_string();
        let after = after.to_lowercase().to_string();
        let context = format!("{word}\t{before}\t{after}");
        if let Some(value) = self.fallback_context.get(&context)
            .or_else(|| self.fallback_words.get(word)).or_else(|| self.fallback_words.get(&lower))
            .or_else(|| self.inferred.get(&context).map(String::as_str)) {
            return Ok(value.to_owned());
        }
        if lower.chars().count() > MAX_FALLBACK_CHARS {
            return Err("Paradee fallback word exceeds 60 characters".into());
        }
        let lookup = |s: &str| {
            self.fallback_in
                .get(s)
                .copied()
                .ok_or("missing G2P vocabulary")
        };
        let unknown = lookup("<unk>")?;
        let mut ids = vec![lookup(&format!("<{}>", self.speaker.locale))?,
            lookup(&before).unwrap_or(unknown), lookup("<s1>")?];
        for c in lower.chars() {
            ids.push(lookup(&c.to_string()).unwrap_or(unknown));
        }
        ids.extend([lookup("<s2>")?, lookup(&after).unwrap_or(unknown)]);
        let count = ids.len();
        let outputs = self.fallback.run(ort::inputs![
            "chars" => Tensor::from_array(([1usize, count], ids))?,
            "pad" => Tensor::from_array(([1usize, count], vec![false; count]))?,
        ])?;
        let (_, values) = outputs[0].try_extract_tensor::<i64>()?;
        let mut last = 0;
        let mut result = String::new();
        for &id in values.iter().take(count * 3) {
            if id != 0 && id != last {
                result.push_str(
                    self.fallback_out
                        .get(usize::try_from(id)?)
                        .ok_or("invalid G2P output")?,
                );
            }
            last = id;
        }
        // Letters from another script can yield nothing; the rest of the
        // sentence is still worth reading.
        if result.is_empty() && !self.speaker.english() {
            return Err("Paradee G2P returned no phonemes".into());
        }
        if self.inferred.len() >= MAX_INFERRED_WORDS { self.inferred.clear(); }
        self.inferred.insert(context, result.clone());
        Ok(result)
    }
}

/// Divide a word that does not fit in one model input. The parts share its
/// source, so it is still highlighted as one word.
fn word_parts(piece: PhonemePiece) -> Result<Vec<PhonemePiece>> {
    if piece.phonemes.chars().count() <= MAX_PHONEMES { return Ok(vec![piece]); }
    let symbols: Vec<char> = piece.phonemes.chars().collect();
    if symbols.len() > MAX_PHONEMES * MAX_WORD_PARTS { return Err("word exceeds Paradee token limit".into()); }
    Ok(symbols.chunks(MAX_PHONEMES)
        .map(|part| PhonemePiece { phonemes: part.iter().collect(), source: piece.source.clone() }).collect())
}

/// Synthesize already-normalized misaki phonemes. Reject unsupported
/// characters and oversize utterances instead of silently truncating text.
fn synthesize_phonemes(session: &mut Session, vocab: &HashMap<String, i64>, speaker_index: i64, phonemes: &str, speed: f32) -> Result<Rendered> {
    let ids = token_ids(vocab, phonemes)?;
    let count = ids.len();
    let outputs = session.run(ort::inputs![
        "input_ids" => Tensor::from_array(([1usize, count], ids))?,
        "speed" => Tensor::from_array(([1usize], vec![speed]))?,
        "voice" => Tensor::from_array(([1usize], vec![speaker_index]))?,
    ])?;
    let (shape, samples) = outputs
        .get("waveform")
        .ok_or("missing Paradee waveform")?
        .try_extract_tensor::<f32>()?;
    if shape.len() != 2
        || shape[0] != 1
        || samples.is_empty()
        || samples.len() > 10_000_000
        || samples.iter().any(|x| !x.is_finite())
    {
        return Err("invalid Paradee waveform".into());
    }
    // Use the durations only if they account for the rendered audio.
    let boundaries = outputs.get(DURATION_TENSOR).and_then(|value| value.try_extract_tensor::<i64>().ok())
        .and_then(|(_, frames)| {
            let mut boundaries = Boundaries::new(FRAME);
            (frames.len() == count && boundaries.extend(frames) && boundaries.end() == samples.len()).then_some(boundaries)
        });
    Ok(Rendered { pcm: samples.to_vec(), boundaries, quiet: QUIET_WAVEFORM_THRESHOLD })
}

/// A sentence with letters but no pronunciation (such as an unsupported
/// script) is passed over with a short pause instead of ending playback.
pub(crate) fn unpronounceable_pause() -> Vec<f32> { vec![0.; SAMPLE_RATE as usize / 4] }

/// Maximum magnitude of Paradee's quiet waveform padding.
pub const QUIET_WAVEFORM_THRESHOLD: f32 = 0.0005;

/// Keep a short lead-in and a sentence pause while removing the model's excess
/// leading and trailing near-silence. Alignment runs on this same PCM, so word
/// times use the trimmed waveform's clock.
#[cfg(any(feature = "kale", test))]
pub(crate) fn compact_waveform_edges(samples: &[f32], trailing_ms: usize) -> &[f32] {
    &samples[waveform_edges(samples, trailing_ms, QUIET_WAVEFORM_THRESHOLD)]
}

fn waveform_edges(samples: &[f32], trailing_ms: usize, quiet: f32) -> std::ops::Range<usize> {
    const SAMPLES_PER_MS: usize = SAMPLE_RATE as usize / 1000;
    let audible = |sample: &f32| sample.abs() >= quiet;
    let Some(first) = samples.iter().position(audible) else { return 0..samples.len() };
    let last = samples.iter().rposition(audible).unwrap_or(first);
    let start = first.saturating_sub(80 * SAMPLES_PER_MS);
    let end = (last + 1 + trailing_ms * SAMPLES_PER_MS).min(samples.len());
    start..end
}

pub(crate) fn token_ids(vocab: &HashMap<String, i64>, phonemes: &str) -> Result<Vec<i64>> {
    let mut ids = vec![0];
    for ch in phonemes.chars() {
        let key = ch.to_string();
        ids.push(
            *vocab
                .get(&key)
                .ok_or_else(|| format!("unsupported Paradee phoneme {ch:?}"))?,
        );
        if ids.len() > MAX_PHONEMES + 1 {
            return Err("Paradee input exceeds 510 phonemes".into());
        }
    }
    if ids.len() == 1 {
        return Err("empty Paradee phonemes".into());
    }
    ids.push(0);
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paradee_frontend::normalize_text;
    #[test]
    fn compacts_only_outer_quiet_pcm_and_retains_alignment_context() {
        let mut waveform = vec![0.0001; 24_000];
        waveform[7_200] = -0.007;
        waveform[14_400] = 0.004;
        let compact = compact_waveform_edges(&waveform, 180);
        assert_eq!(compact, &waveform[5_280..18_721]);
        assert_eq!(compact_waveform_edges(&waveform[7_200..=14_400], 180), &waveform[7_200..=14_400]);
        assert_eq!(compact_waveform_edges(&waveform[..7_200], 180), &waveform[..7_200]);
    }

    #[test]
    fn normalizes_typography_and_numbers() {
        assert_eq!(
            normalize_text("It’s 42.05% — okay.").unwrap(),
            "It's forty two point zero five percent  —  okay."
        );
        assert_eq!(normalize_text("12th, 21st, 1,002nd").unwrap(), "twelfth, twenty first, one thousand second");
        assert_eq!(normalize_text("12nd").unwrap(), "twelfth");
        assert_eq!(normalize_text("• One & two").unwrap().trim(), "One  and  two");
        assert_eq!(normalize_text("007").unwrap(), "zero zero seven");
    }
    #[test]
    fn reads_years_decades_and_currency() {
        assert_eq!(normalize_text("In 1969, then 1905 and 2024.").unwrap(),
            "In nineteen sixty nine, then nineteen oh five and twenty twenty four.");
        assert_eq!(normalize_text("1900 2005 1,969 1969.5").unwrap(),
            "nineteen hundred two thousand five one thousand nine hundred sixty nine one thousand nine hundred sixty nine point five");
        assert_eq!(normalize_text("the 1990s and 1800s").unwrap(), "the nineteen nineties and eighteen hundreds");
        assert_eq!(normalize_text("He paid $12.50, then $1 and $0.05.").unwrap(),
            "He paid twelve dollars and fifty cents, then one dollar and five cents.");
        assert_eq!(normalize_text("£3 or €1,200 or $2.5 million.").unwrap(),
            "three pounds or one thousand two hundred euros or two point five million dollars.");
        assert_eq!(spaced("the $ and £ signs"), "the dollar and pound signs");
        let text = "He paid $12.50 in 1969.";
        let words = spoken_words(text).unwrap();
        assert_eq!(words.iter().map(|w| w.spoken.as_str()).collect::<Vec<_>>(),
            ["he", "paid", "twelve", "dollars", "and", "fifty", "cents", "in", "nineteen", "sixty", "nine"]);
        assert_eq!(&text[words[2].source.clone()], "$12.50");
        assert_eq!(words[2].source, words[6].source);
    }

    fn spaced(text: &str) -> String {
        normalize_text(text).unwrap().split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn numbers_attached_to_letters_are_read() {
        for (text, spoken) in [
            ("a 9mm automatic", "a nine millimeters automatic"),
            ("4x4 cruisers", "four by four cruisers"),
            ("the mid-’90s.", "the mid 'nineties."),
            ("2ndly, the tide; 4thly, a view", "secondly, the tide; fourthly, a view"),
            ("number BN20197F.", "number B N two zero one nine seven F."),
            ("www.3body.net", "www dot three body dot net"),
            ("1L, 1R, 2A", "one L, one R, two eh"),
            ("a 3D map and B52s", "a three D map and B fifty twos"),
            ("COVID19", "COVID nineteen"),
            ("2.5km at 60mph", "two point five kilometers at sixty miles per hour"),
            ("1ft by 6ft", "one foot by six feet"),
            ("two 747s", "two seven hundred forty sevens"),
            ("at 10:30, 9:05am and 10:00 p.m.", "at ten thirty, nine oh five eh M and ten P M."),
            ("14:00 and John 3:16", "fourteen hundred and John three sixteen"),
            ("1,23 and 1234,567", "one,twenty three and one thousand two hundred thirty four,five hundred sixty seven"),
            ("99999999999999999999", "nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine"),
            ("$99999999999999999999", "nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine nine dollars"),
            ("¥500", "five hundred yen"),
        ] { assert_eq!(spaced(text), spoken, "{text}"); }
    }

    #[test]
    fn symbols_become_words_or_disappear() {
        for (text, spoken) in [
            ("Project Gutenberg™ works", "Project Gutenberg works"),
            ("Tor® is", "Tor is"),
            ("[EBook #521]", "[EBook number five hundred twenty one]"),
            ("longitude 135° E", "longitude one hundred thirty five degrees E"),
            ("20°C today", "twenty degrees Celsius today"),
            ("138° 48’ E", "one hundred thirty eight degrees forty eight' E"),
            ("Prologue · Azoth", "Prologue , Azoth"),
            ("syl·la·ble", "syllable"),
            (">Adjust to three.", "Adjust to three."),
            ("2.725±0.002K", "two point seven two five plus or minus zero point zero zero two K"),
            ("me@macmillan.com", "me at macmillan dot com"),
            ("“C:\\>” prompt", "\"C: \" prompt"),
            ("two + two = four", "two plus two equals four"),
            ("=====", ""),
            ("a note.¹²", "a note."),
            ("40 m² of H₂O", "forty square meters of H two O"),
            ("2½ cups, ¾ full", "two and one half cups, three quarters full"),
            ("co\u{ad}operate\u{200b}", "cooperate"),
            ("ﬁre 🔥 ♪", "fire"),
            ("−5 and x − y", "minus five and x y"),
        ] { assert_eq!(spaced(text), spoken, "{text}"); }
    }

    #[test]
    fn abbreviations_numerals_and_notation_are_said_in_full() {
        for (text, spoken) in [
            ("Chapter IV begins Part II.", "Chapter four begins Part two."),
            ("Louis XIV and Henry VIII met.", "Louis the fourteenth and Henry the eighth met."),
            ("World War II ended", "World War two ended"),
            ("Henry V. Miller and I. Newton", "Henry V Miller and I Newton"),
            ("The part I played, and I will.", "The part I played, and I will."),
            ("the CD, the DVD and MIX", "the C D, the D V D and MIX"),
            ("Dr. Smith saw Capt. Hook on Baker St. today.", "Doctor Smith saw Captain Hook on Baker Street today."),
            ("St. John lives", "Saint John lives"),
            ("See Fig. 2, pp. 12–15 and vol. III.", "See figure two, pages twelve to fifteen and volume three."),
            ("He said no. Then he left.", "He said no. Then he left."),
            ("Bring tea, e.g. mint, etc.", "Bring tea, for example mint, et cetera."),
            ("in the U.S. and at 5 p.m.", "in the U S and at five P M."),
            ("from 1914–1918, ages 3-4", "from nineteen fourteen to nineteen eighteen, ages three to four"),
            ("a well-known 20-year-old", "a well known twenty year old"),
            ("Section 3.2.1", "Section three point two point one"),
            ("on 2020-12-25", "on December twenty fifth, twenty twenty"),
            ("call 555-1234", "call five five five, one two three four"),
            ("and/or 1/2 cup, 24/7", "and or one half cup, twenty four seven"),
            ("at 60 km/h or 9.8 m/s²", "at sixty kilometers per hour or nine point eight meters per second squared"),
            ("He is 5'6\" tall", "He is five foot six tall"),
            ("5 in the morning", "five in the morning"),
            ("see example.com now", "see example dot com now"),
            ("$5m and £3.2bn", "five million dollars and three point two billion pounds"),
            ("x² + 10⁶", "x squared plus ten to the sixth"),
            ("x ≤ π", "x less than or equal to pi"),
            ("a .5 lead", "a point five lead"),
        ] { assert_eq!(spaced(text), spoken, "{text}"); }
    }

    #[test]
    fn readings_that_depend_on_their_neighbors_still_find_their_source() {
        let text = "Then Henry VIII saw pp. 12–15.";
        let words = spoken_words(text).unwrap();
        let of = |spoken: &str| &text[words.iter().find(|word| word.spoken == spoken).unwrap().source.clone()];
        assert_eq!(of("henry"), "Henry");
        assert_eq!(of("eighth"), "VIII");
        assert_eq!(of("pages"), "pp");
        assert_eq!(of("twelve"), "12");
        assert_eq!(of("fifteen"), "15");
        // Silenced ranges leave runs of spaces, which must not add a pause.
        assert_eq!(normalize_text("the word   , next").unwrap(), normalize_text("the word, next").unwrap());
    }

    #[test]
    fn expanded_readings_keep_their_source_words() {
        for text in ["He kept a 9mm at 10:30.", "“‘More pronounced,’” she said.", "Bill #1 was 1R.", "It was 135° E.", "Smørrebrød & œuvre"] {
            let words = spoken_words(text).unwrap();
            assert!(words.iter().all(|word| text.is_char_boundary(word.source.start) && text.is_char_boundary(word.source.end)));
            assert!(words.windows(2).all(|pair| pair[0].source.start <= pair[1].source.start), "{text}");
        }
        let text = "He kept a 9mm.";
        let words = spoken_words(text).unwrap();
        assert_eq!(words[3].spoken, "nine");
        assert!(text[words[4].source.clone()].contains("9mm"));
    }

    #[test]
    fn a_word_longer_than_one_model_input_is_spoken_in_parts() {
        let piece = |count: usize| PhonemePiece { phonemes: "ˈa".repeat(count / 2), source: Some(3..9) };
        assert_eq!(word_parts(piece(MAX_PHONEMES)).unwrap(), [piece(MAX_PHONEMES)]);
        let long = piece(MAX_PHONEMES * 2 + 10);
        let parts = word_parts(long.clone()).unwrap();
        assert_eq!(parts.iter().map(|part| part.phonemes.chars().count()).collect::<Vec<_>>(), [MAX_PHONEMES, MAX_PHONEMES, 10]);
        assert!(parts.iter().all(|part| part.source == long.source));
        assert_eq!(parts.iter().map(|part| part.phonemes.as_str()).collect::<String>(), long.phonemes);
        assert_eq!(word_parts(piece(MAX_PHONEMES * MAX_WORD_PARTS)).unwrap().len(), MAX_WORD_PARTS);
        assert!(word_parts(piece(MAX_PHONEMES * MAX_WORD_PARTS + 2)).is_err());
    }

    #[test]
    fn unicode_and_token_limit_are_checked() {
        let vocab = [("a".to_string(), 4), ("ˈ".to_string(), 5)].into();
        assert_eq!(token_ids(&vocab, "ˈa").unwrap(), [0, 5, 4, 0]);
        assert!(token_ids(&vocab, "é").is_err());
        assert!(token_ids(&vocab, &"a".repeat(510)).is_ok());
        assert!(token_ids(&vocab, &"a".repeat(511)).is_err());
    }

    #[test]
    fn transcript_keeps_number_expansion_on_the_original_token() {
        let text = "“She” finished 21st & earned 4%.";
        let words = spoken_words(text).unwrap();
        assert_eq!(words.iter().map(|w| w.spoken.as_str()).collect::<Vec<_>>(),
            ["she", "finished", "twenty", "first", "and", "earned", "four", "percent"]);
        assert_eq!(&text[words[0].source.clone()], "She");
        assert_eq!(&text[words[2].source.clone()], "21st");
        assert_eq!(words[2].source, words[3].source);
        assert_eq!(&text[words[4].source.clone()], "&");
        assert_eq!(&text[words[7].source.clone()], "4%.");
    }

    #[test]
    fn handles_epub_blanks_punctuation_and_accented_words() {
        assert!(is_nonverbal("— ______"));
        assert!(spoken_words("— ______").unwrap().is_empty());
        assert!(!is_nonverbal("&"));
        assert_eq!(normalize_text("Note12 ______ re\u{301}sume\u{301}.").unwrap(),
            "Note twelve        résumé.");
        let text = "“Café—tea”";
        let words = spoken_words(text).unwrap();
        assert_eq!(words[0].spoken, "cafe");
        assert_eq!(&text[words[0].source.clone()], "Café");
        assert_eq!(&text[words[1].source.clone()], "tea");
    }

    /// Requires PARADEE_MODEL_DIR and ORT_DYLIB_PATH.
    #[test]
    #[ignore = "requires Paradee and ONNX Runtime"]
    fn every_language_times_its_own_words() {
        let dir = std::path::PathBuf::from(std::env::var_os("PARADEE_MODEL_DIR").expect("PARADEE_MODEL_DIR"));
        for speaker in SPEAKERS {
            let (text, count) = match speaker.locale {
                "hi" => ("यह एक सुंदर दिन है।", 5),
                "fr" => ("La mer est calme ce soir.", 6),
                "en-us" | "en-gb" => ("In 1984 she paid $5 for it.", 7),
                _ => ("El mar está tranquilo esta noche.", 6),
            };
            let mut voice = Paradee::load_speaker(&dir, speaker).unwrap();
            for speed in [0.75, 1., 1.5] {
                let speech = voice.synthesize(text, speed).unwrap();
                let shown: Vec<&str> = speech.words.iter().map(|word| &text[word.source_bytes.clone()]).collect();
                assert_eq!(shown.len(), count, "{} {speed} {shown:?}", speaker.id);
                assert!(speech.words.windows(2).all(|pair| pair[0].samples.end <= pair[1].samples.start), "{}", speaker.id);
                assert!(speech.words.iter().all(|word| word.samples.start < word.samples.end && word.samples.end <= speech.pcm.len()));
            }
        }
    }
}
