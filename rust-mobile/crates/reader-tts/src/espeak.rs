//! Native eSpeak NG frontend. The eSpeak NG library and voice data are GPL-3.0;
//! distribution must comply with its license. The model's own CC-BY G2P is an
//! alternative, but has not yet been ported to Rust.
use libloading::Library;
use std::{
    collections::HashMap,
    error::Error,
    ffi::{CStr, CString, c_char, c_int, c_void},
    path::Path,
    sync::Mutex,
};
use unicode_segmentation::UnicodeSegmentation;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Initialize = unsafe extern "C" fn(c_int, c_int, *const c_char, c_int) -> c_int;
type SetVoice = unsafe extern "C" fn(*const c_char) -> c_int;
type Convert = unsafe extern "C" fn(*mut *const c_void, c_int, c_int) -> *const c_char;
// eSpeak uses global process state; protect all library calls and returned buffers.
static ESPEAK_LOCK: Mutex<()> = Mutex::new(());

pub struct Phonemized {
    /// Exact whole-utterance output used for synthesis.
    pub phonemes: String,
    /// UTF-8 source-to-phoneme ranges only where exact reconciliation succeeds.
    pub provenance: Option<Vec<crate::leokani::WordMapping>>,
    /// False when at least one spoken clause could not be mapped exactly.
    /// Consumers must retain an incomplete-highlighting warning in that case.
    pub provenance_complete: bool,
}

/// Match the native reader's contextual-first frontend and conservative
/// eSpeak fallback. Sharing this decision keeps cache validation equivalent to
/// foreground synthesis when the optional contextual model cannot map text.
pub fn phonemize_prefer_context(
    contextual: Option<&mut crate::g2p_context::ContextG2p>,
    espeak: &Espeak,
    text: &str,
) -> Result<Phonemized> {
    if let Some(piece) = contextual.and_then(|g| g.phrase_words(text).ok()) {
        Ok(Phonemized {
            phonemes: piece.phonemes,
            provenance: Some(piece.words.into_iter().map(|word| crate::leokani::WordMapping {
                source_bytes: word.source, phoneme_bytes: word.phonemes,
            }).collect()),
            provenance_complete: true,
        })
    } else {
        espeak.phonemize_with_provenance(text)
    }
}

pub struct Espeak {
    // Must stay alive for the lifetime of function pointers.
    _library: Library,
    set_voice: SetVoice,
    convert: Convert,
}

impl Espeak {
    /// `library` is a platform-specific eSpeak NG shared object, packaged by
    /// the app. `data_parent` is the parent directory of `espeak-ng-data`.
    pub fn load(library: impl AsRef<Path>, data_parent: Option<&Path>) -> Result<Self> {
        let _guard = ESPEAK_LOCK.lock().map_err(|_| "espeak lock poisoned")?;
        let data_path = data_parent
            .map(|p| CString::new(p.to_string_lossy().as_bytes()))
            .transpose()?;
        // SAFETY: caller supplies the trusted eSpeak library. Symbols are the
        // signatures from espeak-ng's public speak_lib.h and library stays live.
        let lib = unsafe { Library::new(library.as_ref())? };
        let (initialize, set_voice, convert): (Initialize, SetVoice, Convert) = unsafe {
            (
                *lib.get(b"espeak_Initialize\0")?,
                *lib.get(b"espeak_SetVoiceByName\0")?,
                *lib.get(b"espeak_TextToPhonemes\0")?,
            )
        };
        let data = data_path.as_ref().map_or(std::ptr::null(), |s| s.as_ptr());
        if unsafe { initialize(2, 0, data, 0x8000) } <= 0 {
            return Err("eSpeak NG data initialization failed".into());
        }
        if unsafe { set_voice(c"en-us".as_ptr()) } != 0 {
            return Err("eSpeak NG en-us voice unavailable".into());
        }
        Ok(Self {
            _library: lib,
            set_voice,
            convert,
        })
    }

    /// Sky's web frontend consumes unmodified IPA, with punctuation reattached
    /// after eSpeak conversion. Share the same process-wide lock as Leokani.
    pub fn phonemize_sky(&self, text: &str) -> Result<String> {
        let _guard = ESPEAK_LOCK.lock().map_err(|_| "espeak lock poisoned")?;
        if unsafe { (self.set_voice)(c"en-us".as_ptr()) } != 0 {
            return Err("eSpeak NG en-us voice unavailable".into());
        }
        crate::sky_frontend::phonemize_with(text, |piece| {
            let input = CString::new(piece)?;
            let mut cursor = input.as_ptr().cast::<c_void>();
            let mut clauses = Vec::new();
            while !cursor.is_null() {
                let before = cursor;
                // SAFETY: the input and eSpeak library stay alive, and its
                // global output buffer is copied while ESPEAK_LOCK is held.
                let result = unsafe { (self.convert)(&mut cursor, 1, 2) };
                if result.is_null() { break; }
                let clause = unsafe { CStr::from_ptr(result) }.to_str()?.trim();
                if !clause.is_empty() { clauses.push(clause.to_owned()); }
                if cursor == before { return Err("eSpeak cursor did not advance".into()); }
            }
            Ok(clauses.join(" "))
        })
    }

    /// Preserve whole-utterance pronunciation. Full provenance requires every
    /// individually phonemized word to match its contextual output, in order,
    /// except for explicitly recognized contextual reductions and forms of common words.
    /// If that fails, independently phonemized clauses may retain exact
    /// provenance after full-output reconstruction; completeness stays false.
    /// Bounded numeric tokens can span groups only on an exact match.
    pub fn phonemize_with_provenance(&self, text: &str) -> Result<Phonemized> {
        let phonemes = self.phonemize(text)?;
        // Keep only successful standalone pronunciations, for this utterance.
        // A failed conversion is retried normally rather than cached.
        let mut word_cache = HashMap::new();
        let full = self.exact_word_mapping(text, &phonemes, &mut word_cache);
        let provenance_complete = full.is_some();
        let provenance = full.or_else(|| self.exact_clause_mapping(text, &phonemes, &mut word_cache))
            .or_else(|| self.reconstructed_partial_mapping(text, &phonemes, &mut word_cache));
        Ok(Phonemized {
            phonemes,
            provenance,
            provenance_complete,
        })
    }

    /// Keep independently verified sides of a whitespace split only when
    /// together they reproduce the exact full utterance. This recovers words
    /// around unsupported text without inferring an offset through it. Bound
    /// both text and candidate splits so fallback work cannot grow unbounded.
    fn reconstructed_partial_mapping(&self, text: &str, phonemes: &str,
        word_cache: &mut HashMap<String, String>) -> Option<Vec<crate::leokani::WordMapping>> {
        if let Some(both) = self.reconstructed_two_sided_mapping(text, phonemes, word_cache) { return Some(both); }
        self.reconstructed_partial_mapping_with_policy(text, phonemes, word_cache, true)
    }

    /// When a single unsupported whitespace-delimited token separates two
    /// independently reconstructable sides, retain both. Each split must
    /// reproduce the complete phoneme stream, and the two retained mappings
    /// must be ordered and disjoint in both source and phoneme coordinates.
    fn reconstructed_two_sided_mapping(&self, text: &str, phonemes: &str,
        word_cache: &mut HashMap<String, String>) -> Option<Vec<crate::leokani::WordMapping>> {
        let cuts = partial_split_positions(text)?;
        let mut tokens = Vec::new();
        let mut cursor = 0;
        for token in text.split_whitespace() {
            let start = cursor + text[cursor..].find(token)?;
            let end = start + token.len();
            tokens.push((start, end, token));
            cursor = end;
        }
        let invalid: Vec<_> = tokens.iter().enumerate().filter(|(_, (_, _, token))|
            source_word_ranges(token).is_none()).map(|(index, _)| index).collect();
        if invalid.len() != 1 { return None; }
        let index = invalid[0];
        if index == 0 || index + 1 == tokens.len() { return None; }
        let before = tokens[index].0;
        let after = tokens[index + 1].0;
        if !cuts.contains(&before) || !cuts.contains(&after) { return None; }
        let verify = |cut: usize| -> Option<(String, String)> {
            let first = self.phonemize(&text[..cut]).ok()?;
            let remainder = phonemes.strip_prefix(&first)?.strip_prefix(' ')?;
            let second = self.phonemize(&text[cut..]).ok()?;
            (remainder == second).then_some((first, second))
        };
        let (first, _) = verify(before)?;
        let (prefix, last) = verify(after)?;
        let mut left = self.exact_word_mapping(&text[..before], &first, word_cache)?;
        let right = self.exact_word_mapping(&text[after..], &last, word_cache)?;
        if left.is_empty() || right.is_empty() { return None; }
        let shift = prefix.len() + 1;
        let right = right.into_iter().map(|word| crate::leokani::WordMapping {
            source_bytes: after + word.source_bytes.start..after + word.source_bytes.end,
            phoneme_bytes: shift + word.phoneme_bytes.start..shift + word.phoneme_bytes.end,
        }).collect::<Vec<_>>();
        if left.last()?.source_bytes.end > right.first()?.source_bytes.start
            || left.last()?.phoneme_bytes.end > right.first()?.phoneme_bytes.start { return None; }
        left.extend(right);
        Some(left)
    }

    fn reconstructed_partial_mapping_with_policy(&self, text: &str, phonemes: &str,
        word_cache: &mut HashMap<String, String>, early_exit: bool) -> Option<Vec<crate::leokani::WordMapping>> {
        let cuts = partial_split_positions(text)?;
        let mut best: Option<Vec<crate::leokani::WordMapping>> = None;
        // Visit larger prefixes first so a trailing unsupported token can be
        // handled without repeatedly remapping every shorter prefix.
        for cut in cuts.into_iter().rev() {
            let (left, right) = text.split_at(cut);
            if left.trim().is_empty() || right.trim().is_empty() { continue; }
            let Ok(first) = self.phonemize(left) else { continue; };
            let Some(suffix) = phonemes.strip_prefix(&first).and_then(|s| s.strip_prefix(' ')) else { continue; };
            let Ok(second) = self.phonemize(right) else { continue; };
            if suffix != second { continue; }
            let left_words = self.exact_word_mapping(left, &first, word_cache);
            let right_words = self.exact_word_mapping(right, &second, word_cache);
            if left_words.is_none() && right_words.is_none() { continue; }
            // A malformed first token on the right cannot become a valid
            // source range when whitespace-separated words are prepended.
            // Later splits were already evaluated, so shorter prefixes cannot
            // improve this candidate or an already recovered suffix.
            let invalid_right_token = left_words.is_some() && right_words.is_none()
                && right.split_whitespace().next().is_some_and(|token| source_word_ranges(token).is_none());
            let mut candidate = left_words.unwrap_or_default();
            candidate.extend(right_words.unwrap_or_default().into_iter().map(|word| crate::leokani::WordMapping {
                source_bytes: cut + word.source_bytes.start..cut + word.source_bytes.end,
                phoneme_bytes: first.len() + 1 + word.phoneme_bytes.start..first.len() + 1 + word.phoneme_bytes.end,
            }));
            if best.as_ref().is_none_or(|current| candidate.len() >= current.len()) { best = Some(candidate); }
            if early_exit && invalid_right_token { break; }
        }
        best
    }

