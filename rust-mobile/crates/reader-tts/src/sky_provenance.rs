//! Conservative source-to-phoneme mapping for experimental Sky timings.
//!
//! Only whole phrases with exactly one eSpeak group per displayed word are
//! admitted. Ambiguity or incomplete timing returns `None` for CTC fallback.
use crate::{
    leokani::{map_words_partial, TokenTiming, WordMapping, WordTiming},
    sky_transcript::{candidate_words, linking_r_allowed, phonetic_key, UnsupportedTranscript},
    sky_v3::SkyTokenTiming,
};
use std::{error::Error, ops::Range};

fn groups(phonemes: &str) -> Vec<Range<usize>> {
    let mut result = Vec::new();
    let mut start = None;
    for (index, ch) in phonemes.char_indices().chain(std::iter::once((phonemes.len(), ' '))) {
        if ch.is_whitespace() {
            if let Some(begin) = start.take() {
                let raw = &phonemes[begin..index];
                let punctuation = |c: char| matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '"' | '(' | ')' | '“' | '”' | '«' | '»' | '—' | '…');
                let left = raw.len() - raw.trim_start_matches(punctuation).len();
                let right = raw.trim_end_matches(punctuation).len();
                if left < right { result.push(begin + left..begin + right); }
            }
        } else if start.is_none() { start = Some(index); }
    }
    result
}

/// Check word-to-phoneme provenance before model inference. A caller can use
/// `None` to choose CTC immediately without synthesizing the sentence twice.
pub fn simple_provenance(
    text: &str, phonemes: &str,
    mut phonemize: impl FnMut(&str) -> Result<String, Box<dyn Error>>,
) -> Result<Option<Vec<WordMapping>>, Box<dyn Error>> {
    if phonemize(text)? != phonemes { return Ok(None); }
    let words = match candidate_words(text, &mut phonemize) {
        Ok(words) => words,
        Err(error) if error.is::<UnsupportedTranscript>() => return Ok(None),
        Err(error) => return Err(error),
    };
    let groups = groups(phonemes);
    if words.len() != groups.len() || words.is_empty()
        || words.windows(2).any(|pair| pair[0].source == pair[1].source) {
        return Ok(None);
    }
    let isolated = words.iter().map(|word| phonemize(&text[word.source.clone()]).map(|ipa| phonetic_key(&ipa)))
        .collect::<Result<Vec<_>, _>>()?;
    let mut mappings = Vec::with_capacity(words.len());
    for (index, (word, group)) in words.iter().zip(&groups).enumerate() {
        let original = &isolated[index];
        let actual = phonetic_key(&phonemes[group.clone()]);
        let article = (word.spoken == "a" && matches!(actual.as_str(), "ɐ" | "ə"))
            || (word.spoken == "the" && matches!(original.as_str(), "ðə" | "ðɪ" | "ði" | "ðiː")
                && matches!(actual.as_str(), "ðə" | "ðɪ" | "ði" | "ðiː"));
        let linking = words.get(index + 1).is_some_and(|next| {
            linking_r_allowed(&word.spoken, original, &isolated[index + 1],
                text[word.source.end..next.source.start].chars().all(char::is_whitespace))
                && actual == format!("{original}ɹ")
        });
        if original.is_empty() || (actual != *original && !article && !linking) { return Ok(None); }
        mappings.push(WordMapping { source_bytes: word.source.clone(), phoneme_bytes: group.clone() });
    }
    Ok(Some(mappings))
}

