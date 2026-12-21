//! Conservative source provenance for Phonon's own English normalization.
use ptts::preprocess::{Lang, Normalize};
use std::ops::Range;
use unicode_categories::UnicodeCategories;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpokenWord {
    pub spoken: String,
    pub source: Range<usize>,
}

/// Run Phonon's normalizer over both the whole phrase and each whitespace
/// fragment. Return provenance only if fragment outputs exactly reproduce the
/// complete normalized word sequence. This fails closed for context-dependent
/// rewrites and unsupported characters; an error is never approximate timing.
/// Narrower lexical source ranges are used only when their independently
/// normalized words exactly match the whole fragment. Expansions that cannot
/// be split safely retain the same original source range for every spoken
/// word, rather than inventing boundaries within an abbreviation or number.
pub fn normalize_with_source_ranges(text: &str) -> Result<Vec<SpokenWord>, String> {
    let normalize = Normalize::for_lang(Lang::En);
    let whole = words(&normalize.apply(text))?;
    if whole.is_empty() {
        return Err("empty normalized transcript".into());
    }
    // Every ASCII byte is a grapheme boundary except the interior of CRLF.
    // Avoid an allocation for the common English case while preserving the
    // full Unicode check when combining characters or CRLF are present.
    let graphemes = if text.is_ascii() && !text.contains("\r\n") {
        None
    } else {
        let mut offsets: Vec<_> = text.grapheme_indices(true).map(|(offset, _)| offset).collect();
        offsets.push(text.len());
        Some(offsets)
    };
    let boundary = |offset| graphemes.as_ref().is_none_or(|offsets| offsets.binary_search(&offset).is_ok());
    let mut fragments = Vec::new();
    let mut ranges = Vec::new();
    let mut in_word = None;
    for (position, ch) in text
        .char_indices()
        .chain(std::iter::once((text.len(), ' ')))
    {
        if ch.is_whitespace() {
            if let Some(start) = in_word.take() {
                ranges.push(start..position);
            }
        } else if in_word.is_none() {
            in_word = Some(position);
        }
    }
    let mut i = 0;
    while i < ranges.len() {
        // Phonon expands this two-token rank only in context. Preserve the
        // individual displayed words, but accept them only when the actual
        // frontend produces exactly this pair and the complete phrase still
        // passes the equality check below.
        if i + 1 < ranges.len() && &text[ranges[i].clone()] == "Lt" {
            let second = &text[ranges[i + 1].clone()];
            if second.starts_with("Col") && second[3..].chars().all(|c| "!?.:,;…".contains(c)) {
                let phrase = &text[ranges[i].start..ranges[i + 1].end];
                if words(&normalize.apply(phrase)).is_ok_and(|w| w == ["lieutenant", "colonel"]) {
                    fragments.push(SpokenWord { spoken: "lieutenant".into(), source: ranges[i].clone() });
                    fragments.push(SpokenWord { spoken: "colonel".into(), source: ranges[i + 1].start..ranges[i + 1].start + 3 });
                    i += 2;
                    continue;
                }
            }
        }
        // The normalizer can spell a code after "ending/ends/ended in".
        // Use its actual contextual output; never infer how a code is spoken.
        // All words of the expansion retain the complete code source range.
        if i > 0 && i + 1 < ranges.len() && &text[ranges[i].clone()] == "in" {
            let previous = &text[ranges[i - 1].clone()];
            let code = &text[ranges[i + 1].clone()];
            if matches!(previous.to_ascii_lowercase().as_str(), "ending" | "ends" | "ended")
                && code.starts_with('-')
                && fragments.last().is_some_and(|w: &SpokenWord| w.spoken == previous.to_ascii_lowercase())
            {
                let contextual = &text[ranges[i - 1].start..ranges[i + 1].end];
                if let Ok(spoken) = words(&normalize.apply(contextual)) {
                    if spoken.len() > 2 && spoken[0] == previous.to_ascii_lowercase() && spoken[1] == "in" {
                        fragments.push(SpokenWord { spoken: "in".into(), source: ranges[i].clone() });
                        fragments.extend(spoken.into_iter().skip(2).map(|spoken| SpokenWord {
                            spoken, source: ranges[i + 1].clone(),
                        }));
                        i += 2;
                        continue;
                    }
                }
            }
        }
        // Phonon's default normalizer spells multi-token digit runs in
        // context (e.g. "1 2 3" -> "one two three"), while each token on
        // its own remains a digit. Accept that rewrite only if normalizing
        // the exact run reproduces the candidate words exactly. The final
        // full-phrase equality check still detects cross-fragment rewrites.
        let mut j = i;
        let mut digits = Vec::new();
        let mut plus = None;
        while j < ranges.len() {
            let raw = &text[ranges[j].clone()];
            let stripped = raw.trim_end_matches([',', '.', '!', '?']);
            let body = if j == i && stripped.starts_with('+') {
                plus = Some(ranges[j].start..ranges[j].start + 1);
                &stripped[1..]
            } else {
                stripped
            };
            if body.is_empty() || !body.bytes().all(|byte| byte.is_ascii_digit()) {
                break;
            }
            let start = ranges[j].start + usize::from(j == i && plus.is_some());
            let end = start + body.len();
            digits.push((body, start..end));
            j += 1;
            if stripped.len() != raw.len() {
                break;
            }
        }
        if digits.len() >= 2 {
            const DIGITS: [&str; 10] = [
                "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
            ];
            let mut candidate = Vec::new();
            if let Some(source) = plus {
                candidate.push(SpokenWord {
                    spoken: "plus".into(),
                    source,
                });
            }
            candidate.extend(digits.iter().flat_map(|(body, source)| {
                body.bytes().map(|byte| SpokenWord {
                    spoken: DIGITS[(byte - b'0') as usize].into(),
                    source: source.clone(),
                })
            }));
            let run = &text[ranges[i].start..ranges[j - 1].end];
            if let Ok(normalized) = words(&normalize.apply(run)) {
                if candidate
                    .iter()
                    .map(|word| &word.spoken)
                    .eq(normalized.iter())
                {
                    fragments.extend(candidate);
                    i = j;
                    continue;
                }
            }
        }
        let start = ranges[i].start;
        let position = ranges[i].end;
        let fragment = &text[start..position];
        let normalized = words(&normalize.apply(fragment))?;
        // Preserve the complete fragment as a fallback for expansions
        // like abbreviations. Prefer narrower source ranges only when
        // independently normalizing the original lexical spans yields
        // precisely the same spoken words, in the same order.
        let mut precise = Vec::new();
        for range in lexical_spans(fragment) {
            let Ok(spoken_words) = words(&normalize.apply(&fragment[range.clone()])) else {
                precise.clear();
                break;
            };
            for spoken in spoken_words {
                precise.push(SpokenWord {
                    spoken,
                    source: start + range.start..start + range.end,
                });
            }
        }
        if precise.iter().all(|word| boundary(word.source.start) && boundary(word.source.end))
            && precise
            .iter()
            .map(|word| &word.spoken)
            .eq(normalized.iter())
        {
            fragments.extend(precise);
            i += 1;
            continue;
        }
        for spoken in normalized {
            fragments.push(SpokenWord {
                spoken,
                source: start..position,
            });
        }
        i += 1;
    }
    if fragments.iter().map(|item| &item.spoken).ne(whole.iter()) {
        return Err("context-dependent normalization cannot be mapped safely".into());
    }
    if fragments.iter().any(|word| !boundary(word.source.start) || !boundary(word.source.end)) {
        return Err("normalized source range splits a grapheme".into());
    }
    Ok(fragments)
}