    /// eSpeak processes punctuation-delimited pieces independently in
    /// `phonemize`. If a piece cannot map every word, retain only other pieces
    /// whose complete standalone mapping succeeds. Reconstruct and compare
    /// the entire synthesis input before returning any partial mapping, so a
    /// changed pronunciation or unexpected separator cannot shift offsets.
    fn exact_clause_mapping(&self, text: &str, phonemes: &str, word_cache: &mut HashMap<String, String>) -> Option<Vec<crate::leokani::WordMapping>> {
        let pieces = clause_pieces(text);
        // A single spoken piece has already failed whole-sentence mapping;
        // repeating it cannot recover another independently verified clause.
        if pieces.iter().filter(|(piece, punctuation)| !punctuation && !piece.trim().is_empty()).take(2).count() < 2 {
            return None;
        }
        let mut reconstructed = String::new();
        let mut source_offset = 0usize;
        let mut mappings = Vec::new();
        let mut missing = false;
        for (piece, punctuation) in pieces {
            if punctuation {
                reconstructed.push_str(piece);
            } else if !piece.trim().is_empty() {
                let spoken = self.phonemize(piece).ok()?;
                if !reconstructed.is_empty() { reconstructed.push(' '); }
                let phoneme_offset = reconstructed.len();
                reconstructed.push_str(&spoken);
                if let Some(words) = self.exact_word_mapping(piece, &spoken, word_cache) {
                    mappings.extend(words.into_iter().map(|word| crate::leokani::WordMapping {
                        source_bytes: source_offset + word.source_bytes.start..source_offset + word.source_bytes.end,
                        phoneme_bytes: phoneme_offset + word.phoneme_bytes.start..phoneme_offset + word.phoneme_bytes.end,
                    }));
                } else {
                    missing = true;
                }
            }
            source_offset += piece.len();
        }
        (missing && !mappings.is_empty() && source_offset == text.len() && reconstructed == phonemes)
            .then_some(mappings)
    }

    fn exact_word_mapping(
        &self,
        text: &str,
        phonemes: &str,
        word_cache: &mut HashMap<String, String>,
    ) -> Option<Vec<crate::leokani::WordMapping>> {
        self.exact_word_mapping_with_compounds(text, phonemes, false, word_cache)
            .or_else(|| text.contains('-').then(|| self.exact_word_mapping_with_compounds(text, phonemes, true, word_cache)).flatten())
    }

    fn exact_word_mapping_with_compounds(
        &self,
        text: &str,
        phonemes: &str,
        allow_compounds: bool,
        word_cache: &mut HashMap<String, String>,
    ) -> Option<Vec<crate::leokani::WordMapping>> {
        let source_words = if allow_compounds {
            source_word_ranges_with_compounds(text, true)?
        } else { source_word_ranges(text)? };
        let mut groups = Vec::new();
        let mut group_start = None;
        for (i, c) in phonemes
            .char_indices()
            .chain(std::iter::once((phonemes.len(), ' ')))
        {
            if c.is_whitespace() {
                if let Some(first) = group_start.take() {
                    groups.push(first..i);
                }
            } else if group_start.is_none() {
                group_start = Some(i);
            }
        }
        if groups.is_empty() {
            return None;
        }
        let mut words = Vec::with_capacity(groups.len());
        let mut group_index = 0usize;
        let mut source_words = source_words.into_iter().peekable();
        while let Some(source) = source_words.next() {
            let word = &text[source.clone()];
            let alone = if let Some(cached) = word_cache.get(word) {
                cached
            } else {
                let spoken = self.phonemize(word).ok()?;
                word_cache.entry(word.to_owned()).or_insert(spoken)
            };
            let group_count = if word.starts_with(['$', '€', '£']) || word.bytes().next().is_some_and(|b| b.is_ascii_digit()) {
                alone.split_whitespace().count()
            } else { 1 };
            if group_count == 0 { return None; }
            let end_index = group_index.checked_add(group_count)?;
            let matched_groups = groups.get(group_index..end_index)?;
            let mut phoneme_bytes = matched_groups.first()?.start..matched_groups.last()?.end;
            let suffix_len = phonemes[phoneme_bytes.clone()]
                .trim_end_matches(['.', ',', ';', ':', '!', '?', '—', '…'])
                .len();
            phoneme_bytes.end = phoneme_bytes.start + suffix_len;
            let contextual = &phonemes[phoneme_bytes.clone()];
            let next = groups.get(end_index).map(|range| &phonemes[range.clone()]);
            // eSpeak can join "on the" or reduced "for the" into one group.
            // Verify both standalone words and the exact observed prefix;
            // model-token validation can still reject a crossed boundary.
            let fused = if word.eq_ignore_ascii_case("on") && same_except_stress(alone, "ɔn") {
                Some("ɔn")
            } else if word.eq_ignore_ascii_case("for") && same_except_stress(alone, "fɔɹ") {
                Some("fəɹ")
            } else { None };
            if let Some(prefix) = fused.filter(|_| group_count == 1) {
                if let Some(next_source) = source_words.peek() {
                    let article = &text[next_source.clone()];
                    let separator = &text[source.end..next_source.start];
                    if article.eq_ignore_ascii_case("the") && !separator.is_empty()
                        && separator.chars().all(char::is_whitespace) {
                        let article_alone = self.phonemize(article).ok()?;
                        let contextual_article = contextual.strip_prefix(prefix);
                        if article_alone == "ðə" && contextual_article.is_some_and(|part|
                            part == "ðə" || crate::contextual_the::matches(article, &article_alone, part, next)) {
                            let split = phoneme_bytes.start + prefix.len();
                            words.push(crate::leokani::WordMapping {
                                source_bytes: source.clone(), phoneme_bytes: phoneme_bytes.start..split,
                            });
                            words.push(crate::leokani::WordMapping {
                                source_bytes: next_source.clone(), phoneme_bytes: split..phoneme_bytes.end,
                            });
                            source_words.next();
                            group_index = end_index;
                            continue;
                        }
                    }
                }
            }
            if alone.as_str() != contextual && !same_except_stress(alone, contextual)
                && !crate::contextual_the::matches(word, alone, contextual, next)
                && !crate::contextual_it::matches(word, alone, contextual, next)
                && !linking_hour(word, alone, contextual, next, source_words.peek().is_some_and(|next_source| {
                    let between = &text[source.end..next_source.start];
                    !between.is_empty() && between.chars().all(char::is_whitespace)
                }))
                && !crate::contextual_has::matches(word, alone, contextual)
                && !crate::contextual_article::matches(word, alone, contextual, next)
                && !crate::contextual_to::matches(word, alone, contextual, next) {
                return None;
            }
            for (i, group) in matched_groups.iter().enumerate() {
                let end = if i + 1 == group_count { phoneme_bytes.end } else { group.end };
                if group.start >= end { return None; }
                words.push(crate::leokani::WordMapping {
                    source_bytes: source.clone(), phoneme_bytes: group.start..end,
                });
            }
            group_index = end_index;
        }
        if group_index != groups.len() { return None; }
        Some(words)
    }

    /// Convert natural-language text to Kokoro-style phonemes. This does not
    /// itself infer source-word mappings.
    pub fn phonemize(&self, text: &str) -> Result<String> {
        let _guard = ESPEAK_LOCK.lock().map_err(|_| "espeak lock poisoned")?;
        if unsafe { (self.set_voice)(c"en-us".as_ptr()) } != 0 {
            return Err("eSpeak NG en-us voice unavailable".into());
        }
        let mut output = String::new();
        let mut has_speech = false;
        for (piece, punctuation) in clause_pieces(text) {
            if punctuation {
                output.push_str(piece);
                continue;
            }
            if piece.trim().is_empty() {
                continue;
            }
            let input = CString::new(piece)?;
            let mut cursor = input.as_ptr().cast::<c_void>();
            while !cursor.is_null() {
                // SAFETY: input remains live, cursor is advanced by eSpeak, and
                // the global returned C string is copied under the mutex.
                let result = unsafe { (self.convert)(&mut cursor, 1, 0x82 | (b'^' as c_int) << 8) };
                if result.is_null() {
                    break;
                }
                let clause = unsafe { CStr::from_ptr(result) }.to_str()?.trim();
                if !clause.is_empty() {
                    if !output.is_empty() {
                        output.push(' ');
                    }
                    output.push_str(&to_kokoro(clause));
                    has_speech = true;
                }
            }
        }
        if !has_speech {
            return Err("no pronounceable text".into());
        }
        Ok(output)
    }
}

fn partial_split_positions(text: &str) -> Option<Vec<usize>> {
    if text.len() > 512 { return None; }
    let mut cuts = Vec::new();
    let mut whitespace_end = None;
    for (index, grapheme) in text.grapheme_indices(true) {
        if grapheme.chars().all(char::is_whitespace) {
            whitespace_end = Some(index + grapheme.len());
        } else if let Some(cut) = whitespace_end.take() {
            if cut > 0 && cut < text.len() { cuts.push(cut); }
            if cuts.len() > 32 { return None; }
        }
    }
    Some(cuts)
}

/// Stress can move or disappear in a phrase without changing the phoneme
/// sequence. Keep the original contextual bytes and require every other
/// character to match; this never substitutes a pronunciation for audio.
fn same_except_stress(alone: &str, contextual: &str) -> bool {
    fn phonemes(s: &str) -> impl Iterator<Item = char> + Clone + '_ {
        s.chars().filter(|c| !matches!(c, 'ˈ' | 'ˌ'))
    }
    phonemes(alone).clone().next().is_some() && phonemes(alone).eq(phonemes(contextual))
}

/// eSpeak duplicates the final rhotic in "hour" before a following vowel.
/// This accepts only the observed complete phoneme groups and adjacent source
/// words; token-to-frame validation remains responsible for usable timings.
fn linking_hour(word: &str, alone: &str, contextual: &str, next: Option<&str>, adjacent: bool) -> bool {
    adjacent && word.eq_ignore_ascii_case("hour") && same_except_stress(alone, "ˈWəɹ")
        && same_except_stress(contextual, "ˈWəɹɹ")
        && next.and_then(|group| group.trim_start_matches(['ˈ', 'ˌ']).chars().next())
            .is_some_and(|c| "aɑæɛeɪiɔoʊuʌəɜAIWYOᵻ".contains(c))
}

/// Candidate ranges are only accepted after the independent phoneme
/// comparison in `exact_word_mapping`; this scanner does not infer speech.
fn source_word_ranges(text: &str) -> Option<Vec<std::ops::Range<usize>>> {
    source_word_ranges_with_compounds(text, false)
}

/// Numbers may be enclosed in ordinary quotation marks or parentheses. A
/// leading sign remains unsupported; currency is handled as part of a
/// validated token instead of being discarded as a delimiter.
fn numeric_opening_delimiter(c: char) -> bool {
    c.is_whitespace() || matches!(c, '(' | '[' | '{' | '（' | '【' | '「' | '『' | '"' | '\'' | '“' | '‘')
}