/// Returns all word timings only if the complete text and contextual eSpeak
/// output match and every source word maps to exactly one phoneme group.
/// Inference errors are propagated; unsupported or incomplete mappings use
/// `Ok(None)` so the caller can retain its existing alignment fallback.
pub fn simple_word_timings(
    text: &str, phonemes: &str, samples: usize, tokens: &[SkyTokenTiming],
    phonemize: impl FnMut(&str) -> Result<String, Box<dyn Error>>,
) -> Result<Option<Vec<WordTiming>>, Box<dyn Error>> {
    let Some(mappings) = simple_provenance(text, phonemes, phonemize)? else { return Ok(None); };
    let tokens = tokens.iter().map(|token| TokenTiming {
        phonemes: token.phonemes.clone(), samples: token.samples.clone(),
    }).collect::<Vec<_>>();
    let Ok(result) = map_words_partial(text, phonemes, samples, &tokens, &mappings) else { return Ok(None); };
    if result.omitted_source_ranges != 0 || result.words.len() != mappings.len() { return Ok(None); }
    Ok(Some(result.words))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(ipa: &str) -> Vec<SkyTokenTiming> {
        ipa.char_indices().enumerate().map(|(index, (start, ch))| SkyTokenTiming {
            phonemes: start..start + ch.len_utf8(), samples: index * 10..index * 10 + 10,
        }).collect()
    }

    fn frontend(text: &str) -> Result<String, Box<dyn Error>> {
        Ok(match text {
            "The hour is late." => "ðɪ ˈaʊɚɹ ɪz lˈeɪt.",
            "The" => "ðə", "hour" => "ˈaʊɚ", "is" => "ɪz", "late" => "lˈeɪt",
            "The cat slept." => "ðə kæt slɛpt.", "cat" => "kæt", "slept" => "slɛpt",
            _ => return Err("unexpected fixture".into()),
        }.into())
    }

    #[test]
    fn maps_verified_words_including_context_and_excludes_punctuation() {
        let text = "The hour is late.";
        let ipa = frontend(text).unwrap();
        let timings = simple_word_timings(text, &ipa, ipa.chars().count() * 10, &tokens(&ipa), frontend).unwrap().unwrap();
        assert_eq!(timings.iter().map(|word| &text[word.source_bytes.clone()]).collect::<Vec<_>>(),
            ["The", "hour", "is", "late"]);
        assert!(timings.windows(2).all(|pair| pair[0].samples.end < pair[1].samples.start));
        assert_eq!(timings.last().unwrap().samples.end, (ipa.chars().count() - 1) * 10);
    }

    #[test]
    fn rejects_changed_ipa_missing_tokens_and_context_mismatches() {
        let text = "The hour is late.";
        let ipa = frontend(text).unwrap();
        assert!(simple_word_timings(text, "different", 100, &[], frontend).unwrap().is_none());
        let mut broken = tokens(&ipa);
        broken.retain(|token| token.phonemes.start != 0);
        assert!(simple_word_timings(text, &ipa, ipa.chars().count() * 10, &broken, frontend).unwrap().is_none());
        assert!(simple_word_timings(text, &ipa, ipa.chars().count() * 10, &tokens(&ipa), |s| {
            if s == "hour" { Ok("unrelated".into()) } else { frontend(s) }
        }).unwrap().is_none());
        let mut zero = tokens(&ipa); zero[0].samples.end = zero[0].samples.start;
        assert!(simple_word_timings(text, &ipa, ipa.chars().count() * 10, &zero, frontend).unwrap().is_none());
    }

    #[test]
    fn rejects_ambiguous_extra_phoneme_groups() {
        let text = "The cat slept.";
        let ipa = "ðə kæt slɛpt.";
        assert!(simple_word_timings(text, ipa, ipa.chars().count() * 10, &tokens(ipa), |s| {
            if s == text { Ok(ipa.into()) } else if s == "cat" { Ok("kæt unrelated".into()) } else { frontend(s) }
        }).unwrap().is_none());
    }

    #[test]
    fn verified_multiword_number_keeps_the_ctc_fallback() {
        let text = "She counted 101 stars.";
        let ipa = "ʃi kaʊntɪd wʌn hʌndɹəd ænd wʌn stɑɹz";
        let frontend = |s: &str| -> Result<String, Box<dyn Error>> {
            Ok(match s {
                "She counted 101 stars." => ipa,
                "She" => "ʃi", "counted" => "kaʊntɪd", "stars" => "stɑɹz",
                "101" | "one hundred and one" => "wʌn hʌndɹəd ænd wʌn",
                _ => return Err("unexpected fixture".into()),
            }.into())
        };
        assert!(candidate_words(text, frontend).is_ok());
        assert!(simple_provenance(text, ipa, frontend).unwrap().is_none());
        assert!(simple_word_timings(text, ipa, ipa.chars().count() * 10, &tokens(ipa), frontend).unwrap().is_none());
    }
}
