//! Initial native port of Leokani G2P 1.3 `piece_words` for already-normalized
//! ASCII English words and bounded out-of-vocabulary words. Upstream code MIT; model
//! and lexicon CC BY 4.0: Leokani G2P by Milliwatt Labs (milliwattlabs.com).
//! Source: https://github.com/Milliwatt-Labs/leokani-g2p/tree/df8bc119c0b45bc8bf885b1f5f8a6c19f3dee82c
//!
//! This intentionally rejects punctuation, numbers, unsupported case forms,
//! and long words requiring upstream split_long. It is not a full text normalizer.
use ort::{session::Session, value::Tensor};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, error::Error, ops::Range, path::Path, sync::{Arc, Mutex, OnceLock, Weak}};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const MAGIC: &[u8] = b"LKG2P13\x01";
const VOWELS: &str = "aeiouæɑɐɒɔəɛɜɪʊʌAEIOUWYᵊᵻɚɝ";
// A reusable G2P session can outlive an entire book. Never let a stream of
// unique names grow the OOV memoization table for the life of the process.
const MAX_OOV_CACHE_ENTRIES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordForm {
    pub source: Range<usize>,
    pub phonemes: Range<usize>,
    pub joined_to_next: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextPiece {
    pub phonemes: String,
    pub words: Vec<WordForm>,
}

pub struct ContextG2p {
    session: Session,
    encoder: Session,
    decoder: Session,
    shared: Arc<SharedData>,
    oov_cache: HashMap<String, String>,
}

/// Immutable parsed tables can be shared; ONNX sessions and OOV caches remain
/// independently owned by each frontend.
struct SharedData {
    chars: HashMap<String, i64>,
    output_symbols: Vec<String>,
    max_out: usize,
    lexicon: HashMap<String, Option<String>>,
    cased: HashMap<String, String>,
    number_atoms: HashMap<String, String>,
    variants: HashMap<String, Vec<String>>,
    word_ids: HashMap<String, i64>,
    symbol_ids: HashMap<String, i64>,
}

// One weak entry avoids keeping a book's pronunciation tables alive after
// its engines are dropped. Content hashes prevent reuse after asset changes,
// even if files are replaced without changing their paths or timestamps.
static SHARED_DATA: OnceLock<Mutex<Option<([u8; 32], Weak<SharedData>)>>> = OnceLock::new();

fn shared_data(common: &[u8], words: &[u8]) -> Result<Arc<SharedData>> {
    let mut digest = Sha256::new();
    digest.update((common.len() as u64).to_le_bytes());
    digest.update(common);
    digest.update(words);
    let key: [u8; 32] = digest.finalize().into();
    let mut slot = SHARED_DATA.get_or_init(|| Mutex::new(None)).lock().ok();
    if let Some(shared) = slot.as_ref().and_then(|slot| slot.as_ref())
        .filter(|(cached, _)| *cached == key).and_then(|(_, shared)| shared.upgrade()) {
        return Ok(shared);
    }
    let (doc, mut lexicon) = read_data(common, None)?;
    if doc["format"].as_str() != Some("leokani-g2p/1") { return Err("unsupported G2P data format".into()); }
    let lex_symbols: Vec<String> = serde_json::from_value(doc["lexiconSymbols"].clone())?;
    let (_, rest) = read_data(words, Some(&lex_symbols))?;
    lexicon.extend(rest);
    let max_out = doc["oov"]["maxOut"].as_u64().ok_or("missing OOV limit")? as usize;
    if max_out == 0 || max_out > 256 { return Err("invalid OOV limit".into()); }
    let shared = Arc::new(SharedData {
        chars: enumerate_ids_offset(&doc["chars"], 4)?,
        output_symbols: serde_json::from_value(doc["outSymbols"].clone())?,
        max_out,
        lexicon,
        cased: serde_json::from_value(doc["cased"].clone())?,
        number_atoms: serde_json::from_value(doc["numberAtoms"].clone())?,
        variants: serde_json::from_value(doc["variants"].clone())?,
        word_ids: enumerate_ids(&doc["contextWords"])?,
        symbol_ids: enumerate_ids(&doc["symbols"])?,
    });
    if let Some(slot) = slot.as_mut() { **slot = Some((key, Arc::downgrade(&shared))); }
    Ok(shared)
}

impl ContextG2p {
    pub fn load(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref();
        let common = std::fs::read(dir.join("leokani-g2p.data"))?;
        let words = std::fs::read(dir.join("leokani-g2p-words.data"))?;
        let shared = shared_data(&common, &words)?;
        drop(common);
        drop(words);
        let session = Session::builder()?
            .with_intra_threads(1)?
            .commit_from_file(dir.join("context.onnx"))?;
        let encoder = Session::builder()?
            .with_intra_threads(1)?
            .commit_from_file(dir.join("oov-encoder.onnx"))?;
        let decoder = Session::builder()?
            .with_intra_threads(1)?
            .commit_from_file(dir.join("oov-decoder.onnx"))?;
        Ok(Self {
            session,
            encoder,
            decoder,
            shared,
            oov_cache: HashMap::new(),
        })
    }

    /// Upstream single-word autoregressive OOV model. Longer strings require
    /// upstream split_long and are intentionally rejected for now.
    fn decode_oov(&mut self, word: &str) -> Result<String> {
        if let Some(value) = self.oov_cache.get(word) {
            return Ok(value.clone());
        }
        if word.chars().count() > 38 {
            return Err("G2P OOV word exceeds supported length".into());
        }
        let mut chars = vec![2i64];
        chars.extend(
            word.chars()
                .map(|c| *self.shared.chars.get(&c.to_string()).unwrap_or(&3)),
        );
        chars.push(1);
        let length = chars.len();
        let input = Tensor::from_array(([1usize, length], chars))?;
        let encoded = self.encoder.run(ort::inputs!["chars" => &input])?;
        let (shape, data) = encoded.get("memory")
            .ok_or("OOV encoder did not return memory")?
            .try_extract_tensor::<f32>()?;
        if shape.as_ref() != [1, length as i64, 160] {
            return Err("unexpected OOV encoder shape".into());
        }
        let memory = Tensor::from_array(([1usize, length, 160], data.to_vec()))?;
        let mut previous = vec![2i64];
        let mut output = String::new();
        let mut ended = false;
        for _ in 0..self.shared.max_out {
            let count = previous.len();
            let prev = Tensor::from_array(([1usize, count], previous.clone()))?;
            let decoded = self
                .decoder
                .run(ort::inputs!["memory" => &memory,"chars" => &input,"prev" => prev])?;
            let (shape, logits) = decoded.get("logits")
                .ok_or("OOV decoder did not return logits")?
                .try_extract_tensor::<f32>()?;
            if shape.len() != 3 || shape[0] != 1 || shape[1] != count as i64 || shape[2] <= 4 {
                return Err("unexpected OOV decoder shape".into());
            }
            let width = shape[2] as usize;
            let last = &logits[(count - 1) * width..count * width];
            if last.iter().any(|v| !v.is_finite()) {
                return Err("nonfinite OOV logits".into());
            }
            let mut choice = 0usize;
            for i in 1..last.len() {
                if last[i] > last[choice] {
                    choice = i;
                }
            }
            previous.push(choice as i64);
            if choice <= 1 {
                ended = true;
                break;
            }
            if choice >= 4 {
                output.push_str(
                    self.shared.output_symbols
                        .get(choice - 4)
                        .ok_or("invalid OOV symbol")?,
                );
            }
        }
        if !ended || output.is_empty() {
            return Err("G2P OOV decoder did not complete".into());
        }
        cache_oov(&mut self.oov_cache, word, &output);
        Ok(output)
    }

    /// Supported English phrase with ASCII clause punctuation. This is a
    /// conservative subset of the upstream full normalizer: ambiguous words
    /// that require contextual respelling, numbers, titles, unknown words and
    /// unsupported symbols return an error so callers can use another path.
    pub fn phrase_words(&mut self, text: &str) -> Result<ContextPiece> {
        if !text.contains('$') {
            return self.phrase_words_inner(text);
        }
        let (normalized, source_map, positions) = normalize_usd(text)?;
        let mut piece = self.phrase_words_inner(&normalized)?;
        for word in &mut piece.words {
            if let Some((_, source)) = source_map.iter().find(|(normal, _)| *normal == word.source)
            {
                word.source = source.clone();
            } else {
                let from = positions
                    .get(word.source.start)
                    .copied()
                    .flatten()
                    .ok_or("currency source mapping unavailable")?;
                let to = positions
                    .get(word.source.end)
                    .copied()
                    .flatten()
                    .ok_or("currency source mapping unavailable")?;
                word.source = from..to;
            }
        }
        Ok(piece)
    }

    fn phrase_words_inner(&mut self, text: &str) -> Result<ContextPiece> {
        if text.is_empty()
            || text.chars().any(|c| {
                !c.is_ascii_alphanumeric()
                    && !c.is_ascii_whitespace()
                    && !matches!(c, '.' | ',' | ';' | ':' | '!' | '?')
            })
        {
            return Err("G2P phrase requires ASCII alphabetic words and simple punctuation".into());
        }
        // A punctuation split would pronounce each side independently and lose
        // the meaning of decimals and clock times. Until the upstream number
        // normalizer is ported, send these to the fallback as a whole phrase.
        if text
            .as_bytes()
            .windows(3)
            .any(|w| w[0].is_ascii_digit() && matches!(w[1], b'.' | b':') && w[2].is_ascii_digit())
        {
            return Err("G2P phrase requires decimal or time normalization".into());
        }
        // Clause punctuation is also part of initialisms such as U.S.; the
        // general clause splitter cannot preserve their spoken form.
        if text
            .as_bytes()
            .windows(3)
            .any(|w| w[0].is_ascii_alphabetic() && w[1] == b'.' && w[2].is_ascii_alphabetic())
        {
            return Err("G2P phrase requires initialism normalization".into());
        }
        // Titles and other punctuation-sensitive transformations remain
        // unsupported until their full upstream normalizer is ported.
        for token in text
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|s| !s.is_empty())
        {
            if matches!(
                token.to_ascii_lowercase().as_str(),
                "dr" | "mr" | "mrs" | "ms" | "st" | "vs" | "etc" | "jr" | "sr" | "mt" | "prof"
            ) {
                return Err(format!(
                    "G2P phrase requires unsupported contextual normalization: {token}"
                )
                .into());
            }
            // These common heteronyms need the upstream contextual respelling
            // rules; default lexicon readings can silently pronounce them wrong.
            if matches!(
                token.to_ascii_lowercase().as_str(),
                "wound" | "bass" | "tear"
            ) {
                return Err(format!(
                    "G2P phrase requires unsupported heteronym normalization: {token}"
                )
                .into());
            }
        }
        let mut result = String::new();
        let mut words = Vec::new();
        let mut start = 0;
        for (i, c) in text
            .char_indices()
            .chain(std::iter::once((text.len(), '\0')))
        {
            if c != '\0' && !matches!(c, '.' | ',' | ';' | ':' | '!' | '?') {
                continue;
            }
            let raw = &text[start..i];
            let clause = raw.trim();
            if !clause.is_empty() {
                let leading = raw.len() - raw.trim_start().len();
                let (normalized, source_map) = rewrite_clause(clause)?;
                let mut piece = self.piece_words(&normalized)?;
                for word in &mut piece.words {
                    word.source = source_map
                        .iter()
                        .find(|(normal, _)| *normal == word.source)
                        .map(|(_, source)| source.clone())
                        .ok_or("normalized word lacks source mapping")?;
                }
                if !result.is_empty() {
                    result.push(' ');
                }
                let phoneme_offset = result.len();
                result.push_str(&piece.phonemes);
                for mut word in piece.words {
                    word.source =
                        start + leading + word.source.start..start + leading + word.source.end;
                    word.phonemes =
                        phoneme_offset + word.phonemes.start..phoneme_offset + word.phonemes.end;
                    words.push(word);
                }
            }
            if c != '\0' {
                result.push(c);
            }
            start = i + c.len_utf8();
        }
        if words.is_empty() {
            return Err("no pronounceable words".into());
        }
        Ok(ContextPiece {
            phonemes: result,
            words,
        })
    }

    /// One already-normalized clause without punctuation, digits or unsupported
    /// words. Output ranges map UTF-8 byte offsets in `text` to the same exact
    /// whole-clause phonemes passed to the TTS model, including joined words.
    pub fn piece_words(&mut self, text: &str) -> Result<ContextPiece> {
        if text.is_empty()
            || text
                .chars()
                .any(|c| !c.is_ascii_alphanumeric() && !c.is_ascii_whitespace())
        {
            return Err("G2P context subset only accepts normalized ASCII alphabetic words".into());
        }
        let mut ranges = Vec::new();
        let mut start = None;
        for (i, c) in text
            .char_indices()
            .chain(std::iter::once((text.len(), ' ')))
        {
            if c.is_ascii_whitespace() {
                if let Some(from) = start.take() {
                    ranges.push(from..i);
                }
            } else if start.is_none() {
                start = Some(i);
            }
        }
        if ranges.is_empty() || ranges.len() > 128 {
            return Err("empty or oversized G2P context".into());
        }
        let mut bases = Vec::new();
        let mut features = Vec::with_capacity(ranges.len() * 14);
        for (i, source) in ranges.iter().enumerate() {
            let word = &text[source.clone()];
            let lower = word.to_ascii_lowercase();
            let (base, source_type) = if let Some(base) = self.shared.cased.get(word).cloned() {
                (base, 0)
            } else {
                match self.shared.lexicon.get(&lower).cloned() {
                    Some(Some(base)) => (base, 0),
                    Some(None) => (self.decode_oov(&lower)?, 0),
                    None if word.chars().all(|c| c.is_ascii_digit()) => {
                        if word.len() > 2 || (word.len() > 1 && word.starts_with('0')) {
                            return Err("unsupported numeric form".into());
                        }
                        (
                            self.shared.number_atoms
                                .get(word)
                                .cloned()
                                .ok_or("missing numeric pronunciation")?,
                            2,
                        )
                    }
                    None if word.chars().all(|c| c.is_ascii_alphabetic()) => {
                        (self.decode_oov(word)?, 1)
                    }
                    None => return Err("mixed alphanumeric normalization unsupported".into()),
                }
            };
            bases.push(base.clone());
            let bb: String = base
                .chars()
                .filter(|c| !matches!(*c, 'ˈ' | 'ˌ' | ' '))
                .collect();
            let bbchars: Vec<_> = bb.chars().collect();
            let symbol = |c: Option<&char>| -> i64 {
                c.map(|v| *self.shared.symbol_ids.get(&v.to_string()).unwrap_or(&1))
                    .unwrap_or(0)
            };
            let shape = if word.chars().any(|c| c.is_ascii_digit()) {
                4
            } else if word == lower {
                0
            } else if word.chars().all(|c| c.is_ascii_uppercase()) {
                2
            } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase())
                && word.chars().skip(1).all(|c| c.is_ascii_lowercase())
            {
                1
            } else {
                3
            };
            let n = ranges.len();
            features.extend([
                *self.shared.word_ids.get(&lower).unwrap_or(&1),
                shape,
                symbol(bbchars.first()),
                symbol(bbchars.last()),
                symbol(bbchars.iter().rev().nth(1)),
                (base.matches('ˈ').count().min(3)) as i64,
                (base.matches('ˌ').count().min(3)) as i64,
                (bb.chars().filter(|c| VOWELS.contains(*c)).count().min(7)) as i64,
                (if base.is_empty() {
                    0
                } else {
                    (base.matches(' ').count() + 1).min(3)
                }) as i64,
                source_type,
                (i == 0) as i64,
                (i + 1 == n) as i64,
                i.min(7) as i64,
                (n - 1 - i).min(7) as i64,
            ]);
        }
        let input = Tensor::from_array(([1usize, ranges.len(), 14], features))?;
        let outputs = self.session.run(ort::inputs!["features" => input])?;
        let (shape, form) = outputs.get("form")
            .ok_or("G2P context model did not return form")?
            .try_extract_tensor::<f32>()?;
        let (join_shape, joins) = outputs.get("join")
            .ok_or("G2P context model did not return join")?
            .try_extract_tensor::<f32>()?;
        if shape.as_ref() != [1, ranges.len() as i64, 52]
            || join_shape.as_ref() != [1, ranges.len() as i64, 2]
            || form.iter().chain(joins.iter()).any(|x| !x.is_finite())
        {
            return Err("unexpected G2P context outputs".into());
        }
        let mut result = String::new();
        let mut words: Vec<WordForm> = Vec::new();
        for (i, source) in ranges.iter().enumerate() {
            let lower = text[source.clone()].to_ascii_lowercase();
            let variants = self.shared.variants.get(&lower).map_or(&[][..], Vec::as_slice);
            let chosen = pick(&form[i * 52..i * 52 + 52], &bases[i], variants)?;
            if chosen.is_empty() {
                return Err("empty word pronunciation".into());
            }
            let previous_join = words.last().is_some_and(|word| word.joined_to_next);
            if !result.is_empty() && !previous_join {
                result.push(' ');
            }
            let start = result.len();
            result.push_str(&chosen);
            let end = result.len();
            words.push(WordForm {
                source: source.clone(),
                phonemes: start..end,
                joined_to_next: joins[i * 2 + 1] > joins[i * 2],
            });
        }
        Ok(ContextPiece {
            phonemes: result,
            words,
        })
    }
}