fn numeric_closing_delimiter(grapheme: &str, remaining: &str) -> bool {
    grapheme.chars().all(char::is_whitespace)
        || matches!(grapheme, "." | "," | "!" | "?" | ";" | ")" | "]" | "}" | "）" | "】" | "」" | "』" | "\"" | "'" | "”" | "’")
        || (grapheme == ":" && !remaining.chars().next().is_some_and(|c| c.is_ascii_digit()))
}

/// Recognize a bounded, canonical ordinal as one source word. The caller
/// still compares its complete isolated pronunciation with the phrase.
fn ordinal_end(text: &str, begin: usize) -> Option<usize> {
    let rest = text.get(begin..)?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=4).contains(&digits) || (digits > 1 && rest.starts_with('0')) { return None; }
    let number: u16 = rest.get(..digits)?.parse().ok()?;
    if number == 0 { return None; }
    let suffix = rest.get(digits..digits + 2)?;
    let expected = if (11..=13).contains(&(number % 100)) { "th" } else {
        match number % 10 { 1 => "st", 2 => "nd", 3 => "rd", _ => "th" }
    };
    if !suffix.eq_ignore_ascii_case(expected) { return None; }
    let end = begin + digits + 2;
    if let Some(next) = text.get(end..)?.chars().next() {
        let mut encoded = [0; 4];
        let delimiter = next.encode_utf8(&mut encoded);
        if !numeric_closing_delimiter(delimiter, &text[end + next.len_utf8()..]) { return None; }
    }
    Some(end)
}

fn source_word_ranges_with_compounds(text: &str, allow_compounds: bool) -> Option<Vec<std::ops::Range<usize>>> {
    let mut words = Vec::new();
    let mut start: Option<usize> = None;
    for (i, grapheme) in text.grapheme_indices(true).chain(std::iter::once((text.len(), " "))) {
        let first = grapheme.chars().next().unwrap_or(' ');
        if matches!(grapheme, "$" | "€" | "£") {
            // A currency symbol is part of the displayed amount only when it
            // begins a standalone numeric token. Never silently drop signs or
            // accept mixed currency/number expressions.
            if start.is_some() || !text[i + grapheme.len()..].bytes().next().is_some_and(|b| b.is_ascii_digit())
                || (i > 0 && !text[..i].chars().next_back().is_some_and(numeric_opening_delimiter)) {
                return None;
            }
            start = Some(i);
            continue;
        }
        let numeric = start.is_some_and(|begin| text.as_bytes()[begin].is_ascii_digit()
            || text[begin..].starts_with(['$', '€', '£']));
        let digit = grapheme.len() == 1 && first.is_ascii_digit();
        let decimal_point = grapheme == "."
            && numeric
            && text[i + 1..].chars().next().is_some_and(|c| c.is_ascii_digit());
        // A comma directly between digits belongs to one candidate numeric
        // source span. Validate the complete grouping below before mapping it;
        // this deliberately rejects ambiguous lists such as `1,2`.
        let grouped_comma = grapheme == ","
            && numeric
            && text[..i].bytes().next_back().is_some_and(|b| b.is_ascii_digit())
            && text[i + 1..].bytes().next().is_some_and(|b| b.is_ascii_digit());
        // Keep a numeric colon inside one candidate source span. The full
        // shape is validated below and the actual contextual phonemes must
        // still match the independent pronunciation exactly.
        let numeric_colon = grapheme == ":"
            && numeric
            && text[..i].bytes().next_back().is_some_and(|b| b.is_ascii_digit())
            && text[i + 1..].bytes().next().is_some_and(|b| b.is_ascii_digit());
        // Keep a bounded page-like range as one displayed source span. Its
        // standalone phonemes must still match the complete phrase exactly.
        let numeric_range = matches!(grapheme, "-" | "–") && numeric
            && text[..i].bytes().next_back().is_some_and(|b| b.is_ascii_digit())
            && text[i + grapheme.len()..].bytes().next().is_some_and(|b| b.is_ascii_digit());
        // Preserve a percent sign as part of the displayed numeric range.
        // The entire isolated and contextual pronunciations must still match.
        let numeric_percent = grapheme == "%"
            && numeric && start.is_some_and(|begin| !text[begin..i].contains('%'))
            && text[..i].bytes().next_back().is_some_and(|b| b.is_ascii_digit());
        let ordinal_letter = numeric && first.is_ascii_alphabetic()
            && start.and_then(|begin| ordinal_end(text, begin)).is_some_and(|end| i < end);
        let apostrophe = matches!(grapheme, "'" | "’" | "‘" | "ʼ");
        let joiner = apostrophe || (allow_compounds && grapheme == "-");
        let interior_joiner = joiner
            && start.is_some()
            && text[i + grapheme.len()..].chars().next().is_some_and(char::is_alphabetic);
        if (!apostrophe && first.is_alphabetic()) || interior_joiner || digit || decimal_point || grouped_comma || numeric_colon || numeric_range || numeric_percent {
            if let Some(begin) = start {
                if numeric != (digit || decimal_point || grouped_comma || numeric_colon || numeric_range || numeric_percent || ordinal_letter) { return None; }
                if decimal_point && text[begin..i].contains('.') { return None; }
                if text[begin..i].contains('%') { return None; }
            } else {
                // Restrict numeric tokens to simple standalone numbers.
                // Signs and mixed alphanumeric forms keep the old
                // fail-closed behavior.
                if digit && i > 0 && !text[..i].chars().next_back().is_some_and(numeric_opening_delimiter) {
                    return None;
                }
                start = Some(i);
            }
        } else {
            if !apostrophe && first.is_alphanumeric() { return None; }
            if let Some(begin) = start.take() {
                let word = text[begin..i].to_ascii_lowercase();
                if word.as_bytes()[0].is_ascii_digit() || word.starts_with(['$', '€', '£']) {
                    let amount = word.strip_prefix(['$', '€', '£']).unwrap_or(&word);
                    let number = if ordinal_end(&word, 0) == Some(word.len()) {
                        &word[..word.len() - 2]
                    } else { amount.strip_suffix('%').unwrap_or(amount) };
                    if (word != amount && (amount.ends_with('%') || amount.contains(':')))
                        || (amount.ends_with('%') && number.contains(':')) { return None; }
                    let (integer, fraction) = number.split_once('.').map_or((number, None), |(a, b)| (a, Some(b)));
                    // Only canonical ASCII thousands groups are candidates.
                    // The spoken form is still verified against the exact
                    // whole-phrase phonemes by `exact_word_mapping`.
                    let valid_integer = if integer.contains(['-', '–']) {
                        let Some((left, right)) = integer.split_once(['-', '–']) else { return None; };
                        let valid_endpoint = |part: &str| !part.is_empty() && part.len() <= 4
                            && !(part.len() > 1 && part.starts_with('0'))
                            && part.bytes().all(|b| b.is_ascii_digit());
                        word == number && fraction.is_none() && valid_endpoint(left) && valid_endpoint(right)
                    } else if integer.contains(':') {
                        // A bounded two-part form covers common ratios and
                        // clock displays without interpreting their meaning.
                        // Other forms remain unsupported rather than guessed.
                        let Some((left, right)) = integer.split_once(':') else { return None; };
                        fraction.is_none() && (1..=2).contains(&left.len()) && (1..=2).contains(&right.len())
                            && left.bytes().all(|b| b.is_ascii_digit())
                            && right.bytes().all(|b| b.is_ascii_digit())
                    } else if integer.contains(',') {
                        let mut groups = integer.split(',');
                        let first = groups.next().unwrap_or("");
                        let rest: Vec<_> = groups.collect();
                        !first.is_empty() && first.len() <= 3 && !first.starts_with('0')
                            && first.bytes().all(|b| b.is_ascii_digit())
                            && (1..=3).contains(&rest.len())
                            && rest.iter().all(|group| group.len() == 3 && group.bytes().all(|b| b.is_ascii_digit()))
                    } else {
                        !(integer.len() > 1 && integer.starts_with('0'))
                            && integer.parse::<u16>().ok().is_some_and(|n| n <= 9999)
                    };
                    // Plain decimals with up to six fractional digits remain
                    // bounded, and their complete spoken form must still
                    // match in context. Keep stricter limits on grouped,
                    // currency and percentage expressions.
                    let max_fraction = if word == number && !integer.contains(',') { 6 } else { 4 };
                    if !valid_integer
                        || fraction.is_some_and(|f| f.is_empty() || f.len() > max_fraction || !f.bytes().all(|b| b.is_ascii_digit()))
                        || !numeric_closing_delimiter(grapheme, text.get(i + grapheme.len()..).unwrap_or(""))
                        || (grapheme == "." && text[i + 1..].chars().next().is_some_and(|c| c.is_ascii_digit())) {
                        return None;
                    }
                }
                // Retain a title's period for exact standalone comparison.
                let end = if grapheme == "." && is_title(&word) { i + 1 } else { i };
                words.push(begin..end);
            }
        }
    }
    Some(words)
}

/// Keep the interior periods of these two abbreviations only when they are
/// followed by a lower-case word in the same clause. The terminating period
/// of a sentence remains punctuation for the speech model. eSpeak needs the
/// complete `e.g.` spelling and following context to expand "for example".
fn embedded_example_abbreviation_period(text: &str, position: usize) -> bool {
    let bytes = text.as_bytes();
    let start = if position >= 1 && bytes.get(position + 2) == Some(&b'.') {
        position - 1
    } else if position >= 3 && bytes.get(position - 2) == Some(&b'.') {
        position - 3
    } else {
        return false;
    };
    let Some(token) = bytes.get(start..start.saturating_add(4)) else { return false; };
    if token[1] != b'.' || token[3] != b'.'
        || !matches!((token[0].to_ascii_lowercase(), token[2].to_ascii_lowercase()), (b'e', b'g') | (b'i', b'e'))
    { return false; }
    if start > 0 && !text[..start].chars().next_back().is_some_and(|c| {
        c.is_whitespace() || matches!(c, '(' | '[' | '{' | '"' | '\'' | '“' | '‘')
    }) { return false; }
    let rest = &text[start + 4..];
    if !rest.chars().next().is_some_and(char::is_whitespace) { return false; }
    rest.trim_start().chars().next().is_some_and(|c| c.is_ascii_lowercase())
}