/// Original grapheme-safe lexical ranges, including letters that Phonon's
/// normalizer maps to ASCII. A candidate is only used after its normalized
/// words match the whole fragment and both ends pass grapheme checks.
/// Source offsets remain byte indices even when punctuation is Unicode.
pub(crate) fn lexical_spans(text: &str) -> Vec<Range<usize>> {
    let mut result = Vec::new();
    let mut start = None;
    for (pos, grapheme) in text
        .grapheme_indices(true)
        .chain(std::iter::once((text.len(), " ")))
    {
        let apostrophe = grapheme.chars().count() == 1
            && grapheme.chars().next().is_some_and(is_apostrophe);
        if grapheme.chars().next().is_some_and(char::is_alphanumeric)
            || (apostrophe && start.is_some())
        {
            start.get_or_insert(pos);
        } else if let Some(begin) = start.take() {
            let end = text[begin..pos].trim_end_matches(is_apostrophe).len() + begin;
            if begin < end {
                result.push(begin..end);
            }
        }
    }
    result
}

fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201b}' | '\u{02bc}')
}

fn words(input: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for c in input.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_alphabetic() || (c == '\'' && !current.is_empty()) {
            current.push(c.to_ascii_lowercase());
        } else if !c.is_whitespace() && !c.is_mark() && !matches!(c, '!' | '"' | '\'' | '(' | ')' | ',' | '-' | '.' | ':' | ';' | '?') {
            // Only standard prose punctuation may delimit words. Phonon's
            // normalizer can retain symbols that reach the tokenizer (for
            // example currency and operators), but we do not know how the
            // model pronounces them. Dropping one could omit speech and shift
            // surrounding highlights. Normalizer expansions such as '+' to
            // "plus" still pass as words; unknown retained symbols fail closed.
            return Err(format!("normalizer returned unsupported character {c:?}"));
        } else if !current.is_empty() {
            while current.ends_with('\'') {
                current.pop();
            }
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
        }
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_ranges_never_split_combining_graphemes() {
        let text = "cafe\u{301} and tea";
        let words = normalize_with_source_ranges(text).unwrap();
        assert_eq!(words[0].spoken, "cafe");
        assert_eq!(&text[words[0].source.clone()], "cafe\u{301}");
        let boundaries: Vec<_> = text.grapheme_indices(true).map(|(index, _)| index)
            .chain(std::iter::once(text.len())).collect();
        assert!(words.iter().all(|word| boundaries.contains(&word.source.start) && boundaries.contains(&word.source.end)));
    }
    #[test]
    fn accented_words_exclude_surrounding_punctuation_without_splitting_graphemes() {
        let text = "“cafe\u{301},” cafe\u{301}.";
        let words = normalize_with_source_ranges(text).unwrap();
        assert_eq!(words.iter().map(|w| w.spoken.as_str()).collect::<Vec<_>>(), ["cafe", "cafe"]);
        assert_eq!(words.iter().map(|w| &text[w.source.clone()]).collect::<Vec<_>>(), ["cafe\u{301}", "cafe\u{301}"]);
    }
    #[test]
    fn source_ranges_survive_contractions_and_punctuation() {
        let out = normalize_with_source_ranges("Don't stop, friend!").unwrap();
        assert_eq!(
            out.iter().map(|w| w.spoken.as_str()).collect::<Vec<_>>(),
            vec!["don't", "stop", "friend"]
        );
        assert_eq!(&"Don't stop, friend!"[out[1].source.clone()], "stop");
        assert_eq!(&"Don't stop, friend!"[out[0].source.clone()], "Don't");
        assert_eq!(&"Don't stop, friend!"[out[2].source.clone()], "friend");
    }
    #[test]
    fn punctuation_and_compound_words_use_precise_utf8_source_ranges() {
        let text = "“Well-known,” she said.";
        let out = normalize_with_source_ranges(text).unwrap();
        assert_eq!(
            out.iter()
                .map(|word| word.spoken.as_str())
                .collect::<Vec<_>>(),
            ["well", "known", "she", "said"]
        );
        assert_eq!(
            out.iter()
                .map(|word| &text[word.source.clone()])
                .collect::<Vec<_>>(),
            ["Well", "known", "she", "said"]
        );
    }
    #[test]
    fn curly_apostrophes_keep_source_words_without_surrounding_quotes() {
        for text in ["“O’Brien,” she said.", "‘O’Brien,’ she said.", "OʼBrien she said."] {
            let out = normalize_with_source_ranges(text).unwrap();
            assert_eq!(out.iter().map(|word| word.spoken.as_str()).collect::<Vec<_>>(),
                ["o'brien", "she", "said"]);
            let original = &text[out[0].source.clone()];
            assert!(original.starts_with('O') && original.ends_with("Brien"));
            assert!(!original.contains(',') && !original.starts_with('“') && !original.starts_with('‘'));
        }
    }
    #[test]
    fn maps_contextual_rank_to_its_original_words() {
        let text = "Lt Col Vann returned.";
        let out = normalize_with_source_ranges(text).unwrap();
        assert_eq!(out.iter().map(|w| w.spoken.as_str()).collect::<Vec<_>>(),
            ["lieutenant", "colonel", "vann", "returned"]);
        assert_eq!(out.iter().map(|w| &text[w.source.clone()]).collect::<Vec<_>>(),
            ["Lt", "Col", "Vann", "returned"]);
        // The rank context expands Col; on its own it remains "col".
        let other = normalize_with_source_ranges("Col Smith returned.").unwrap();
        assert_eq!(other[0].spoken, "col");
    }
    #[test]
    fn maps_contextually_spelled_code_without_guessing_its_words() {
        let text = "The code ends in -A12, now.";
        let out = normalize_with_source_ranges(text).unwrap();
        let normalizer_words = words(&Normalize::for_lang(Lang::En).apply(text)).unwrap();
        assert_eq!(out.iter().map(|w| &w.spoken).collect::<Vec<_>>(),
            normalizer_words.iter().collect::<Vec<_>>());
        let code_words: Vec<_> = out.iter().filter(|w| &text[w.source.clone()] == "-A12,").collect();
        assert!(!code_words.is_empty());
        assert!(out.iter().any(|w| &text[w.source.clone()] == "in" && w.spoken == "in"));
        assert!(normalize_with_source_ranges("The code is -A12, now.").is_err());
    }
    #[test]
    fn refuses_retained_symbols_with_unverified_spoken_forms() {
        // These are retained in actual model input. The normalization code
        // identifies them as spoken symbols, but this mapper has no verified
        // pronunciation or timing for them; never silently drop them.
        for (text, symbol) in [("Salt & pepper.", '&'), ("Press # now.", '#'),
            ("A % B.", '%'), ("A&B.", '&'), ("A $ B.", '$'),
            ("A$B.", '$'), ("Cafe\u{301} $ here.", '$'),
            ("The price is $whatever today.", '$')] {
            assert!(Normalize::for_lang(Lang::En).apply(text).contains(symbol), "{text}");
            assert!(normalize_with_source_ranges(text).is_err(), "{text}");
        }
        // Ordinary punctuation and an actual frontend expansion still map.
        for (text, expected) in [
            ("Salt, and pepper!", vec![("Salt", "salt"), ("and", "and"), ("pepper", "pepper")]),
            ("A + B.", vec![("A", "a"), ("+", "plus"), ("B", "b")]),
            ("It costs five dollars.", vec![("It", "it"), ("costs", "costs"), ("five", "five"), ("dollars", "dollars")]),
        ] {
            let out = normalize_with_source_ranges(text).unwrap();
            assert_eq!(out.iter().map(|w| (&text[w.source.clone()], w.spoken.as_str())).collect::<Vec<_>>(), expected);
        }
        // Numeric currency is rewritten without '$', but the current frontend
        // leaves digits; the existing digit guard still declines alignment.
        for text in ["It costs $5.", "The amount is $0.01 now."] {
            let normalized = Normalize::for_lang(Lang::En).apply(text);
            assert!(!normalized.contains('$'), "{normalized}");
            assert!(normalize_with_source_ranges(text).unwrap_err().contains("unsupported character"));
        }
    }

    #[test]
    fn refuses_all_nonprose_retained_symbols_instead_of_silently_dropping_them() {
        let normalize = Normalize::for_lang(Lang::En);
        for symbol in ['€', '£', '¥', '©', '®', '™', '§', '<', '>', '\\', '^', '_', '|', '~'] {
            let text = format!("A {symbol} B.");
            assert!(normalize.apply(&text).contains(symbol), "normalizer changed {text}");
            assert!(normalize_with_source_ranges(&text).is_err(), "unexpected mapping: {text}");
        }
        // These common Unicode punctuation forms are rewritten by Phonon's
        // own normalizer, while supported expansions remain source-mapped.
        for text in ["‘Hello,’ she said—quietly…", "cafe\u{301} and tea.", "A + B.", "A × B.", "A ÷ B."] {
            assert!(normalize_with_source_ranges(text).is_ok(), "failed to map {text}");
        }
        // Directly exercise new characters beyond the curated symbol set:
        // an unseen retained symbol must be rejected without adding a case.
        assert!(words("alpha ☃ beta").is_err());
    }

    #[test]
    fn retained_slashes_are_not_dropped_from_the_alignment_transcript() {
        let normalizer = Normalize::for_lang(Lang::En);
        for text in ["Take mg/kg daily.", "The unit is km/h.", "Send c/o Mary."] {
            assert!(normalizer.apply(text).contains('/'), "{text}");
            assert!(normalize_with_source_ranges(text).is_err(), "{text}");
        }
        // The normalizer resolves ordinary slash-separated prose before it
        // reaches the model; both words remain accurately source-mapped.
        let text = "Choose and/or later.";
        assert!(!normalizer.apply(text).contains('/'));
        let out = normalize_with_source_ranges(text).unwrap();
        assert_eq!(out.iter().map(|w| (&text[w.source.clone()], w.spoken.as_str())).collect::<Vec<_>>(),
            [("Choose", "choose"), ("and", "and"), ("or", "or"), ("later", "later")]);
    }

    #[test]
    fn refuses_numbers_when_phonon_leaves_digits_unnormalized() {
        assert!(normalize_with_source_ranges("I have 12 cats.").is_err());
        assert!(normalize_with_source_ranges("Chapter 1.").is_err());
        assert!(normalize_with_source_ranges("Chapter 12.").is_err());
        assert!(normalize_with_source_ranges("It costs $12.50.").is_err());
        assert!(normalize_with_source_ranges("I have 12 34 cats.").is_err());
    }
    #[test]
    fn maps_contextual_digit_run_only_when_normalizer_spells_it() {
        let text = "The code is 1 2 3, please.";
        let out = normalize_with_source_ranges(text).unwrap();
        assert_eq!(
            out.iter()
                .map(|word| word.spoken.as_str())
                .collect::<Vec<_>>(),
            ["the", "code", "is", "one", "two", "three", "please"]
        );
        assert_eq!(
            out.iter()
                .map(|word| &text[word.source.clone()])
                .collect::<Vec<_>>(),
            ["The", "code", "is", "1", "2", "3", "please"]
        );
        let normalized = Normalize::for_lang(Lang::En).apply(text);
        assert_eq!(
            out.iter().map(|word| &word.spoken).collect::<Vec<_>>(),
            words(&normalized).unwrap().iter().collect::<Vec<_>>()
        );
    }
    #[test]
    fn already_spelled_numeric_group_excludes_punctuation_from_source() {
        let text = "“Code” 007, please.";
        let out = normalize_with_source_ranges(text).unwrap();
        assert_eq!(
            out.iter()
                .map(|word| word.spoken.as_str())
                .collect::<Vec<_>>(),
            ["code", "zero", "zero", "seven", "please"]
        );
        assert_eq!(
            out.iter()
                .map(|word| &text[word.source.clone()])
                .collect::<Vec<_>>(),
            ["Code", "007", "007", "007", "please"]
        );
    }
    #[test]
    fn leading_zero_digit_groups_are_mapped_per_source_token() {
        let text = "Code 01 23!";
        let out = normalize_with_source_ranges(text).unwrap();
        assert_eq!(
            out.iter()
                .map(|word| word.spoken.as_str())
                .collect::<Vec<_>>(),
            ["code", "zero", "one", "two", "three"]
        );
        assert_eq!(
            out.iter()
                .map(|word| &text[word.source.clone()])
                .collect::<Vec<_>>(),
            ["Code", "01", "01", "23", "23"]
        );
    }
    #[test]
    fn plus_phone_groups_preserve_the_source_for_each_spoken_group() {
        let text = "Ring +44 20 7946 0958.";
        let out = normalize_with_source_ranges(text).unwrap();
        assert_eq!(
            out.iter()
                .map(|word| word.spoken.as_str())
                .collect::<Vec<_>>(),
            [
                "ring", "plus", "four", "four", "two", "zero", "seven", "nine", "four", "six",
                "zero", "nine", "five", "eight"
            ]
        );
        assert_eq!(
            out.iter()
                .map(|word| &text[word.source.clone()])
                .collect::<Vec<_>>(),
            [
                "Ring", "+", "44", "44", "20", "20", "7946", "7946", "7946", "7946", "0958",
                "0958", "0958", "0958"
            ]
        );
    }
    #[test]
    fn rejects_unsupported_non_ascii_words() {
        assert!(normalize_with_source_ranges("mañana").is_err());
        assert!(normalize_with_source_ranges("café").is_err());
    }
}