fn cache_oov(cache: &mut HashMap<String, String>, word: &str, output: &str) {
    if cache.len() < MAX_OOV_CACHE_ENTRIES {
        cache.insert(word.to_owned(), output.to_owned());
    }
}

#[cfg(test)]
mod bounded_cache_tests {
    use super::*;

    #[test]
    #[ignore = "requires provisioned G2P assets and ONNX Runtime"]
    fn frontend_tables_are_shared_by_content_and_released_with_engines() {
        let dir = std::path::PathBuf::from(std::env::var("READER_G2P_DIR").expect("READER_G2P_DIR"));
        let common = std::fs::read(dir.join("leokani-g2p.data")).unwrap();
        let mut words = std::fs::read(dir.join("leokani-g2p-words.data")).unwrap();
        let mut first = ContextG2p::load(&dir).unwrap();
        let mut second = ContextG2p::load(&dir).unwrap();
        assert!(Arc::ptr_eq(&first.shared, &second.shared));
        for text in ["The amber lantern glows beside the window.", "A quizzacious creature walks.", "It has 2.5 meters."] {
            assert_eq!(first.phrase_words(text).ok(), second.phrase_words(text).ok(), "{text}");
        }
        assert!(first.phrase_words("The amber lantern glows beside the window.").is_ok());
        // A changed or corrupt data file must not reuse a live old table.
        words[0] ^= 0xff;
        assert!(shared_data(&common, &words).is_err());
        let weak = Arc::downgrade(&first.shared);
        drop(first); drop(second);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    #[ignore = "requires provisioned G2P assets and ONNX Runtime"]
    fn incompatible_context_and_oov_outputs_return_errors_without_panicking() {
        let assets = std::env::var("READER_G2P_DIR").expect("READER_G2P_DIR");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let session = |name: &str| Session::builder().unwrap().with_intra_threads(1).unwrap()
            .commit_from_file(fixture.join(name)).unwrap();
        let mut g2p = ContextG2p::load(&assets).unwrap();
        g2p.session = session("missing-form.onnx");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g2p.piece_words("hello")));
        assert_eq!(result.expect("missing form must not panic").err().unwrap().to_string(), "G2P context model did not return form");
        g2p.session = session("missing-join.onnx");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g2p.piece_words("hello")));
        assert_eq!(result.expect("missing join must not panic").err().unwrap().to_string(), "G2P context model did not return join");
        g2p.encoder = session("missing-memory.onnx");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g2p.decode_oov("qzxvjj")));
        assert_eq!(result.expect("missing memory must not panic").err().unwrap().to_string(), "OOV encoder did not return memory");
        let mut g2p = ContextG2p::load(&assets).unwrap();
        g2p.decoder = session("missing-oov-logits.onnx");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| g2p.decode_oov("qzxvjj")));
        assert_eq!(result.expect("missing logits must not panic").err().unwrap().to_string(), "OOV decoder did not return logits");
    }

    #[test]
    #[ignore = "requires G2P assets, eSpeak bundle and ONNX Runtime"]
    fn incompatible_context_output_can_use_espeak_fallback() {
        let assets = std::env::var("READER_G2P_DIR").expect("READER_G2P_DIR");
        let bundle = std::env::var("READER_ESPEAK_BUNDLE").expect("READER_ESPEAK_BUNDLE");
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/missing-form.onnx");
        let mut g2p = ContextG2p::load(assets).unwrap();
        g2p.session = Session::builder().unwrap().with_intra_threads(1).unwrap().commit_from_file(fixture).unwrap();
        let fallback = crate::espeak::Espeak::load(std::path::Path::new(&bundle).join("libespeak-ng.so"), Some(std::path::Path::new(&bundle))).unwrap();
        // Android and desktop both select eSpeak when phrase_words returns Err.
        let context = g2p.phrase_words("hello").ok();
        assert!(context.is_none());
        let output = fallback.phonemize_with_provenance("hello").unwrap();
        assert!(!output.phonemes.is_empty());
    }

    #[test]
    fn unique_words_cannot_grow_the_oov_cache_beyond_its_limit() {
        let mut cache = HashMap::new();
        for index in 0..MAX_OOV_CACHE_ENTRIES + 20 {
            cache_oov(&mut cache, &format!("word{index}"), "sound");
        }
        assert_eq!(cache.len(), MAX_OOV_CACHE_ENTRIES);
        assert_eq!(cache.get("word0").map(String::as_str), Some("sound"));
        assert!(!cache.contains_key(&format!("word{}", MAX_OOV_CACHE_ENTRIES)));
    }
}