/// Split spoken clauses while retaining punctuation for the speech model.
/// Do not split decimal points, numeric colons, grouped numbers, or common titles such as "Dr.".
fn clause_pieces(text: &str) -> Vec<(&str, bool)> {
    let mut output = Vec::new();
    let mut start = 0;
    for (position, c) in text.char_indices() {
        if !matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '—' | '…') {
            continue;
        }
        // eSpeak uses the surrounding numeric context to interpret times,
        // ratios, and similar expressions. Splitting `2:1` into separate
        // calls can omit the spoken word "colon" in a ratio.
        if c == ':'
            && text[..position].chars().next_back().is_some_and(|x| x.is_ascii_digit())
            && text[position + c.len_utf8()..].chars().next().is_some_and(|x| x.is_ascii_digit())
        {
            continue;
        }
        // Keep conventional three-digit number groups in one eSpeak call.
        // Splitting `1,000` makes it read as separate 1 and 000 instead of
        // one thousand. Keep ordinary numeric-list commas (e.g. `1,2`).
        if c == ',' && text[..position].bytes().next_back().is_some_and(|b| b.is_ascii_digit()) {
            let rest = text[position + 1..].as_bytes();
            if rest.len() >= 3 && rest[..3].iter().all(u8::is_ascii_digit)
                && rest.get(3).is_none_or(|b| !b.is_ascii_digit())
            {
                continue;
            }
        }
        if c == '.' {
            if embedded_example_abbreviation_period(text, position) { continue; }
            let before = &text[..position];
            let after = &text[position + c.len_utf8()..];
            if before
                .chars()
                .next_back()
                .is_some_and(|x| x.is_ascii_digit())
                && after.chars().next().is_some_and(|x| x.is_ascii_digit())
            {
                continue;
            }
            let word = before
                .split_whitespace()
                .last()
                .unwrap_or("")
                .trim_start_matches(|x: char| !x.is_alphabetic())
                .to_ascii_lowercase();
            if is_title(&word) {
                continue;
            }
        }
        if start < position {
            output.push((&text[start..position], false));
        }
        let end = position + c.len_utf8();
        output.push((&text[position..end], true));
        start = end;
    }
    if start < text.len() {
        output.push((&text[start..], false));
    }
    output
}

fn is_title(word: &str) -> bool {
    matches!(
        word,
        "dr" | "mr" | "mrs" | "ms" | "st" | "vs" | "etc" | "jr" | "sr" | "mt"
    )
}

