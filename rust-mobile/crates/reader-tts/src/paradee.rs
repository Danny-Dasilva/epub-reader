//! Paradee 1.3's waveform-only ONNX decoder. Word timings must come from an
//! independent acoustic aligner; this graph does not return token durations.
use flate2::read::GzDecoder;
use ort::{session::Session, value::Tensor};
use std::{collections::HashMap, error::Error, io::Read, path::Path};
use crate::paradee_frontend::normalize_text;
use unicode_categories::UnicodeCategories;
pub use crate::paradee_frontend::{is_nonverbal, spoken_words};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub const SAMPLE_RATE: u32 = 24_000;
const MAX_PHONEMES: usize = 510;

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
pub const BRITISH_DICTIONARIES: [&str; 2] = ["gb_gold.json", "gb_silver.json"];
impl Speaker {
    pub fn english(self) -> bool { self.locale.starts_with("en-") }
}

pub struct Paradee {
    /// None when only the English pronunciation frontend was loaded.
    session: Option<Session>,
    vocab: HashMap<String, i64>,
    gold: serde_json::Map<String, serde_json::Value>,
    silver: serde_json::Map<String, serde_json::Value>,
    fallback: Session,
    fallback_in: HashMap<String, i64>,
    fallback_out: Vec<String>,
    fallback_words: HashMap<String, String>,
    fallback_context: HashMap<String, String>,
    numbers: HashMap<String, String>,
    speaker: Speaker,
    speaker_index: i64,
}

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
        let session = Some(Session::builder()?
            .with_intra_threads(1)?
            .commit_from_file(path.join("paradee_int8.onnx"))?);
        Self::with_session(path, speaker, config, speaker_index, vocab, session)
    }

    /// Load only the US English Misaki frontend (dictionaries, fallback G2P
    /// and number normalization) for another Kokoro-phoneme decoder.
    pub fn load_english_frontend(path: &Path) -> Result<Self> {
        let config: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path.join("config.json"))?)?;
        if config["model_type"] != "paradee" || config["version"] != "1.3" {
            return Err("unexpected Paradee frontend configuration".into());
        }
        let vocab: HashMap<String, i64> = serde_json::from_value(config["vocab"].clone())?;
        if vocab.is_empty() {
            return Err("empty Paradee vocabulary".into());
        }
        Self::with_session(path, DEFAULT_SPEAKER, config, 0, vocab, None)
    }

    fn with_session(path: &Path, speaker: Speaker, _config: serde_json::Value, speaker_index: i64,
        vocab: HashMap<String, i64>, session: Option<Session>) -> Result<Self> {
        let [gold, silver] = if speaker.english() {
            let names = if speaker.locale == "en-gb" { BRITISH_DICTIONARIES } else { ["us_gold.json", "us_silver.json"] };
            let read_dictionary = |name| -> Result<_> {
                Ok(serde_json::from_slice(&std::fs::read(path.join(name))?)?)
            };
            [read_dictionary(names[0])?, read_dictionary(names[1])?]
        } else { Default::default() };
        let mut data = String::new();
        GzDecoder::new(std::fs::File::open(path.join("g2p.json.gz"))?).read_to_string(&mut data)?;
        let data: serde_json::Value = serde_json::from_str(&data)?;
        let input: Vec<String> = serde_json::from_value(data["vocab"]["in"].clone())?;
        let fallback_in = input
            .into_iter()
            .enumerate()
            .map(|(i, s)| (s, i as i64))
            .collect();
        let fallback_out = serde_json::from_value(data["vocab"]["out"].clone())?;
        let lexicon = &data["lexicon"][speaker.locale];
        let fallback_words = serde_json::from_value(lexicon["w"].clone())?;
        let (fallback_context, numbers) = if speaker.english() { Default::default() } else {
            (serde_json::from_value(lexicon["c"].clone())?,
                serde_json::from_value(data["numbers"][speaker.locale].clone())?)
        };
        let fallback = Session::builder()?
            .with_intra_threads(1)?
            .commit_from_file(path.join("g2p.onnx"))?;
        Ok(Self {
            session,
            vocab,
            gold,
            silver,
            fallback,
            fallback_in,
            fallback_out,
            fallback_words, fallback_context, numbers, speaker, speaker_index,
        })
    }

    pub fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    /// English lexical frontend. Context-dependent Misaki entries use their
    /// explicit DEFAULT pronunciation; unsupported text is rejected, not dropped.
    pub fn synthesize(&mut self, text: &str, speed: f32) -> Result<Vec<f32>> {
        if !speed.is_finite() || !(0.25..=4.0).contains(&speed) {
            return Err("invalid Paradee speed".into());
        }
        if is_nonverbal(text) {
            return Ok(vec![0.; SAMPLE_RATE as usize / 20]);
        }
        let mut chunks = Vec::new();
        let mut current = String::new();
        let phonemes = if self.speaker.english() {
            self.english_phonemes(text)?
        } else {
            self.localized_phonemes(text)?
        };
        for pronounced in phonemes {
            let extra = pronounced.chars().count() + usize::from(!current.is_empty());
            if extra > MAX_PHONEMES {
                return Err("word exceeds Paradee token limit".into());
            }
            if current.chars().count() + extra > MAX_PHONEMES {
                chunks.push(std::mem::take(&mut current));
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(&pronounced);
        }
        if !current.is_empty() {
            chunks.push(current);
        }
        if chunks.is_empty() {
            return Err("empty Paradee text".into());
        }
        let mut result = Vec::new();
        let chunk_count = chunks.len();
        for (index, chunk) in chunks.into_iter().enumerate() {
            let waveform = self.synthesize_phonemes(&chunk, speed)?;
            let trailing_ms = if index + 1 == chunk_count { 180 } else { 55 };
            result.extend_from_slice(compact_waveform_edges(&waveform, trailing_ms));
        }
        Ok(result)
    }

    /// Misaki phonemes for each normalized whitespace-separated piece.
    pub fn english_phoneme_pieces(&mut self, text: &str) -> Result<Vec<String>> {
        if !self.speaker.english() {
            return Err("Paradee frontend is not English".into());
        }
        self.english_phonemes(text)
    }

    fn english_phonemes(&mut self, text: &str) -> Result<Vec<String>> {
        let normalized = normalize_text(text)?;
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
        Ok(phonemes)
    }

    fn localized_phonemes(&mut self, text: &str) -> Result<Vec<String>> {
        let text: String = text.chars().filter_map(|c| Some(match c {
            '\u{200b}' | '\u{200c}' | '\u{200d}' | '\u{feff}' => return None,
            '०'..='९' => char::from_u32(c as u32 - '०' as u32 + '0' as u32)?,
            '«' => '“', '»' => '”', '।' | '॥' => '.',
            c => c,
        })).collect();
        let pieces: Vec<_> = text.split_whitespace().map(|raw| {
            let word = raw.trim_matches(|c: char| c.is_punctuation() || c.is_symbol());
            let offset = raw.find(word).unwrap_or(0);
            (&raw[..offset], word, &raw[offset + word.len()..])
        }).collect();
        let mut output = Vec::with_capacity(pieces.len());
        for (i, &(leading, word, trailing)) in pieces.iter().enumerate() {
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
            if !phonemes.is_empty() { output.push(phonemes); }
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
                out.push_str(&self.english_word(&word)?);
                word.clear();
            }
            match ch {
                ' ' => (),
                '0'..='9' => return Err("Paradee English numeric normalization unavailable".into()),
                '“' | '”' | '‘' | '’' => out.push('"'),
                '(' | ')' | '[' | ']' => (),
                c if self.vocab.contains_key(&c.to_string()) => out.push(c),
                _ => return Err(format!("unsupported Paradee text character {ch:?}").into()),
            }
        }
        Ok(out)
    }

    fn english_word(&mut self, word: &str) -> Result<String> {
        let lower = word.to_lowercase();
        if lower == "the" {
            return Ok("ðə".into());
        }
        if lower == "a" {
            return Ok("ɐ".into());
        }
        if lower == "an" {
            return Ok("ɐn".into());
        }
        for dictionary in [&self.gold, &self.silver] {
            if let Some(entry) = dictionary.get(word).or_else(|| dictionary.get(&lower)) {
                if let Some(value) = entry
                    .as_str()
                    .or_else(|| entry.get("DEFAULT").and_then(|v| v.as_str()))
                {
                    if !value.is_empty() {
                        return Ok(value.to_owned());
                    }
                }
            }
        }
        self.fallback_word(word, '#', '#')
    }

    fn fallback_word(&mut self, word: &str, before: char, after: char) -> Result<String> {
        let lower = word.to_lowercase();
        let before = before.to_lowercase().to_string();
        let after = after.to_lowercase().to_string();
        let context = format!("{word}\t{before}\t{after}");
        if let Some(value) = self.fallback_context.get(&context)
            .or_else(|| self.fallback_words.get(word)).or_else(|| self.fallback_words.get(&lower)) {
            return Ok(value.clone());
        }
        if lower.chars().count() > 60 {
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
        if result.is_empty() {
            return Err("Paradee G2P returned no phonemes".into());
        }
        Ok(result)
    }

    /// Synthesize already-normalized misaki phonemes. Reject unsupported
    /// characters and oversize utterances instead of silently truncating text.
    fn synthesize_phonemes(&mut self, phonemes: &str, speed: f32) -> Result<Vec<f32>> {
        let ids = token_ids(&self.vocab, phonemes)?;
        let count = ids.len();
        let session = self.session.as_mut().ok_or("Paradee decoder was not loaded")?;
        let outputs = session.run(ort::inputs![
            "input_ids" => Tensor::from_array(([1usize, count], ids))?,
            "speed" => Tensor::from_array(([1usize], vec![speed]))?,
            "voice" => Tensor::from_array(([1usize], vec![self.speaker_index]))?,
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
        Ok(samples.to_vec())
    }
}

/// Maximum magnitude of Paradee's quiet waveform padding.
pub const QUIET_WAVEFORM_THRESHOLD: f32 = 0.0005;

/// Keep context for the acoustic aligner and a sentence pause while removing
/// the model's excess leading and trailing near-silence. Alignment runs on
/// this same PCM, so word times use the trimmed waveform's clock.
pub(crate) fn compact_waveform_edges(samples: &[f32], trailing_ms: usize) -> &[f32] {
    const SAMPLES_PER_MS: usize = SAMPLE_RATE as usize / 1000;
    let audible = |sample: &f32| sample.abs() >= QUIET_WAVEFORM_THRESHOLD;
    let Some(first) = samples.iter().position(audible) else { return samples };
    let last = samples.iter().rposition(audible).unwrap_or(first);
    let start = first.saturating_sub(80 * SAMPLES_PER_MS);
    let end = (last + 1 + trailing_ms * SAMPLES_PER_MS).min(samples.len());
    &samples[start..end]
}

fn token_ids(vocab: &HashMap<String, i64>, phonemes: &str) -> Result<Vec<i64>> {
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
        assert!(normalize_text("12nd").is_err());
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
        assert_eq!(normalize_text("$ and $x").unwrap(), "$ and $x");
        let text = "He paid $12.50 in 1969.";
        let words = spoken_words(text).unwrap();
        assert_eq!(words.iter().map(|w| w.spoken.as_str()).collect::<Vec<_>>(),
            ["he", "paid", "twelve", "dollars", "and", "fifty", "cents", "in", "nineteen", "sixty", "nine"]);
        assert_eq!(&text[words[2].source.clone()], "$12.50");
        assert_eq!(words[2].source, words[6].source);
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
}