/// Normalize a bounded USD token into the same words as upstream's normalizer.
/// Every emitted replacement word maps to the full original amount span.
fn normalize_usd(
    text: &str,
) -> Result<(
    String,
    Vec<(Range<usize>, Range<usize>)>,
    Vec<Option<usize>>,
)> {
    if !text.is_ascii() {
        return Err("non-ASCII currency context unsupported".into());
    }
    let b = text.as_bytes();
    let mut i = 0;
    let mut out = String::new();
    let mut boundaries = vec![Some(0)];
    let mut mappings = Vec::new();
    while i < b.len() {
        if b[i] != b'$' {
            out.push(b[i] as char);
            i += 1;
            boundaries.push(Some(i));
            continue;
        }
        let start = i;
        if i > 0 && !b[i - 1].is_ascii_whitespace() {
            return Err("currency token boundary unsupported".into());
        }
        i += 1;
        let digits = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits || i - digits > 2 || (i - digits > 1 && b[digits] == b'0') {
            return Err("currency amount unsupported".into());
        }
        let dollar: u32 = text[digits..i].parse()?;
        let mut cents = None;
        if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
            i += 1;
            let first = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i - first != 2 {
                return Err("currency fractional precision unsupported".into());
            }
            cents = Some(text[first..i].parse::<u32>()?);
        }
        if i < b.len() && !b[i].is_ascii_whitespace() && !b".,!?;:".contains(&b[i]) {
            return Err("currency token suffix unsupported".into());
        }
        let source = start..i;
        let mut parts = Vec::new();
        if dollar > 0 || cents.unwrap_or(0) == 0 {
            parts.push(format!(
                "{} dollar{}",
                dollar,
                if dollar == 1 { "" } else { "s" }
            ));
        }
        if let Some(c) = cents
            && c > 0
        {
            if !parts.is_empty() {
                parts.push("and".into());
            }
            parts.push(format!("{} cent{}", c, if c == 1 { "" } else { "s" }));
        }
        let replacement = parts.join(" ");
        let begin = out.len();
        out.push_str(&replacement);
        for (pos, token) in replacement.split_whitespace().scan(0, |offset, w| {
            let begin = *offset;
            *offset += w.len() + 1;
            Some((begin, w))
        }) {
            mappings.push((begin + pos..begin + pos + token.len(), source.clone()));
        }
        boundaries.extend(std::iter::repeat_n(None, replacement.len()));
        *boundaries
            .last_mut()
            .ok_or("currency boundary unavailable")? = Some(i);
    }
    Ok((out, mappings, boundaries))
}