/// Convert eSpeak IPA to the symbol inventory used by Leokani, following its
/// published inference frontend. Apply longer substitutions first.
fn to_kokoro(ipa: &str) -> String {
    let mut s = ipa.trim().to_owned();
    for (from, to) in [
        ("ʔˌn̩", "tn"),
        ("ʔn̩", "tn"),
        ("ʔn", "tn"),
        ("ʔ", "t"),
        ("a^ɪ", "I"),
        ("a^ʊ", "W"),
        ("d^ʒ", "ʤ"),
        ("e^ɪ", "A"),
        ("t^ʃ", "ʧ"),
        ("ɔ^ɪ", "Y"),
        ("ə^l", "ᵊl"),
        ("ʲo", "jo"),
        ("ʲə", "jə"),
        ("ʲ", ""),
        ("ɚ", "əɹ"),
        ("r", "ɹ"),
        ("x", "k"),
        ("ç", "k"),
        ("ɐ", "ə"),
        ("ɬ", "l"),
        ("̃", ""),
        ("e", "A"),
    ] {
        s = s.replace(from, to);
    }
    // Combining syllabic mark comes after its consonant in IPA.
    let mut shifted = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '\u{0329}' {
            if let Some(last) = shifted.pop() {
                shifted.push('ᵊ');
                shifted.push(last);
            }
        } else {
            shifted.push(c);
        }
    }
    for (from, to) in [
        ("o^ʊ", "O"),
        ("ɜːɹ", "ɜɹ"),
        ("ɜː", "ɜɹ"),
        ("ɪə", "iə"),
        ("ː", ""),
        ("o", "ɔ"),
        ("^", ""),
    ] {
        shifted = shifted.replace(from, to);
    }
    shifted
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stress_only_reconciliation_preserves_all_other_phonemes() {
        assert!(same_except_stress("wˈɛnt", "wɛnt"));
        assert!(same_except_stress("ɡˈO", "ɡˌO"));
        assert!(!same_except_stress("wˈɛnt", "wænt"));
        assert!(!same_except_stress("ˈ", "ˌ"));
        assert!(!same_except_stress("a", "ab"));
    }
    #[test]
    fn linking_hour_requires_the_observed_groups_and_adjacent_vowel() {
        assert!(linking_hour("Hour", "ˈWəɹ", "ˈWəɹɹ", Some("əɡˈO"), true));
        assert!(linking_hour("hour", "ˈWəɹ", "Wəɹɹ", Some("ˈɛndᵻd"), true));
        for (word, alone, context, next, adjacent) in [
            ("our", "ˈWəɹ", "ˈWəɹɹ", Some("əɡˈO"), true),
            ("hours", "ˈWəɹ", "ˈWəɹɹ", Some("əɡˈO"), true),
            ("hour", "ˈWəɹ", "ˈWəɹɹ", Some("pˈæsᵻz"), true),
            ("hour", "ˈWəɹ", "ˈWəɹɹ", None, true),
            ("hour", "ˈWəɹ", "ˈWəɹɹ", Some("əɡˈO"), false),
            ("hour", "ˈWəɹ", "ˈWəɹɹɹ", Some("əɡˈO"), true),
            ("hour", "ˈWəɹz", "ˈWəɹɹ", Some("əɡˈO"), true),
        ] { assert!(!linking_hour(word, alone, context, next, adjacent)); }
    }

    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_model_contextual_to_preserves_audio_and_maps_word_ranges() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = crate::leokani::Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, expected) in [
            ("We walk to 2.5 beaches.", vec!["We", "walk", "to", "2.5", "beaches"]),
            ("She went to 2.5 beaches.", vec!["She", "went", "to", "2.5", "beaches"]),
            ("We go to eat 2.5 meals.", vec!["We", "go", "to", "eat", "2.5", "meals"]),
            ("They went to 2.5 stores, then stopped.", vec!["They", "went", "to", "2.5", "stores", "then", "stopped"]),
        ] {
            let phonemized = espeak.phonemize_with_provenance(text).unwrap();
            assert!(phonemized.provenance_complete, "{text}");
            let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.).unwrap();
            let mapped = model.synthesize_sentence(text, &phonemized, 1.).unwrap();
            assert_eq!(mapped.pcm, direct.pcm, "{text}");
            assert!(!mapped.incomplete, "{text}");
            let words = mapped.words.unwrap();
            assert_eq!(words.iter().map(|w| &text[w.source_bytes.clone()]).collect::<Vec<_>>(), expected, "{text}");
            assert!(words.iter().all(|w| w.samples.start < w.samples.end && w.samples.end <= mapped.pcm.len()));
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_model_ordinals_preserve_audio_and_complete_source_ranges() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = crate::leokani::Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, expected) in [
            ("The 3rd chapter begins here.", vec!["The", "3rd", "chapter", "begins", "here"]),
            ("The 2nd book was open.", vec!["The", "2nd", "book", "was", "open"]),
            ("This is the 21st time.", vec!["This", "is", "the", "21st", "time"]),
        ] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            assert!(spoken.provenance_complete, "{text}");
            let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.).unwrap();
            let mapped = model.synthesize_sentence(text, &spoken, 1.).unwrap();
            assert_eq!(mapped.pcm, direct.pcm, "{text}");
            assert!(!mapped.incomplete, "{text}");
            let words = mapped.words.unwrap();
            let mut source: Vec<_> = words.iter().map(|w| &text[w.source_bytes.clone()]).collect();
            source.dedup();
            assert_eq!(source, expected, "{text}");
            assert!(words.iter().all(|w| w.samples.start < w.samples.end && w.samples.end <= mapped.pcm.len()));
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_model_linking_hour_preserves_audio_and_source_ranges() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = crate::leokani::Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, expected) in [
            ("The 11th hour arrived.", vec!["The", "11th", "hour", "arrived"]),
            ("An hour ago.", vec!["An", "hour", "ago"]),
            ("The hour is late.", vec!["The", "hour", "is", "late"]),
        ] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            assert!(spoken.provenance_complete, "{text}");
            let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.).unwrap();
            let mapped = model.synthesize_sentence(text, &spoken, 1.).unwrap();
            assert_eq!(mapped.pcm, direct.pcm, "{text}");
            assert!(!mapped.incomplete, "{text}");
            let words = mapped.words.unwrap();
            let mut source: Vec<_> = words.iter().map(|w| &text[w.source_bytes.clone()]).collect();
            source.dedup();
            assert_eq!(source, expected, "{text}");
            assert!(words.iter().all(|w| w.samples.start < w.samples.end && w.samples.end <= mapped.pcm.len()));
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_model_percentages_preserve_audio_and_full_source_ranges() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = crate::leokani::Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, expected) in [
            ("The rate is 2.5%.", vec!["The", "rate", "is", "2.5%"]),
            ("It was 2.5%, then fell.", vec!["It", "was", "2.5%", "then", "fell"]),
            ("The fee is 1,000%.", vec!["The", "fee", "is", "1,000%"]),
        ] {
            let phonemized = espeak.phonemize_with_provenance(text).unwrap();
            assert!(phonemized.provenance_complete, "{text}");
            let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.).unwrap();
            let mapped = model.synthesize_sentence(text, &phonemized, 1.).unwrap();
            assert_eq!(mapped.pcm, direct.pcm, "{text}");
            assert!(!mapped.incomplete, "{text}");
            let words = mapped.words.unwrap();
            assert_eq!(words.iter().map(|w| &text[w.source_bytes.clone()]).collect::<Vec<_>>(), expected, "{text}");
            assert!(words.iter().all(|w| w.samples.start < w.samples.end && w.samples.end <= mapped.pcm.len()));
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_model_currency_preserves_audio_and_full_source_ranges() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = crate::leokani::Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, expected) in [
            ("He has $1,000.", vec!["He", "has", "$1,000"]),
            ("It cost €5.", vec!["It", "cost", "€5"]),
            ("She paid £5 for the ticket.", vec!["She", "paid", "£5", "for", "the", "ticket"]),
            ("He paid £12.50.", vec!["He", "paid", "£12.50"]),
            ("They paid $1,000, then left.", vec!["They", "paid", "$1,000", "then", "left"]),
        ] {
            let phonemized = espeak.phonemize_with_provenance(text).unwrap();
            assert!(phonemized.provenance_complete, "{text}");
            let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.).unwrap();
            let mapped = model.synthesize_sentence(text, &phonemized, 1.).unwrap();
            assert_eq!(mapped.pcm, direct.pcm, "{text}");
            assert!(!mapped.incomplete, "{text}");
            let words = mapped.words.unwrap();
            assert_eq!(words.iter().map(|w| &text[w.source_bytes.clone()]).collect::<Vec<_>>(), expected, "{text}");
            assert!(words.iter().all(|w| w.samples.start < w.samples.end && w.samples.end <= mapped.pcm.len()));
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_G2P_DIR and ONNX Runtime"]
    fn fresh_context_frontend_reproduces_reused_frontend_cache_inputs() {
        let library = std::env::var("ESPEAK_TEST_LIBRARY").unwrap();
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let g2p = std::env::var("READER_G2P_DIR").unwrap();
        let first = Espeak::load(&library, Some(Path::new(&data))).unwrap();
        let mut reused = crate::g2p_context::ContextG2p::load(&g2p).unwrap();
        let second = Espeak::load(&library, Some(Path::new(&data))).unwrap();
        let mut fresh = crate::g2p_context::ContextG2p::load(&g2p).unwrap();
        for text in ["The lighthouse shines brightly.", "She has a dog.", "It has 2.5 meters.",
                     "There are 2:1.", "The café is open.", "He whispered ‘hello’.",
                     "He has $1,000.", "It cost €5.", "The rate is 2.5%." ] {
            let expected = phonemize_prefer_context(Some(&mut reused), &first, text).unwrap();
            let actual = phonemize_prefer_context(Some(&mut fresh), &second, text).unwrap();
            assert_eq!(actual.phonemes, expected.phonemes, "{text}");
            assert_eq!(actual.provenance, expected.provenance, "{text}");
            assert_eq!(actual.provenance_complete, expected.provenance_complete, "{text}");
        }
    }
    #[test]
    fn preserves_clause_punctuation_and_decimal_points() {
        assert_eq!(
            clause_pieces("Dr. Smith paid 12.50, really!"),
            vec![
                ("Dr. Smith paid 12.50", false),
                (",", true),
                (" really", false),
                ("!", true)
            ]
        );
    }
    #[test]
    fn keeps_numeric_colons_in_the_espeak_clause_but_splits_prose_colons() {
        assert_eq!(clause_pieces("Ratio 2:1, meet at 10:30; note: done."), vec![
            ("Ratio 2:1", false), (",", true), (" meet at 10:30", false),
            (";", true), (" note", false), (":", true), (" done", false), (".", true),
        ]);
        assert_eq!(clause_pieces("At 2: 1."), vec![("At 2", false), (":", true), (" 1", false), (".", true)]);
        for (text, expected) in [("ratio 2:1", "2:1"), ("meet at 10:30", "10:30"), ("at 5:05", "5:05"), ("cafe\u{301} ‘2:1’", "2:1")] {
            let ranges = source_word_ranges(text).unwrap();
            assert!(ranges.iter().any(|range| &text[range.clone()] == expected));
            let boundaries: Vec<_> = text.grapheme_indices(true).map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
            for range in ranges { assert!(boundaries.contains(&range.start) && boundaries.contains(&range.end)); }
        }
        for text in ["ratio 1:2:3", "ratio 123:4", "at 1:234", "at 10:30.5", "at $10:30", "at 10:30pm", "ratio 2:1%", "at -10:30", "ratio 1,000:1"] {
            assert!(source_word_ranges(text).is_none(), "{text}");
        }
    }
    #[test]
    fn preserves_embedded_example_abbreviations_without_swallowing_sentence_punctuation() {
        assert_eq!(clause_pieces("Use e.g. apples; then i.e. oranges."), vec![
            ("Use e.g. apples", false), (";", true), (" then i.e. oranges", false), (".", true),
        ]);
        for text in ["An example e.g.", "End e.g. Next sentence.", "Not x.e.g. apples.", "Unicode é.g. apples."] {
            assert!(!embedded_example_abbreviation_period(text, text.find('.').unwrap()), "{text}");
        }
        let text = "(E.G. apples.)";
        assert!(embedded_example_abbreviation_period(text, text.find('.').unwrap()));
    }

    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and ESPEAK_TEST_DATA"]
    fn real_espeak_expands_embedded_example_abbreviations() {
        let library = std::env::var("ESPEAK_TEST_LIBRARY").unwrap();
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(library, Some(Path::new(&data))).unwrap();
        let direct = |text: &str| {
            let _guard = ESPEAK_LOCK.lock().unwrap();
            assert_eq!(unsafe { (espeak.set_voice)(c"en-us".as_ptr()) }, 0);
            let input = CString::new(text).unwrap();
            let mut cursor = input.as_ptr().cast::<c_void>();
            let mut parts = Vec::new();
            while !cursor.is_null() {
                let result = unsafe { (espeak.convert)(&mut cursor, 1, 0x82 | (b'^' as c_int) << 8) };
                if result.is_null() { break; }
                let clause = unsafe { CStr::from_ptr(result) }.to_str().unwrap().trim();
                if !clause.is_empty() { parts.push(to_kokoro(clause)); }
            }
            parts.join(" ")
        };
        for text in ["e.g. apples", "Use e.g. apples", "Use i.e. apples"] {
            assert_eq!(espeak.phonemize(text).unwrap(), direct(text), "{text}");
            assert!(!espeak.phonemize_with_provenance(text).unwrap().provenance_complete, "{text}");
        }
        let previous = format!("{} .{} .{}", direct("Use e"), direct("g"), direct(" apples"));
        assert_ne!(espeak.phonemize("Use e.g. apples").unwrap(), previous);
        assert!(espeak.phonemize("Use e.g. apples.").unwrap().ends_with('.'));
        let multi = "Use e.g. apples; The lighthouse shines.";
        let parsed = espeak.phonemize_with_provenance(multi).unwrap();
        assert!(!parsed.provenance_complete);
        let abbreviation_end = multi.find(';').unwrap();
        for mapped in parsed.provenance.as_deref().unwrap_or(&[]) {
            assert!(mapped.source_bytes.start > abbreviation_end, "uncertain abbreviation clause must not map");
        }
    }

    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_leokani_synthesizes_embedded_example_abbreviations() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = crate::leokani::Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for text in ["Use e.g. apples", "Use i.e. apples"] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            assert!(!spoken.provenance_complete, "{text}");
            let audio = model.synthesize_phonemes(&spoken.phonemes, 1.0).unwrap();
            assert!(!audio.pcm.is_empty() && audio.pcm.iter().all(|sample| sample.is_finite()), "{text}");
        }
    }

    #[test]
    fn keeps_grouped_numbers_in_context_without_joining_numeric_lists() {
        assert_eq!(clause_pieces("There are 1,000; then 12,345,678.50, and 1,2."), vec![
            ("There are 1,000", false), (";", true),
            (" then 12,345,678.50", false), (",", true),
            (" and 1", false), (",", true), ("2", false), (".", true),
        ]);
        assert_eq!(clause_pieces("Use 1,2345 and 1, 000."), vec![
            ("Use 1", false), (",", true), ("2345 and 1", false),
            (",", true), (" 000", false), (".", true),
        ]);
        for (text, number) in [("There are 1,000", "1,000"), ("It is 12,345,678.50", "12,345,678.50")] {
            let ranges = source_word_ranges(text).unwrap();
            assert!(ranges.iter().any(|range| &text[range.clone()] == number));
        }
        for text in ["There are 1,2", "There are 1,000,00", "There are 01,000",
            "There are 1,2345", "There are 1,000.12345",
            "There are 1,000,000,000,000"] {
            assert!(source_word_ranges(text).is_none(), "{text}");
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and ESPEAK_TEST_DATA"]
    fn real_espeak_receives_grouped_numbers_in_context() {
        let library = std::env::var("ESPEAK_TEST_LIBRARY").unwrap();
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(library, Some(Path::new(&data))).unwrap();
        let direct = |text: &str| {
            let _guard = ESPEAK_LOCK.lock().unwrap();
            assert_eq!(unsafe { (espeak.set_voice)(c"en-us".as_ptr()) }, 0);
            let input = CString::new(text).unwrap();
            let mut cursor = input.as_ptr().cast::<c_void>();
            let mut parts = Vec::new();
            while !cursor.is_null() {
                let result = unsafe { (espeak.convert)(&mut cursor, 1, 0x82 | (b'^' as c_int) << 8) };
                if result.is_null() { break; }
                let clause = unsafe { CStr::from_ptr(result) }.to_str().unwrap().trim();
                if !clause.is_empty() { parts.push(to_kokoro(clause)); }
            }
            parts.join(" ")
        };
        for text in ["There are 1,000", "The count is 1,000", "The count is 12,345,678", "It costs 2,000.50"] {
            assert_eq!(espeak.phonemize(text).unwrap(), direct(text), "{text}");
        }
        for (text, numbers) in [
            ("The count is 1,000", vec!["1,000"]),
            ("The count is 12,345,678", vec!["12,345,678"]),
            ("It costs 2,000.50", vec!["2,000.50"]),
            ("The count is 1,000, and total is 2,000.", vec!["1,000", "2,000"]),
            ("The count is 1,000; the café is open.", vec!["1,000"]),
        ] {
            let mapped = espeak.phonemize_with_provenance(text).unwrap();
            assert!(mapped.provenance_complete, "{text}");
            let mappings = mapped.provenance.as_ref().unwrap();
            let boundaries: Vec<_> = text.grapheme_indices(true).map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
            for word in mappings {
                assert!(boundaries.binary_search(&word.source_bytes.start).is_ok());
                assert!(boundaries.binary_search(&word.source_bytes.end).is_ok());
            }
            for number in numbers {
                let matches: Vec<_> = mappings.iter().filter(|word| &text[word.source_bytes.clone()] == number).collect();
                assert!(!matches.is_empty(), "{text}: {number}");
                let range = matches.first().unwrap().phoneme_bytes.start..matches.last().unwrap().phoneme_bytes.end;
                assert_eq!(&mapped.phonemes[range], espeak.phonemize(number).unwrap(), "{text}: {number}");
            }
        }
        // Contextual coarticulation must still fail closed if standalone word
        // phonemes do not reproduce the contextual phrase exactly.
        let contextual = espeak.phonemize_with_provenance("There are 1,000").unwrap();
        assert!(!contextual.provenance_complete);
        let whole = espeak.phonemize("The count is 1,000").unwrap();
        let old = format!("{},{}", espeak.phonemize("The count is 1").unwrap(), espeak.phonemize("000").unwrap());
        assert_ne!(whole, old, "pinned eSpeak must distinguish grouped output");
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_leokani_synthesizes_grouped_number_fallback() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = crate::leokani::Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, number) in [("The count is 1,000", "1,000"), ("The count is 12,345,678", "12,345,678"), ("It costs 2,000.50", "2,000.50")] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            assert!(spoken.provenance_complete, "{text}");
            let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
            assert!(!audio.pcm.is_empty(), "{text}");
            assert!(audio.pcm.iter().all(|sample| sample.is_finite()), "{text}");
            let timings = crate::leokani::map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
                audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
            let found: Vec<_> = timings.words.iter().filter(|word| &text[word.source_bytes.clone()] == number).collect();
            assert_eq!(found.len(), 1, "{text}: grouped expansion should merge to one displayed range");
            assert!(found[0].samples.start < found[0].samples.end && found[0].samples.end <= audio.pcm.len());
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and ESPEAK_TEST_DATA"]
    fn real_espeak_receives_numeric_colons_in_context() {
        let library = std::env::var("ESPEAK_TEST_LIBRARY").unwrap();
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(library, Some(Path::new(&data))).unwrap();
        let direct = |text: &str| {
            let _guard = ESPEAK_LOCK.lock().unwrap();
            assert_eq!(unsafe { (espeak.set_voice)(c"en-us".as_ptr()) }, 0);
            let input = CString::new(text).unwrap();
            let mut cursor = input.as_ptr().cast::<c_void>();
            let mut parts = Vec::new();
            while !cursor.is_null() {
                let result = unsafe { (espeak.convert)(&mut cursor, 1, 0x82 | (b'^' as c_int) << 8) };
                if result.is_null() { break; }
                let clause = unsafe { CStr::from_ptr(result) }.to_str().unwrap().trim();
                if !clause.is_empty() { parts.push(to_kokoro(clause)); }
            }
            parts.join(" ")
        };
        for (text, source) in [("the ratio is 2:1", "2:1"), ("meet at 10:30 today", "10:30")] {
            assert_eq!(espeak.phonemize(text).unwrap(), direct(text), "{text}");
            let mapped = espeak.phonemize_with_provenance(text).unwrap();
            assert_eq!(mapped.phonemes, direct(text), "{text}");
            assert!(mapped.provenance_complete, "{text}");
            let mapping = mapped.provenance.unwrap();
            assert!(mapping.iter().filter(|word| &text[word.source_bytes.clone()] == source).count() >= 2);
            let boundaries: Vec<_> = text.grapheme_indices(true).map(|(i, _)| i).chain(std::iter::once(text.len())).collect();
            for word in mapping { assert!(boundaries.contains(&word.source_bytes.start) && boundaries.contains(&word.source_bytes.end)); }
        }
        let ratio = espeak.phonemize("the ratio is 2:1").unwrap();
        let previously_split = format!("{}:{}", espeak.phonemize("the ratio is 2").unwrap(), espeak.phonemize("1").unwrap());
        assert_ne!(ratio, previously_split, "pinned eSpeak must distinguish ratio output");
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_leokani_synthesizes_numeric_colon_fallback() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = crate::leokani::Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, source) in [("the ratio is 2:1", "2:1"), ("meet at 10:30 today", "10:30")] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            assert!(spoken.provenance_complete, "{text}");
            let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
            assert!(!audio.pcm.is_empty(), "{text}");
            assert!(audio.pcm.iter().all(|sample| sample.is_finite()), "{text}");
            let timings = crate::leokani::map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
                audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
            let found: Vec<_> = timings.words.iter().filter(|word| &text[word.source_bytes.clone()] == source).collect();
            assert_eq!(found.len(), 1, "{text}: expansion must merge into one displayed interval");
            assert!(found[0].samples.start < found[0].samples.end && found[0].samples.end <= audio.pcm.len());
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and ESPEAK_TEST_DATA"]
    fn numeric_colon_context_mismatch_remains_unmapped() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        for text in ["There are 2:1", "I am at 10:30"] {
            let result = espeak.phonemize_with_provenance(text).unwrap();
            assert!(!result.provenance_complete, "contextual differences must not be guessed: {text}");
            assert!(result.provenance.is_none(), "single unsupported clause must not map: {text}");
        }
        let text = "At 2:1, there are 1,000.";
        let result = espeak.phonemize_with_provenance(text).unwrap();
        assert!(!result.provenance_complete);
        let mapped = result.provenance.unwrap();
        assert!(mapped.iter().any(|word| &text[word.source_bytes.clone()] == "2:1"));
        assert!(!mapped.iter().any(|word| &text[word.source_bytes.clone()] == "1,000"));
    }
    #[test]
    fn converts_american_ipa_to_model_inventory() {
        assert_eq!(to_kokoro("həlˈo^ʊ ðˈɛɹ"), "həlˈO ðˈɛɹ");
        assert_eq!(to_kokoro("lˈa^ɪtha^ʊs"), "lˈIthWs");
    }
    #[test]
    fn candidate_source_words_preserve_combining_marks_and_reject_unsupported_numbers() {
        let text = "Dr. cafe\u{301}, okay.";
        let ranges = source_word_ranges(text).unwrap();
        assert_eq!(ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(), ["Dr.", "cafe\u{301}", "okay"]);
        assert!(source_word_ranges("hello 12345").is_none());
        let quoted = "‘O’Brien,’ said ‘hello.’";
        assert_eq!(source_word_ranges(quoted).unwrap().iter().map(|r| &quoted[r.clone()]).collect::<Vec<_>>(), ["O’Brien", "said", "hello"]);
        for apostrophe in ["'", "’", "‘", "ʼ"] {
            let text = format!("don{apostrophe}t");
            assert_eq!(source_word_ranges(&text).unwrap(), [0..text.len()]);
        }
    }
    #[test]
    fn only_simple_standalone_bounded_numbers_are_candidates() {
        let text = "Chapter 12.";
        assert_eq!(source_word_ranges(text).unwrap().iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(), ["Chapter", "12"]);
        let text = "Chapter 2024.";
        assert_eq!(source_word_ranges(text).unwrap().iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(), ["Chapter", "2024"]);
        let text = "It is 2.05 meters.";
        assert_eq!(source_word_ranges(text).unwrap().iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(), ["It", "is", "2.05", "meters"]);
        for text in ["1.2.3", "1.2345678", "1.2e3", "A12", "01", "01.5", "10000", "-1", "12—"] {
            assert!(source_word_ranges(text).is_none(), "{text}");
        }
    }
    #[test]
    fn ordinal_candidates_are_canonical_bounded_and_whole_words() {
        let text = "The 3rd, 11th, 21st, 42ND and 100th chapters.";
        let found = source_word_ranges(text).unwrap().into_iter().map(|range| &text[range]).collect::<Vec<_>>();
        assert_eq!(found, ["The", "3rd", "11th", "21st", "42ND", "and", "100th", "chapters"]);
        for text in ["0th", "01st", "11st", "12nd", "13rd", "21th", "1stx", "1.5th", "1,000th", "$1st", "10000th", "A1st", "1st2", "-3rd"] {
            assert!(source_word_ranges(text).is_none(), "{text}");
        }
    }
    #[test]
    fn numbers_in_quotes_parentheses_and_prose_colons_are_candidates() {
        for (text, expected) in [
            ("Chapter (42): ahead.", vec!["Chapter", "42", "ahead"]),
            ("He said ‘2.5’.", vec!["He", "said", "2.5"]),
            ("A [42] times.", vec!["A", "42", "times"]),
            ("42", vec!["42"]),
        ] {
            let found = source_word_ranges(text).unwrap().into_iter().map(|r| &text[r]).collect::<Vec<_>>();
            assert_eq!(found, expected, "{text}");
        }
        for text in ["(-42)", "A42", "[01]"] {
            assert!(source_word_ranges(text).is_none(), "{text}");
        }
    }
    #[test]
    fn partial_reconstruction_splits_only_at_bounded_grapheme_whitespace() {
        let text = "é\r\n  two\t👩‍💻 end";
        let cuts = partial_split_positions(text).unwrap();
        assert_eq!(cuts.iter().map(|&cut| &text[cut..]).collect::<Vec<_>>(), ["two\t👩‍💻 end", "👩‍💻 end", "end"]);
        assert!(partial_split_positions(&"x ".repeat(34)).is_none());
        assert!(partial_split_positions(&"é".repeat(257)).is_none());
        assert!(partial_split_positions("one").unwrap().is_empty());
    }

    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_model_partial_reconstruction_preserves_audio_and_fails_closed() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = crate::leokani::Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, expected) in [
            ("The temperature fell to −5°C.", vec!["The", "temperature", "fell"]),
            ("The path was /usr/local/bin.", vec!["The", "path", "was"]),
            ("A −5°C cold morning.", vec!["cold", "morning"]),
        ] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            assert!(!spoken.provenance_complete, "{text}");
            let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.).unwrap();
            let mapped = model.synthesize_sentence(text, &spoken, 1.).unwrap();
            assert_eq!(mapped.pcm, direct.pcm, "{text}");
            assert!(mapped.incomplete, "partial timing must retain its warning: {text}");
            let words = mapped.words.unwrap();
            assert_eq!(words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), expected, "{text}");
            assert!(words.iter().all(|word| word.samples.start < word.samples.end && word.samples.end <= mapped.pcm.len()));
            assert!(espeak.reconstructed_partial_mapping(text, &(spoken.phonemes.clone() + " tampered"), &mut HashMap::new()).is_none());
        }
        for text in ["The temperature fell to −5°C.".to_owned(), "Bad −5°C then good words.".to_owned(),
            "A −5°C cold morning.".to_owned(), "Word word −5°C word word.".to_owned(),
            "The path was /usr/local/bin.".to_owned(), format!("{}−5°C.", "word ".repeat(32)),
            format!("{}−5°C {}", "word ".repeat(16), "word ".repeat(16))] {
            let phonemes = espeak.phonemize(&text).unwrap();
            let optimized = espeak.reconstructed_partial_mapping_with_policy(&text, &phonemes, &mut HashMap::new(), true);
            let exhaustive = espeak.reconstructed_partial_mapping_with_policy(&text, &phonemes, &mut HashMap::new(), false);
            assert_eq!(optimized, exhaustive, "{text}");
        }
        let both = "Bad −5°C then good words.";
        let spoken = espeak.phonemize_with_provenance(both).unwrap();
        assert!(!spoken.provenance_complete);
        let ranges = spoken.provenance.unwrap();
        assert_eq!(ranges.iter().map(|word| &both[word.source_bytes.clone()]).collect::<Vec<_>>(),
            ["Bad", "then", "good", "words"]);
        assert!(ranges.windows(2).all(|pair| pair[0].source_bytes.end <= pair[1].source_bytes.start
            && pair[0].phoneme_bytes.end <= pair[1].phoneme_bytes.start));
        let long = format!("{}−5°C {}", "word ".repeat(16), "word ".repeat(16));
        let spoken = espeak.phonemize_with_provenance(&long).unwrap();
        assert!(!spoken.provenance_complete);
        let output = model.synthesize_sentence(&long, &spoken, 1.).unwrap();
        assert!(output.incomplete);
        let words = output.words.unwrap();
        assert_eq!(words.len(), 32);
        assert!(words.iter().all(|word| &long[word.source_bytes.clone()] == "word"
            && word.samples.start < word.samples.end && word.samples.end <= output.pcm.len()));
        assert!(words.windows(2).all(|pair| pair[0].samples.end <= pair[1].samples.start));
    }

    #[test]
    fn bounded_page_ranges_keep_both_endpoints_and_reject_mixed_expressions() {
        for (text, expected) in [
            ("Pages 101–103.", vec!["Pages", "101–103"]),
            ("Read (1-5).", vec!["Read", "1-5"]),
            ("Years 2020–2022.", vec!["Years", "2020–2022"]),
        ] {
            let ranges = source_word_ranges(text).unwrap();
            assert_eq!(ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(), expected);
        }
        for text in ["-1–2", "1–", "1–02", "01–2", "1–2–3", "1-2-3", "1–2%", "$1–2", "1.5–2.5", "1–2abc", "1–10000", "1–2:3"] {
            assert!(source_word_ranges(text).is_none(), "{text}");
        }
    }

    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_model_numeric_ranges_preserve_audio_and_source_ranges() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = crate::leokani::Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, expected) in [
            ("She read pages 101–103 aloud.", vec!["She", "read", "pages", "101–103", "aloud"]),
            ("He read pages 1–5.", vec!["He", "read", "pages", "1–5"]),
            ("She read pages 1-5 aloud.", vec!["She", "read", "pages", "1-5", "aloud"]),
        ] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            assert!(spoken.provenance_complete, "{text}");
            let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.).unwrap();
            let mapped = model.synthesize_sentence(text, &spoken, 1.).unwrap();
            assert_eq!(mapped.pcm, direct.pcm, "{text}");
            assert!(!mapped.incomplete, "{text}");
            let words = mapped.words.unwrap();
            assert_eq!(words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), expected, "{text}");
            assert!(words.iter().all(|word| word.samples.start < word.samples.end && word.samples.end <= mapped.pcm.len()));
        }
        let valid = espeak.phonemize("He read pages 1–5.").unwrap();
        let changed = valid.replacen("fˈIv", "bˈad", 1);
        assert_ne!(valid, changed);
        assert!(espeak.exact_word_mapping("He read pages 1–5.", &changed, &mut HashMap::new()).is_none());
    }

    #[test]
    fn currency_candidates_retain_the_symbol_and_reject_ambiguous_forms() {
        for (text, expected) in [
            ("He has $1,000.", vec!["He", "has", "$1,000"]),
            ("It cost €5.", vec!["It", "cost", "€5"]),
            ("She paid £5.", vec!["She", "paid", "£5"]),
            ("It cost ($42.50).", vec!["It", "cost", "$42.50"]),
        ] {
            let ranges = source_word_ranges(text).unwrap();
            assert_eq!(ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(), expected);
        }
        for text in ["-$2", "$-2", "$$2", "$2%", "$2:1", "$01", "$1,23", "$2usd", "x$2", "$", "€ 2", "-£2", "£-2", "£2%", "£01", "£2usd", "x£2", "£ 2"] {
            assert!(source_word_ranges(text).is_none(), "{text}");
        }
    }
    #[test]
    fn bounded_percentages_keep_the_complete_displayed_source() {
        for (text, expected) in [
            ("The rate is 2.5%.", vec!["The", "rate", "is", "2.5%"]),
            ("It rose (50%), then fell.", vec!["It", "rose", "50%", "then", "fell"]),
            ("The fee is 1,000%.", vec!["The", "fee", "is", "1,000%"]),
        ] {
            let ranges = source_word_ranges(text).unwrap();
            assert_eq!(ranges.iter().map(|range| &text[range.clone()]).collect::<Vec<_>>(), expected);
        }
        for text in ["%2", "2%%", "2%3", "2:1%", "-2%", "2.5%abc", "2.5%.3"] {
            assert!(source_word_ranges(text).is_none(), "{text}");
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_contextual_the_retains_word_mapping() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let text = "The ocean rolls gently.";
        let output = espeak.phonemize_with_provenance(text).unwrap();
        assert_eq!(output.phonemes, espeak.phonemize(text).unwrap());
        assert!(output.provenance_complete);
        assert_eq!(output.provenance.unwrap().iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(),
            ["The", "ocean", "rolls", "gently"]);
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and ESPEAK_TEST_DATA"]
    fn real_espeak_contextual_it_retains_exact_source_ranges() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        for (text, expected) in [
            ("It is 2.5 meters.", vec!["It", "is", "2.5", "2.5", "2.5", "meters"]),
            ("It arrived.", vec!["It", "arrived"]),
            ("It opens.", vec!["It", "opens"]),
        ] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            assert_eq!(spoken.phonemes, espeak.phonemize(text).unwrap());
            assert!(spoken.provenance_complete, "{text}");
            assert_eq!(spoken.provenance.unwrap().iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), expected, "{text}");
        }
        assert!(espeak.phonemize_with_provenance("There are 2:1.").unwrap().provenance.is_none());
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and ESPEAK_TEST_DATA"]
    fn real_espeak_reduced_indefinite_articles_map_without_changing_phonemes() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        for (text, expected) in [
            ("She has a dog.", vec!["She", "has", "a", "dog"]),
            ("It has an apple.", vec!["It", "has", "an", "apple"]),
            ("A cat ran.", vec!["A", "cat", "ran"]),
            ("He said A.", vec!["He", "said", "A"]),
        ] {
            let result = espeak.phonemize_with_provenance(text).unwrap();
            assert_eq!(result.phonemes, espeak.phonemize(text).unwrap());
            assert!(result.provenance_complete, "{text}");
            assert_eq!(result.provenance.unwrap().iter().map(|w| &text[w.source_bytes.clone()]).collect::<Vec<_>>(), expected, "{text}");
        }
        assert!(!espeak.phonemize_with_provenance("There are 2:1.").unwrap().provenance_complete);
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_model_reduced_indefinite_article_retains_pcm_and_word_ranges() {
        use crate::leokani::Leokani;
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, expected) in [("She has a dog.", vec!["She", "has", "a", "dog"]), ("It has an apple.", vec!["It", "has", "an", "apple"])] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.).unwrap();
            let mapped = model.synthesize_sentence(text, &spoken, 1.).unwrap();
            assert_eq!(mapped.pcm, direct.pcm);
            assert!(!mapped.incomplete, "{text}");
            let words=mapped.words.unwrap();
            assert_eq!(words.iter().map(|w| &text[w.source_bytes.clone()]).collect::<Vec<_>>(), expected);
            assert!(words.iter().all(|w| w.samples.start < w.samples.end && w.samples.end <= mapped.pcm.len()));
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and ESPEAK_TEST_DATA"]
    fn real_espeak_contextual_has_retains_exact_source_ranges() {
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        for (text, expected) in [
            ("It has 2.5 meters.", vec!["It", "has", "2.5", "2.5", "2.5", "meters"]),
            ("He has gone.", vec!["He", "has", "gone"]),
            ("It has.", vec!["It", "has"]),
        ] {
            let output = espeak.phonemize_with_provenance(text).unwrap();
            assert_eq!(output.phonemes, espeak.phonemize(text).unwrap());
            assert!(output.provenance_complete, "{text}");
            assert_eq!(output.provenance.unwrap().iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), expected, "{text}");
        }
        assert!(!espeak.phonemize_with_provenance("There are 2:1.").unwrap().provenance_complete);
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_contextual_has_without_changing_audio() {
        use crate::leokani::Leokani;
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "It has 2.5 meters.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.).unwrap();
        let mapped = model.synthesize_sentence(text, &spoken, 1.).unwrap();
        assert_eq!(mapped.pcm, direct.pcm);
        assert!(!mapped.incomplete);
        let words = mapped.words.unwrap();
        assert_eq!(words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["It", "has", "2.5", "meters"]);
        assert!(words.iter().all(|word| word.samples.start < word.samples.end && word.samples.end <= mapped.pcm.len()));
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_contextual_it_without_changing_audio() {
        use crate::leokani::{Leokani, map_words_partial};
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "It is 2.5 meters.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
        let original = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.).unwrap();
        assert_eq!(audio.pcm, original.pcm);
        let mapped = map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
            audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
        assert_eq!(mapped.omitted_source_ranges, 0);
        assert_eq!(mapped.words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["It", "is", "2.5", "meters"]);
        assert!(mapped.words.iter().all(|word| word.samples.start < word.samples.end && word.samples.end <= audio.pcm.len()));
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY, ESPEAK_TEST_DATA, READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_unmapped_sentence_preserves_audio_without_inventing_words() {
        use crate::leokani::Leokani;
        let data = std::env::var("ESPEAK_TEST_DATA").unwrap();
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), Some(Path::new(&data))).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "There are 2:1.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        assert!(!spoken.provenance_complete && spoken.provenance.is_none());
        let direct = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
        let mapped = model.synthesize_sentence(text, &spoken, 1.).unwrap();
        assert_eq!(mapped.pcm, direct.pcm);
        assert!(mapped.incomplete && mapped.words.is_none() && !mapped.pcm.is_empty());
        let partial_text = "There are 2:1, the lighthouse shines.";
        let partial = espeak.phonemize_with_provenance(partial_text).unwrap();
        assert!(!partial.provenance_complete && partial.provenance.is_some());
        let original = model.synthesize_phonemes(&partial.phonemes, 1.).unwrap();
        let result = model.synthesize_sentence(partial_text, &partial, 1.).unwrap();
        assert_eq!(result.pcm, original.pcm);
        assert!(result.incomplete);
        assert_eq!(result.words.unwrap().iter().map(|word| &partial_text[word.source_bytes.clone()]).collect::<Vec<_>>(),
            ["the", "lighthouse", "shines"]);
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_parenthesized_number_keeps_provenance_when_exact() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        for (text, target) in [("Chapter (42): ahead.", "42"), ("Value ‘2.5’.", "2.5"), ("Value [42].", "42")] {
            let result = espeak.phonemize_with_provenance(text).unwrap();
            assert_eq!(result.phonemes, espeak.phonemize(text).unwrap());
            let mapping = result.provenance.expect("whole-utterance mapping must reconcile exactly");
            assert!(mapping.iter().filter(|w| &text[w.source_bytes.clone()] == target).count() >= 2);
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_enclosed_number_without_enclosing_marks() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, target) in [("Chapter (42): ahead.", "42"), ("Value ‘2.5’.", "2.5"), ("Value [42].", "42")] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
            let mapped = map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
                audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
            assert_eq!(mapped.omitted_source_ranges, 0, "{text}");
            assert_eq!(mapped.words.iter().filter(|word| &text[word.source_bytes.clone()] == target).count(), 1, "{text}");
            assert!(mapped.words.iter().all(|word| word.samples.start < word.samples.end && word.samples.end <= audio.pcm.len()));
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_preserves_exact_decimal_source_without_changing_speech() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let text = "Value 2.5 meters.";
        let output = espeak.phonemize_with_provenance(text).unwrap();
        assert_eq!(output.phonemes, espeak.phonemize(text).unwrap());
        let words = output.provenance.expect("exact decimal should retain provenance");
        let decimal: Vec<_> = words.iter().filter(|word| &text[word.source_bytes.clone()] == "2.5").collect();
        assert!(decimal.len() >= 2);
        // If another word's pronunciation changes in context, do not expose
        // an incomplete or guessed map even though the decimal itself matches.
        assert!(espeak.phonemize_with_provenance("There are 2:1.").unwrap().provenance.is_none());
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_keeps_exact_clauses_without_guessing_other_words() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let text = "There are 2:1, the lighthouse shines.";
        let output = espeak.phonemize_with_provenance(text).unwrap();
        assert_eq!(output.phonemes, espeak.phonemize(text).unwrap());
        assert!(!output.provenance_complete);
        let mapped = output.provenance.expect("the second independently verified clause maps");
        assert_eq!(mapped.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["the", "lighthouse", "shines"]);
        let mut tampered = output.phonemes.clone();
        tampered.push('x');
        assert!(espeak.exact_clause_mapping(text, &tampered, &mut HashMap::new()).is_none());
        let reverse = "The lighthouse shines, there are 2:1.";
        let reversed = espeak.phonemize_with_provenance(reverse).unwrap();
        assert!(!reversed.provenance_complete);
        assert_eq!(reversed.provenance.unwrap().iter().map(|word| &reverse[word.source_bytes.clone()]).collect::<Vec<_>>(), ["The", "lighthouse", "shines"]);
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_reuses_successful_words_without_changing_clause_mappings() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let text = "The lighthouse shines, there are 2:1, the lighthouse shines.";
        let phonemes = espeak.phonemize(text).unwrap();
        let mut cache = HashMap::new();
        assert!(espeak.exact_word_mapping(text, &phonemes, &mut cache).is_none());
        assert!(!cache.is_empty());
        let cached = espeak.exact_clause_mapping(text, &phonemes, &mut cache);
        let fresh = espeak.exact_clause_mapping(text, &phonemes, &mut HashMap::new());
        assert!(cached.is_some());
        assert_eq!(cached, fresh);
        let output = espeak.phonemize_with_provenance(text).unwrap();
        assert_eq!(output.phonemes, phonemes);
        assert_eq!(output.provenance, fresh);
        assert!(!output.provenance_complete);
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_keep_only_verified_clause_highlights() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "There are 2:1, the lighthouse shines.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        assert!(!spoken.provenance_complete);
        let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
        let mapped = map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
            audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
        assert_eq!(mapped.words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["the", "lighthouse", "shines"]);
        assert!(mapped.words.iter().all(|word| word.samples.start < word.samples.end && word.samples.end <= audio.pcm.len()));
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_decimal_as_one_source_range() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "Value 2.5 meters.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
        let mapped = map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
            audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
        assert_eq!(mapped.omitted_source_ranges, 0);
        assert_eq!(mapped.words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["Value", "2.5", "meters"]);
        assert!(mapped.words.iter().all(|word| word.samples.start < word.samples.end && word.samples.end <= audio.pcm.len()));
    }
    #[test]
    fn longer_plain_decimals_remain_bounded_and_do_not_widen_other_numbers() {
        for value in ["3.14159", "0.000001"] {
            let ranges = source_word_ranges(value).unwrap();
            assert_eq!(ranges.iter().map(|range| &value[range.clone()]).collect::<Vec<_>>(), [value]);
        }
        for value in ["3.1415926", "1,000.12345", "$1.12345", "2.12345%"] {
            assert!(source_word_ranges(value).is_none(), "{value}");
        }
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_longer_plain_decimals_without_changing_pcm() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, expected) in [
            ("The number was 3.14159, approximately.", vec!["The", "number", "was", "3.14159", "approximately"]),
            ("Version 3.14159 was released.", vec!["Version", "3.14159", "was", "released"]),
            ("It was 0.000001 today.", vec!["It", "was", "0.000001", "today"]),
        ] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            assert!(spoken.provenance_complete, "{text}");
            let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.05).unwrap();
            let result = model.synthesize_sentence(text, &spoken, 1.05).unwrap();
            assert_eq!(result.pcm, direct.pcm, "{text}");
            let mapped = map_words_partial(text, &spoken.phonemes, direct.pcm.len(),
                direct.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
            assert_eq!(mapped.omitted_source_ranges, 0, "{text}");
            assert_eq!(mapped.words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), expected, "{text}");
        }
    }
    #[test]
    fn compound_candidates_keep_internal_hyphens_and_exclude_surrounding_marks() {
        let text = "‘well-known,’ state-of-the-art.";
        let split = source_word_ranges(text).unwrap();
        assert_eq!(&text[split[0].clone()], "well");
        let grouped = source_word_ranges_with_compounds(text, true).unwrap();
        assert_eq!(grouped.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(), ["well-known", "state-of-the-art"]);
        assert!(source_word_ranges_with_compounds("-12", true).is_none());
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_preserves_complete_decomposed_source_grapheme() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let text = "cafe\u{301}.";
        let output = espeak.phonemize_with_provenance(text).unwrap();
        assert_eq!(output.phonemes, espeak.phonemize(text).unwrap());
        let words = output.provenance.expect("exact standalone match should retain provenance");
        assert_eq!(&text[words[0].source_bytes.clone()], "cafe\u{301}");
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_preserves_curly_apostrophe_source() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let text = "O’Brien.";
        let output = espeak.phonemize_with_provenance(text).unwrap();
        let words = output.provenance.expect("exact word should retain provenance");
        assert_eq!(&text[words[0].source_bytes.clone()], "O’Brien");
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_preserves_exact_simple_number_source() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let text = "Chapter 12.";
        let output = espeak.phonemize_with_provenance(text).unwrap();
        let words = output.provenance.expect("exact numeric token should retain provenance");
        assert_eq!(words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["Chapter", "12"]);
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_preserves_exact_multiword_number_source() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let text = "Chapter 42.";
        let output = espeak.phonemize_with_provenance(text).unwrap();
        let words = output.provenance.expect("exact numeric expansion should retain provenance");
        assert_eq!(&text[words[0].source_bytes.clone()], "Chapter");
        assert!(words[1..].iter().all(|word| &text[word.source_bytes.clone()] == "42"));
        assert!(words.len() >= 3);
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_preserves_exact_three_digit_number_source() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let text = "Chapter 100.";
        let output = espeak.phonemize_with_provenance(text).unwrap();
        let words = output.provenance.expect("exact numeric expansion should retain provenance");
        assert_eq!(&text[words[0].source_bytes.clone()], "Chapter");
        assert!(words[1..].iter().all(|word| &text[word.source_bytes.clone()] == "100"));
        assert!(words.len() >= 2);
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY"]
    fn real_espeak_preserves_exact_hyphenated_compound_source() {
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let text = "The well-known fact.";
        let output = espeak.phonemize_with_provenance(text).unwrap();
        assert_eq!(output.phonemes, espeak.phonemize(text).unwrap());
        let words = output.provenance.expect("exact compound should retain provenance");
        assert_eq!(words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["The", "well-known", "fact"]);
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_decomposed_word_to_full_source() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "cafe\u{301}.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
        let mapped = map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
            audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
        assert_eq!(mapped.omitted_source_ranges, 0);
        assert_eq!(&text[mapped.words[0].source_bytes.clone()], "cafe\u{301}");
        assert!(mapped.words[0].samples.end <= audio.pcm.len());
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_curly_apostrophe_word() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "O’Brien.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        assert_eq!(spoken.phonemes, espeak.phonemize(text).unwrap());
        let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
        let mapped = map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
            audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
        assert_eq!(mapped.omitted_source_ranges, 0);
        assert_eq!(&text[mapped.words[0].source_bytes.clone()], "O’Brien");
        assert!(mapped.words[0].samples.end <= audio.pcm.len());
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_exact_small_number() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "Chapter 12.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        assert_eq!(spoken.phonemes, espeak.phonemize(text).unwrap());
        let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
        let mapped = map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
            audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
        assert_eq!(mapped.omitted_source_ranges, 0);
        assert_eq!(mapped.words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["Chapter", "12"]);
        assert!(mapped.words.iter().all(|word| word.samples.end <= audio.pcm.len()));
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_merge_multiword_number_highlight() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "Chapter 42.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        assert_eq!(spoken.phonemes, espeak.phonemize(text).unwrap());
        let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
        let mapped = map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
            audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
        assert_eq!(mapped.omitted_source_ranges, 0);
        assert_eq!(mapped.words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["Chapter", "42"]);
        assert!(mapped.words.iter().all(|word| word.samples.end <= audio.pcm.len()));
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_three_digit_number() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "Chapter 100.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        assert_eq!(spoken.phonemes, espeak.phonemize(text).unwrap());
        let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
        let mapped = map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
            audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
        assert_eq!(mapped.omitted_source_ranges, 0);
        assert_eq!(mapped.words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["Chapter", "100"]);
        assert!(mapped.words.iter().all(|word| word.samples.end <= audio.pcm.len()));
    }
    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_hyphenated_compound() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        let text = "The well-known fact.";
        let spoken = espeak.phonemize_with_provenance(text).unwrap();
        let audio = model.synthesize_phonemes(&spoken.phonemes, 1.).unwrap();
        let mapped = map_words_partial(text, &spoken.phonemes, audio.pcm.len(),
            audio.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
        assert_eq!(mapped.omitted_source_ranges, 0);
        assert_eq!(mapped.words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), ["The", "well-known", "fact"]);
        assert!(mapped.words.iter().all(|word| word.samples.end <= audio.pcm.len()));
    }

    #[test]
    #[ignore = "requires ESPEAK_TEST_LIBRARY and READER_LEOKANI_DIR and ONNX Runtime"]
    fn real_espeak_and_model_map_fused_on_the_without_changing_audio() {
        use crate::leokani::{Leokani, map_words_partial};
        let espeak = Espeak::load(std::env::var("ESPEAK_TEST_LIBRARY").unwrap(), None).unwrap();
        let root = std::path::PathBuf::from(std::env::var("READER_LEOKANI_DIR").unwrap());
        let mut model = Leokani::load(root.join("leokani-aligned.onnx"), root.join("config.json")).unwrap();
        for (text, expected) in [
            ("On the table.", vec!["On", "the", "table"]),
            ("On the ocean.", vec!["On", "the", "ocean"]),
            ("For the ocean.", vec!["For", "the", "ocean"]),
            ("For the lighthouse.", vec!["For", "the", "lighthouse"]),
            ("The cat sat on the mat.", vec!["The", "cat", "sat", "on", "the", "mat"]),
            ("The old house—empty for years—stood on the hill.", vec!["The", "old", "house", "empty", "for", "years", "stood", "on", "the", "hill"]),
        ] {
            let spoken = espeak.phonemize_with_provenance(text).unwrap();
            assert!(spoken.provenance_complete, "{text}");
            assert_eq!(spoken.phonemes, espeak.phonemize(text).unwrap(), "{text}");
            let direct = model.synthesize_phonemes(&espeak.phonemize(text).unwrap(), 1.05).unwrap();
            let mapped_audio = model.synthesize_sentence(text, &spoken, 1.05).unwrap();
            assert_eq!(mapped_audio.pcm, direct.pcm, "{text}");
            let mapped = map_words_partial(text, &spoken.phonemes, direct.pcm.len(),
                direct.token_timings.as_ref().unwrap(), spoken.provenance.as_ref().unwrap()).unwrap();
            assert_eq!(mapped.omitted_source_ranges, 0, "{text}");
            assert_eq!(mapped.words.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(), expected, "{text}");
            assert!(mapped.words.iter().all(|word| word.samples.end <= direct.pcm.len()), "{text}");
        }
        let valid = espeak.phonemize("On the table.").unwrap();
        let tampered = valid.replacen("ɔnðə", "ɔnðɛ", 1);
        assert_ne!(tampered, valid);
        assert!(espeak.exact_word_mapping("On the table.", &tampered, &mut HashMap::new()).is_none());
        let valid = espeak.phonemize("For the ocean.").unwrap();
        let tampered = valid.replacen("fəɹðɪ", "fəɹðɛ", 1);
        assert_ne!(tampered, valid);
        assert!(espeak.exact_word_mapping("For the ocean.", &tampered, &mut HashMap::new()).is_none());
    }
}