/// Reproduce the bounded subset of upstream `respell` for simple words while
/// retaining exact original spans. Unsupported punctuation/numbers are gated
/// by the caller. Words are processed as one clause, preserving whole context.
fn rewrite_clause(clause: &str) -> Result<(String, Vec<(Range<usize>, Range<usize>)>)> {
    let mut source = Vec::new();
    let mut first = None;
    for (i, c) in clause
        .char_indices()
        .chain(std::iter::once((clause.len(), ' ')))
    {
        if c.is_ascii_whitespace() {
            if let Some(start) = first.take() {
                source.push(start..i);
            }
        } else if first.is_none() {
            first = Some(i);
        }
    }
    let lower: Vec<String> = source
        .iter()
        .map(|r| clause[r.clone()].to_ascii_lowercase())
        .collect();
    let mut out = String::new();
    let mut map = Vec::new();
    for (i, range) in source.iter().enumerate() {
        let word = &clause[range.clone()];
        let current = lower[i].as_str();
        let prev = i.checked_sub(1).map(|p| lower[p].as_str());
        let next = lower.get(i + 1).map(String::as_str);
        let following = &lower[i + 1..(i + 5).min(lower.len())];
        let aux = matches!(
            prev,
            Some(
                "am" | "are"
                    | "is"
                    | "was"
                    | "were"
                    | "do"
                    | "does"
                    | "did"
                    | "have"
                    | "has"
                    | "had"
                    | "can"
                    | "could"
                    | "will"
                    | "would"
                    | "shall"
                    | "should"
                    | "may"
                    | "might"
                    | "must"
            )
        );
        let replacement: Option<String> = if word == "I" && !aux {
            Some("eye".into())
        } else if current == "read"
            && (matches!(
                prev,
                Some(
                    "already"
                        | "just"
                        | "was"
                        | "were"
                        | "been"
                        | "had"
                        | "has"
                        | "have"
                        | "never"
                        | "once"
                        | "recently"
                )
            ) || following.iter().any(|w| {
                matches!(
                    w.as_str(),
                    "yesterday" | "last" | "earlier" | "ago" | "already" | "before"
                )
            }))
        {
            Some("red".into())
        } else if current == "lead"
            && (prev == Some("of")
                || matches!(
                    next,
                    Some(
                        "pipe"
                            | "pipes"
                            | "paint"
                            | "poisoning"
                            | "pencil"
                            | "pencils"
                            | "weight"
                            | "weights"
                            | "shot"
                            | "bullet"
                            | "bullets"
                            | "balloon"
                            | "acid"
                            | "crystal"
                            | "apron"
                            | "sinker"
                            | "solder"
                    )
                ))
        {
            Some("led".into())
        } else if matches!(current, "wind" | "winds")
            && (matches!(next, Some("up" | "down"))
                || (matches!(
                    next,
                    Some(
                        "the"
                            | "it"
                            | "up"
                            | "down"
                            | "back"
                            | "your"
                            | "my"
                            | "our"
                            | "his"
                            | "her"
                            | "them"
                            | "this"
                            | "that"
                            | "a"
                    )
                ) && (prev.is_none()
                    || matches!(
                        prev,
                        Some(
                            "to" | "will"
                                | "would"
                                | "can"
                                | "could"
                                | "must"
                                | "should"
                                | "please"
                                | "i"
                                | "we"
                                | "you"
                                | "they"
                                | "and"
                        )
                    ))))
        {
            Some(
                if current == "winds" {
                    "wineds"
                } else {
                    "wined"
                }
                .into(),
            )
        } else if current == "lives"
            && matches!(
                prev,
                Some(
                    "he" | "she"
                        | "it"
                        | "who"
                        | "that"
                        | "which"
                        | "everyone"
                        | "someone"
                        | "nobody"
                        | "one"
                        | "anyone"
                        | "everybody"
                        | "somebody"
                )
            )
        {
            Some("livs".into())
        } else if matches!(current, "tchaikovsky" | "chopin" | "goethe") {
            return Err("name respelling unsupported".into());
        } else {
            None
        };
        // Upstream has additional proper-name and contraction context rules;
        // reject those ambiguous forms rather than silently claiming parity.
        if current == "lives"
            && replacement.is_none()
            && i > 0
            && clause[source[i - 1].clone()]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_uppercase())
        {
            return Err("ambiguous lives normalization".into());
        }
        if !out.is_empty() {
            out.push(' ');
        }
        let begin = out.len();
        out.push_str(replacement.as_deref().unwrap_or(word));
        map.push((begin..out.len(), range.clone()));
    }
    Ok((out, map))
}

fn enumerate_ids(value: &Value) -> Result<HashMap<String, i64>> {
    enumerate_ids_offset(value, 2)
}
fn enumerate_ids_offset(value: &Value, offset: i64) -> Result<HashMap<String, i64>> {
    let list: Vec<String> = serde_json::from_value(value.clone())?;
    Ok(list
        .into_iter()
        .enumerate()
        .map(|(i, s)| (s, i as i64 + offset))
        .collect())
}

fn read_data(
    bytes: &[u8],
    external_symbols: Option<&[String]>,
) -> Result<(Value, HashMap<String, Option<String>>)> {
    if bytes.get(..8) != Some(MAGIC) {
        return Err("bad G2P data magic".into());
    }
    fn take_u32(b: &[u8], p: &mut usize) -> Result<usize> {
        let end = p.checked_add(4).ok_or("data overflow")?;
        let x = b.get(*p..end).ok_or("truncated G2P data")?;
        *p = end;
        Ok(u32::from_le_bytes(x.try_into()?) as usize)
    }
    fn take<'a>(b: &'a [u8], p: &mut usize, n: usize) -> Result<&'a [u8]> {
        let end = p.checked_add(n).ok_or("data overflow")?;
        let data = b.get(*p..end).ok_or("truncated G2P data")?;
        *p = end;
        Ok(data)
    }
    let mut p = 8;
    let json_len = take_u32(bytes, &mut p)?;
    let doc: Value = serde_json::from_slice(take(bytes, &mut p, json_len)?)?;
    let owned: Vec<String> = if external_symbols.is_none() {
        serde_json::from_value(doc["lexiconSymbols"].clone())?
    } else {
        Vec::new()
    };
    let symbols = external_symbols.unwrap_or(&owned);
    let count = take_u32(bytes, &mut p)?;
    let block = take_u32(bytes, &mut p)?;
    if block == 0 || count > 1_000_000 {
        return Err("invalid G2P lexicon dimensions".into());
    }
    let words_len = take_u32(bytes, &mut p)?;
    let words = take(bytes, &mut p, words_len)?;
    let forms_len = take_u32(bytes, &mut p)?;
    let forms = take(bytes, &mut p, forms_len)?;
    let mut wi = 0;
    let mut fi = 0;
    let mut previous = Vec::new();
    let mut lexicon = HashMap::with_capacity(count);
    for i in 0..count {
        let prefix = if i % block == 0 {
            0
        } else {
            let v = *words.get(wi).ok_or("truncated word prefix")? as usize;
            wi += 1;
            v
        };
        if prefix > previous.len() {
            return Err("invalid word prefix".into());
        }
        let end = words
            .get(wi..)
            .ok_or("truncated words")?
            .iter()
            .position(|x| *x == 10)
            .ok_or("missing word terminator")?
            + wi;
        let mut word = previous[..prefix].to_vec();
        word.extend_from_slice(&words[wi..end]);
        wi = end + 1;
        previous = word.clone();
        let form = if *forms.get(fi).ok_or("truncated form")? == 0xfe {
            fi += 1;
            None
        } else {
            let end = forms[fi..]
                .iter()
                .position(|x| *x == 0xff)
                .ok_or("missing form terminator")?
                + fi;
            let mut value = String::new();
            for &symbol in &forms[fi..end] {
                value.push_str(
                    symbols
                        .get(symbol as usize)
                        .ok_or("invalid lexicon symbol")?,
                );
            }
            fi = end + 1;
            Some(value)
        };
        lexicon.insert(String::from_utf8(word)?, form);
    }
    Ok((doc, lexicon))
}

fn pick(logits: &[f32], base: &str, variants: &[String]) -> Result<String> {
    let mut options = vec![
        Some(base.to_owned()),
        Some(base.replace('ˈ', "ˌ")),
        Some(base.replace(['ˈ', 'ˌ'], "")),
        Some(base.replacen('ˌ', "ˈ", 1)),
        Some(base.replacen('ˈ', "ˌ", 1)),
        Some(match base.rfind('ˈ') {
            Some(i) => format!("{}ˌ{}", &base[..i], &base[i + 'ˈ'.len_utf8()..]),
            None => base.into(),
        }),
        Some(base.replace('ˌ', "ˈ")),
    ];
    for i in 0..6 {
        options.push(variants.get(i).cloned());
    }
    let mut best: Option<(f32, usize)> = None;
    for (i, &score) in logits.iter().enumerate() {
        if options[i / 4].is_some() && best.is_none_or(|(best, _)| score > best) {
            best = Some((score, i));
        }
    }
    let (_, index) = best.ok_or("no valid G2P candidate")?;
    let mut output = options[index / 4].clone().ok_or("missing candidate")?;
    if !output.is_empty() {
        match index % 4 {
            1 if output.ends_with('t') => {
                output.pop();
                output.push('ɾ');
            }
            2 => output.push('ɹ'),
            3 if output.ends_with('ɾ') => {
                output.pop();
                output.push('t');
            }
            _ => (),
        }
    }
    Ok(output)
}
