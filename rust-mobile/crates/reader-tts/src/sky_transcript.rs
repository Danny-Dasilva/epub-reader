//! Conservative source ranges for forced alignment of Sky's eSpeak output.
use std::{error::Error, ops::Range};
use unicode_categories::UnicodeCategories;
use unicode_normalization_alignments::UnicodeNormalization;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpokenWord { pub spoken: String, pub source: Range<usize> }

/// The transcript cannot safely represent this text. This is distinct from
/// frontend or model failures, which may be transient and must not be cached.
#[derive(Debug)]
pub struct UnsupportedTranscript(&'static str);
impl std::fmt::Display for UnsupportedTranscript {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.0) }
}
impl Error for UnsupportedTranscript {}

pub(crate) fn phonetic_key(ipa: &str) -> String {
    ipa.chars().filter(|c| !c.is_whitespace() && !matches!(c,
        '.' | ',' | '!' | '?' | ';' | ':' | '"' | '(' | ')' | '[' | ']' | '{' | '}' | 'ˈ' | 'ˌ'
        | '“' | '”' | '«' | '»' | '—' | '…'))
        .collect()
}

pub(crate) fn linking_r_allowed(spoken: &str, isolated: &str, next: &str, separated: bool) -> bool {
    spoken == "hour" && (isolated.ends_with('ɹ') || isolated.ends_with('ɚ')) && separated
        && next.chars().next().is_some_and(|c| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u' | 'ɐ' | 'ə' | 'ɪ' | 'ʊ' | 'ɛ' | 'æ' | 'ɔ' | 'ɑ' | 'ʌ' | 'W' | 'I' | 'A'))
}

/// CTC accepts English letters and apostrophes. Canonically decomposed Latin
/// accents are candidates only; phonetic checks below decide whether their
/// ASCII spelling actually represents the pronunciation Sky generated.
fn ascii_candidate(word: &str) -> Option<String> {
    let mut result = String::new();
    for (c, _) in word.nfd() {
        if c.is_mark() { continue; }
        let c = if c == '’' { '\'' } else { c };
        if c.is_ascii_alphabetic() { result.push(c.to_ascii_lowercase()); }
        else if c == '\'' { result.push(c); }
        else { return None; }
    }
    (!result.is_empty()).then_some(result)
}

/// Single-word numeral spellings. Pronunciation checks still decide whether
/// they represent the audio in context.
fn single_word_number(digits: &str) -> Option<&'static str> {
    Some(match digits {
        "0" => "zero", "1" => "one", "2" => "two", "3" => "three", "4" => "four",
        "5" => "five", "6" => "six", "7" => "seven", "8" => "eight", "9" => "nine",
        "10" => "ten", "11" => "eleven", "12" => "twelve", "13" => "thirteen",
        "14" => "fourteen", "15" => "fifteen", "16" => "sixteen", "17" => "seventeen",
        "18" => "eighteen", "19" => "nineteen", "20" => "twenty", "30" => "thirty",
        "40" => "forty", "50" => "fifty", "60" => "sixty", "70" => "seventy",
        "80" => "eighty", "90" => "ninety", _ => return None,
    })
}

/// Candidate spellings for letter names. They are only used if the frontend
/// pronounces the complete candidate exactly like the displayed abbreviation.
fn letter_name(letter: u8) -> &'static str {
    match letter {
        b'A' => "ay", b'B' => "bee", b'C' => "see", b'D' => "dee", b'E' => "ee",
        b'F' => "ef", b'G' => "gee", b'H' => "aitch", b'I' => "eye", b'J' => "jay",
        b'K' => "kay", b'L' => "el", b'M' => "em", b'N' => "en", b'O' => "oh",
        b'P' => "pee", b'Q' => "cue", b'R' => "ar", b'S' => "ess", b'T' => "tee",
        b'U' => "you", b'V' => "vee", b'W' => "double you", b'X' => "ex", b'Y' => "why",
        b'Z' => "zee", _ => unreachable!("validated ASCII uppercase letter"),
    }
}

/// Up to two spoken words can map to the same displayed number. Larger or
/// ambiguous forms remain unsupported until their pronunciations are verified.
fn number_parts(digits: &str) -> Option<(&'static str, Option<&'static str>)> {
    if let Some(word) = single_word_number(digits) { return Some((word, None)); }
    let [tens, ones] = digits.as_bytes() else { return None; };
    let first = match tens {
        b'2' => "twenty", b'3' => "thirty", b'4' => "forty", b'5' => "fifty",
        b'6' => "sixty", b'7' => "seventy", b'8' => "eighty", b'9' => "ninety",
        _ => return None,
    };
    if !(b'1'..=b'9').contains(ones) { return None; }
    Some((first, Some(single_word_number(&digits[1..])?)))
}

/// Common cardinal readings for 100–999; the frontend must verify which,
/// if any, matches the actual generated pronunciation.
fn hundred_candidates(digits: &str) -> Option<Vec<Vec<&'static str>>> {
    let [hundreds, tens, ones] = digits.as_bytes() else { return None; };
    if !(b'1'..=b'9').contains(hundreds) || !tens.is_ascii_digit() || !ones.is_ascii_digit() { return None; }
    let first = single_word_number(&digits[..1])?;
    if &digits[1..] == "00" { return Some(vec![vec![first, "hundred"]]); }
    let remainder = if *tens == b'0' { &digits[2..] } else { &digits[1..] };
    let (part, second) = number_parts(remainder)?;
    let mut with_and = vec![first, "hundred", "and", part];
    let mut without_and = vec![first, "hundred", part];
    if let Some(second) = second { with_and.push(second); without_and.push(second); }
    Some(vec![with_and, without_and])
}

fn small_number_candidates(digits: &str) -> Option<Vec<Vec<&'static str>>> {
    if digits.len() == 3 { return hundred_candidates(digits); }
    let (first, second) = number_parts(digits)?;
    let mut parts = vec![first];
    if let Some(second) = second { parts.push(second); }
    Some(vec![parts])
}

/// Candidate cardinal + point + individual digits, checked against eSpeak
/// before use. Keep the fractional bound small and reject leading-zero
/// integer forms, version strings and other ambiguous number formats.
fn decimal_candidates(integer: &str, fraction: &str) -> Option<Vec<Vec<&'static str>>> {
    if integer.len() > 2 || (integer.len() > 1 && integer.starts_with('0'))
        || !(1..=3).contains(&fraction.len()) || !fraction.bytes().all(|c| c.is_ascii_digit()) { return None; }
    let mut candidates = small_number_candidates(integer)?;
    for candidate in &mut candidates {
        candidate.push("point");
        for digit in fraction.bytes() {
            candidate.push(single_word_number(match digit {
                b'0' => "0", b'1' => "1", b'2' => "2", b'3' => "3", b'4' => "4",
                b'5' => "5", b'6' => "6", b'7' => "7", b'8' => "8", b'9' => "9", _ => return None,
            })?);
        }
    }
    Some(candidates)
}

/// Read one comma-grouped integer up to 999,999. Each candidate still must
/// match the frontend's actual isolated and full-utterance pronunciation.
fn grouped_number_candidates(source: &str) -> Option<Vec<Vec<&'static str>>> {
    let (thousands, remainder) = source.split_once(',')?;
    if thousands.is_empty() || thousands.len() > 3 || thousands.starts_with('0')
        || remainder.len() != 3 || !remainder.bytes().all(|c| c.is_ascii_digit()) { return None; }
    let heads = small_number_candidates(thousands)?;
    let tail = remainder.trim_start_matches('0');
    let tails = if tail.is_empty() { vec![Vec::new()] } else { small_number_candidates(tail)? };
    let mut candidates = Vec::new();
    for head in heads {
        for tail in &tails {
            let mut base = head.clone();
            base.push("thousand");
            if !tail.is_empty() {
                let mut with_and = base.clone();
                with_and.push("and");
                with_and.extend(tail.iter().copied());
                candidates.push(with_and);
                base.extend(tail.iter().copied());
            }
            candidates.push(base);
        }
    }
    Some(candidates)
}

/// Reuse the cardinal candidates for ungrouped thousands. The actual
/// pronunciation can instead be a year or digit sequence, so callers must
/// still verify it against the frontend before admitting any candidate.
fn ungrouped_thousands_candidates(source: &str) -> Option<Vec<Vec<&'static str>>> {
    if !(4..=6).contains(&source.len()) || source.starts_with('0')
        || !source.bytes().all(|c| c.is_ascii_digit()) { return None; }
    let split = source.len() - 3;
    let mut candidates = grouped_number_candidates(&format!("{},{}", &source[..split], &source[split..]))?;
    // Some frontends read four-digit years as a two-digit number followed by
    // "hundred" and the remainder. These are candidates only: the isolated
    // and complete-utterance pronunciation checks still decide acceptance.
    if source.len() == 4 {
        let (first, second) = number_parts(&source[..2])?;
        let mut head = vec![first];
        if let Some(second) = second { head.push(second); }
        head.push("hundred");
        let remainder = source[2..].trim_start_matches('0');
        if remainder.is_empty() {
            candidates.push(head);
        } else if let Some((first, second)) = number_parts(remainder) {
            let mut with_and = head.clone();
            with_and.push("and");
            with_and.push(first);
            head.push(first);
            if let Some(second) = second { with_and.push(second); head.push(second); }
            candidates.push(with_and);
            candidates.push(head);
        }
    }
    Some(candidates)
}

/// Candidate English readings for ordinary 12-hour clock times. The frontend
/// checks below still decide whether the candidate matches the actual speech.
fn clock_candidates(hour: &str, minute: &str) -> Option<Vec<Vec<&'static str>>> {
    let hour_number: u8 = hour.parse().ok()?;
    if !(1..=12).contains(&hour_number) || hour.starts_with('0') || minute.len() != 2
        || !minute.bytes().all(|c| c.is_ascii_digit()) { return None; }
    let hour = single_word_number(hour)?;
    let minutes: u8 = minute.parse().ok()?;
    if minutes > 59 { return None; }
    let mut parts = vec![hour];
    if minutes == 0 {
        return Some(vec![vec![hour, "o'clock"], vec![hour, "zero", "zero"]]);
    }
    else if minutes < 10 {
        let digit = single_word_number(&minute[1..])?;
        return Some(vec![vec![hour, "oh", digit], vec![hour, "zero", digit]]);
    } else {
        let (first, second) = number_parts(minute)?;
        parts.push(first);
        if let Some(second) = second { parts.push(second); }
    }
    Some(vec![parts])
}

/// Admit simple English words when whole-utterance and isolated eSpeak
/// pronunciations agree after stress removal and a small article exception.
/// This rejects many context-dependent rewrites, but
/// does not prove that eSpeak spoke the spelling literally (e.g. an expansion
/// may occur identically in both contexts). Acoustic validation is still needed.
pub fn candidate_words(text: &str, mut phonemize: impl FnMut(&str) -> Result<String, Box<dyn Error>>)
    -> Result<Vec<SpokenWord>, Box<dyn Error>> {
    if text.is_empty() { return Err(UnsupportedTranscript("unsupported Sky transcript").into()); }
    let mut words = Vec::new();
    let mut pos = 0;
    while pos < text.len() {
        let ch = text[pos..].chars().next().ok_or("invalid source position")?;
        if ch.is_alphabetic() {
            let start = pos;
            while pos < text.len() {
                let c = text[pos..].chars().next().ok_or("invalid source position")?;
                if c.is_alphabetic() || c.is_mark() { pos += c.len_utf8(); continue; }
                if matches!(c, '\'' | '’') && text[pos + c.len_utf8()..].chars().next().is_some_and(char::is_alphabetic) {
                    pos += c.len_utf8(); continue;
                }
                if c == '-' && text[start..pos].chars().next_back().is_some_and(char::is_alphabetic)
                    && text[pos + 1..].chars().next().is_some_and(char::is_alphabetic) {
                    pos += 1; continue;
                }
                break;
            }
            let word = &text[start..pos];
            if word.contains('-') {
                // A chunk boundary could divide a compound before eSpeak sees
                // it. Admit only short utterances with ordinary word parts;
                // the isolated and whole-sentence checks below still have to
                // match the candidate pronunciation exactly.
                if text.encode_utf16().count() > 280 {
                    return Err(UnsupportedTranscript("Sky compound in long sentence").into());
                }
                let mut parts = Vec::new();
                for part in word.split('-') {
                    let letters: Vec<_> = part.chars().filter(|c| c.is_alphabetic()).collect();
                    if letters.is_empty() || (letters.len() > 1 && letters.iter().all(|c| c.is_uppercase())) {
                        return Err(UnsupportedTranscript("unsupported Sky compound").into());
                    }
                    let candidate = ascii_candidate(part).ok_or(UnsupportedTranscript("unsupported Sky compound"))?;
                    if candidate.len() == 1 && !matches!(candidate.as_str(), "a" | "i") {
                        return Err(UnsupportedTranscript("unsupported Sky compound").into());
                    }
                    parts.push(candidate);
                }
                words.extend(parts.into_iter().map(|spoken| SpokenWord { spoken, source: start..pos }));
                continue;
            }
            // Only expand titles followed by another word. The isolated and
            // full-utterance pronunciation checks below must still agree.
            let title = match word {
                "Dr" => Some(("doctor", None)), "Mr" => Some(("mister", None)),
                "Mrs" => Some(("misses", None)), "Ms" => Some(("em", Some("ess"))),
                _ => None,
            };
            let title = title.filter(|_| text[pos..].strip_prefix('.')
                .is_some_and(|rest| rest.starts_with(char::is_whitespace)
                    && rest.trim_start().chars().next().is_some_and(char::is_alphabetic)));
            if title.is_some() { pos += 1; }
            let spoken = if let Some((title, _)) = title { title.to_string() }
                else if word.is_ascii() { word.to_ascii_lowercase() }
                else { ascii_candidate(word).ok_or(UnsupportedTranscript("unsupported Sky word"))? };
            let mut letters = word.chars().filter(|c| c.is_alphabetic());
            let multiple_letters = letters.clone().count() > 1;
            let possible_acronym = (2..=8).contains(&word.len()) && word.bytes().all(|c| c.is_ascii_uppercase());
            if (spoken.len() == 1 && !matches!(spoken.as_str(), "a" | "i"))
                || matches!(spoken.as_str(), "mr" | "mrs" | "ms" | "dr" | "prof" | "st" | "vs")
                || (multiple_letters && letters.all(char::is_uppercase) && !possible_acronym) {
                return Err(UnsupportedTranscript("unsupported Sky word").into());
            }
            if possible_acronym {
                let expanded = word.bytes().map(letter_name).collect::<Vec<_>>().join(" ");
                let original_ipa = phonetic_key(&phonemize(word)?);
                if original_ipa.is_empty() { return Err("empty Sky word pronunciation".into()); }
                if phonetic_key(&phonemize(&expanded)?) == original_ipa {
                    words.extend(expanded.split_whitespace().map(|part| SpokenWord {
                        spoken: part.to_string(), source: start..pos,
                    }));
                    continue;
                }
                // eSpeak can pronounce JPEG as a letter followed by a word.
                // Keep both CTC words tied to the same displayed source, and
                // accept the expansion only when this frontend verifies it.
                if word == "JPEG" && phonetic_key(&phonemize("jay peg")?) == original_ipa {
                    words.extend(["jay", "peg"].into_iter().map(|part| SpokenWord {
                        spoken: part.to_string(), source: start..pos,
                    }));
                    continue;
                }
            }
            words.push(SpokenWord { spoken, source: start..pos });
            if let Some((_, Some(second))) = title {
                words.push(SpokenWord { spoken: second.to_string(), source: start..pos });
            }
        } else if ch.is_ascii_digit() {
            let start = pos;
            while pos < text.len() && text.as_bytes()[pos].is_ascii_digit() { pos += 1; }
            // Keep the entire displayed percentage as one highlight. Only
            // accept a reading that the same frontend actually produces;
            // long utterances may split the token before synthesis.
            let percentage = if text[pos..].starts_with('%') {
                Some((pos, small_number_candidates(&text[start..pos])))
            } else if text[pos..].starts_with('.') {
                let fraction_start = pos + 1;
                let mut end = fraction_start;
                while end < text.len() && text.as_bytes()[end].is_ascii_digit() { end += 1; }
                if end > fraction_start && text[end..].starts_with('%') {
                    Some((end, decimal_candidates(&text[start..pos], &text[fraction_start..end])))
                } else { None }
            } else { None };
            if let Some((digits_end, candidates)) = percentage {
                if text.encode_utf16().count() > 280 {
                    return Err(UnsupportedTranscript("Sky percentage in long sentence").into());
                }
                pos = digits_end + 1;
                let before = text[..start].chars().next_back();
                let after = text[pos..].chars().next();
                if before.is_some_and(|c| !c.is_whitespace() && !matches!(c, '(' | '"' | '“' | '«' | '—'))
                    || after.is_some_and(|c| !c.is_whitespace() && !matches!(c, '.' | ',' | '!' | '?' | ';' | ')' | '"' | '”' | '»' | '—' | '…')) {
                    return Err(UnsupportedTranscript("unsupported Sky percentage context").into());
                }
                let candidates = candidates.ok_or(UnsupportedTranscript("unsupported Sky percentage"))?;
                let original = phonetic_key(&phonemize(&text[start..pos])?);
                if original.is_empty() { return Err("empty Sky word pronunciation".into()); }
                let mut matched = None;
                for mut parts in candidates {
                    parts.push("percent");
                    if phonetic_key(&phonemize(&parts.join(" "))?) == original { matched = Some(parts); break; }
                }
                let parts = matched.ok_or(UnsupportedTranscript("Sky percentage pronunciation differs from transcript"))?;
                words.extend(parts.into_iter().map(|spoken| SpokenWord { spoken: spoken.to_string(), source: start..pos }));
                continue;
            }
            let grouped = if text[pos..].starts_with(',') {
                let group = pos + 1;
                if group + 3 <= text.len() && text.as_bytes()[group..group + 3].iter().all(u8::is_ascii_digit)
                    && !text.as_bytes().get(group + 3).is_some_and(u8::is_ascii_digit) {
                    pos = group + 3;
                    Some(grouped_number_candidates(&text[start..pos])
                        .ok_or(UnsupportedTranscript("unsupported Sky grouped number"))?)
                } else { None }
            } else { None };
            let integer_end = pos;
            let decimal = if grouped.is_none() && text[pos..].starts_with('.')
                && text[pos + 1..].starts_with(|c: char| c.is_ascii_digit()) {
                if text.encode_utf16().count() > 280 {
                    return Err(UnsupportedTranscript("Sky decimal in long sentence").into());
                }
                pos += 1;
                let fraction_start = pos;
                while pos < text.len() && text.as_bytes()[pos].is_ascii_digit() { pos += 1; }
                let candidates = decimal_candidates(&text[start..integer_end], &text[fraction_start..pos])
                    .ok_or(UnsupportedTranscript("unsupported Sky decimal"))?;
                let original = phonetic_key(&phonemize(&text[start..pos])?);
                if original.is_empty() { return Err("empty Sky word pronunciation".into()); }
                let mut matched = None;
                for parts in candidates {
                    if phonetic_key(&phonemize(&parts.join(" "))?) == original { matched = Some(parts); break; }
                }
                Some(matched.ok_or(UnsupportedTranscript("Sky decimal pronunciation differs from transcript"))?)
            } else { None };
            let hour_end = pos;
            let clock = if grouped.is_none() && decimal.is_none() && text[pos..].starts_with(':') {
                // The stream chunk limit can split a long sentence within a
                // numeric token; do not claim a whole-time transcript then.
                if text.encode_utf16().count() > 280 {
                    return Err(UnsupportedTranscript("Sky clock in long sentence").into());
                }
                pos += 1;
                let minute_start = pos;
                while pos < text.len() && text.as_bytes()[pos].is_ascii_digit() { pos += 1; }
                let candidates = clock_candidates(&text[start..hour_end], &text[minute_start..pos])
                    .ok_or(UnsupportedTranscript("unsupported Sky clock time"))?;
                let original = phonetic_key(&phonemize(&text[start..pos])?);
                if original.is_empty() { return Err("empty Sky word pronunciation".into()); }
                let mut matched = None;
                for parts in candidates {
                    if phonetic_key(&phonemize(&parts.join(" "))?) == original {
                        matched = Some(parts);
                        break;
                    }
                }
                Some(matched.ok_or(UnsupportedTranscript("Sky clock pronunciation differs from transcript"))?)
            } else { None };
            let before = text[..start].chars().next_back();
            let rest = &text[pos..];
            let after = rest.chars().next();
            if before.is_some_and(|c| !c.is_whitespace() && !matches!(c, '(' | '"' | '“' | '«' | '—'))
                || after.is_some_and(|c| !c.is_whitespace() && !matches!(c, '.' | ',' | '!' | '?' | ';' | ')' | '"' | '”' | '»' | '—' | '…'))
                || matches!(after, Some('.' | ',')) && rest[1..].starts_with(|c: char| c.is_ascii_digit()) {
                return Err(UnsupportedTranscript("unsupported Sky number context").into());
            }
            if let Some(candidates) = grouped {
                if text.encode_utf16().count() > 280 {
                    return Err(UnsupportedTranscript("Sky number in long sentence").into());
                }
                let original = phonetic_key(&phonemize(&text[start..pos])?);
                if original.is_empty() { return Err("empty Sky word pronunciation".into()); }
                let mut matched = None;
                for parts in candidates {
                    if phonetic_key(&phonemize(&parts.join(" "))?) == original { matched = Some(parts); break; }
                }
                let parts = matched.ok_or(UnsupportedTranscript("Sky grouped number pronunciation differs from transcript"))?;
                words.extend(parts.into_iter().map(|spoken| SpokenWord { spoken: spoken.to_string(), source: start..pos }));
            } else if let Some(parts) = decimal.or(clock) {
                words.extend(parts.into_iter().map(|spoken| SpokenWord { spoken: spoken.to_string(), source: start..pos }));
            } else if let Some(candidates) = hundred_candidates(&text[start..pos])
                .or_else(|| ungrouped_thousands_candidates(&text[start..pos])) {
                // Long sentences may be split by the synthesis frontend inside
                // a number; only map a verified, unsplit utterance.
                if text.encode_utf16().count() > 280 {
                    return Err(UnsupportedTranscript("Sky number in long sentence").into());
                }
                let original = phonetic_key(&phonemize(&text[start..pos])?);
                if original.is_empty() { return Err("empty Sky word pronunciation".into()); }
                let mut matched = None;
                for parts in candidates {
                    if phonetic_key(&phonemize(&parts.join(" "))?) == original {
                        matched = Some(parts);
                        break;
                    }
                }
                let parts = matched.ok_or(UnsupportedTranscript("Sky number pronunciation differs from transcript"))?;
                words.extend(parts.into_iter().map(|spoken| SpokenWord { spoken: spoken.to_string(), source: start..pos }));
            } else {
                let (first, second) = number_parts(&text[start..pos]).ok_or(UnsupportedTranscript("unsupported Sky number"))?;
                words.push(SpokenWord { spoken: first.to_string(), source: start..pos });
                if let Some(second) = second {
                    words.push(SpokenWord { spoken: second.to_string(), source: start..pos });
                }
            }
        } else if ch.is_whitespace() || matches!(ch, ',' | '!' | '?' | ';' | ':' | '"' | '(' | ')' | '“' | '”' | '«' | '»' | '—' | '…') {
            pos += ch.len_utf8();
        } else if ch == '.' && text[pos + 1..].chars().all(|c| c.is_whitespace() || matches!(c, '"' | ')' | '”' | '»')) {
            pos += 1;
        } else {
            return Err(UnsupportedTranscript("unsupported Sky transcript punctuation").into());
        }
    }
    if words.is_empty() { return Err(UnsupportedTranscript("empty Sky transcript").into()); }
    let whole = phonetic_key(&phonemize(text)?);
    if whole.is_empty() { return Err("empty Sky pronunciation".into()); }
    let mut positions = std::collections::BTreeSet::from([0usize]);
    let mut index = 0;
    while index < words.len() {
        let word = &words[index];
        let mut end = index + 1;
        while end < words.len() && words[end].source == word.source { end += 1; }
        let isolated = phonetic_key(&phonemize(&text[word.source.clone()])?);
        if isolated.is_empty() { return Err("empty Sky word pronunciation".into()); }
        let source = &text[word.source.clone()];
        let acronym = (2..=8).contains(&source.len()) && source.bytes().all(|c| c.is_ascii_uppercase());
        if acronym || source.contains('-') || matches!(source, "Dr." | "Mr." | "Mrs." | "Ms.") || source.bytes().all(|c| c.is_ascii_digit() || matches!(c, b':' | b',' | b'.' | b'%'))
            || source.chars().any(|c| !c.is_ascii() && c != '’') {
            let candidate_text = if end == index + 1 { word.spoken.clone() }
                else { words[index..end].iter().map(|w| w.spoken.as_str()).collect::<Vec<_>>().join(" ") };
            let candidate = phonetic_key(&phonemize(&candidate_text)?);
            if candidate != isolated { return Err(UnsupportedTranscript("Sky word pronunciation differs from transcript").into()); }
        }
        if acronym && end == index + 1 {
            // A CTC spelling such as "fbi" is not a reliable transcript of
            // separately spoken letter names. Check individual names so the
            // frontend cannot reduce an isolated A as an article in context.
            let mut spelled = String::new();
            let mut first_name = String::new();
            for letter in source.chars() {
                let name = phonetic_key(&phonemize(&letter.to_string())?);
                if name.is_empty() { return Err("empty Sky letter pronunciation".into()); }
                if first_name.is_empty() { first_name = name.clone(); }
                spelled.push_str(&name);
            }
            // Mixed forms such as "JPEG" can begin with a letter name and
            // then a word; their raw spelling is also unsuitable for CTC.
            if spelled == isolated || isolated.starts_with(&first_name) {
                return Err(UnsupportedTranscript("Sky acronym contains spoken letter names").into());
            }
        }
        // eSpeak changes article vowels in context. The complete utterance
        // must still match one of these known pronunciations and every other
        // word; do not substitute an article for an unexpected isolated sound.
        // Some eSpeak voices repeat the final rhotic in "hour is". Permit
        // only that exact additional sound before a vowel-initial next word,
        // with whitespace between source words; the full utterance and all
        // other word pronunciations must still match below.
        let linking_r = if word.spoken == "hour" && (isolated.ends_with('ɹ') || isolated.ends_with('ɚ'))
            && end < words.len() && text[word.source.end..words[end].source.start].chars().all(char::is_whitespace) {
            let next = phonetic_key(&phonemize(&text[words[end].source.clone()])?);
            linking_r_allowed(&word.spoken, &isolated, &next, true)
                .then(|| format!("{isolated}ɹ"))
        } else { None };
        let mut alternatives = vec![isolated.as_str()];
        if word.spoken == "a" { alternatives.extend(["ɐ", "ə"]); }
        else if word.spoken == "the" && matches!(isolated.as_str(), "ðə" | "ðɪ" | "ði" | "ðiː") {
            alternatives.extend(["ðə", "ðɪ", "ði", "ðiː"]);
        }
        if let Some(linking_r) = linking_r.as_deref() { alternatives.push(linking_r); }
        let mut next = std::collections::BTreeSet::new();
        for &start in &positions {
            for &candidate in &alternatives {
                if whole[start..].starts_with(candidate) { next.insert(start + candidate.len()); }
            }
        }
        if next.is_empty() { return Err(UnsupportedTranscript("context-dependent Sky pronunciation").into()); }
        positions = next;
        index = end;
    }
    if !positions.contains(&whole.len()) { return Err(UnsupportedTranscript("context-dependent Sky pronunciation").into()); }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn echo(text: &str) -> Result<String, Box<dyn Error>> { Ok(text.to_lowercase()) }

    #[test]
    fn percentages_require_isolated_and_contextual_pronunciation_matches() {
        fn frontend(text: &str) -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "About 25% grew." => "about twenty five percent grew".into(),
                "25%" | "twenty five percent" => "twenty five percent".into(),
                "About" => "about".into(),
                "grew" => "grew".into(),
                _ => text.to_lowercase(),
            })
        }
        let words = candidate_words("About 25% grew.", frontend).unwrap();
        assert_eq!(words.iter().map(|w| (w.spoken.as_str(), w.source.clone())).collect::<Vec<_>>(),
            vec![("about", 0..5), ("twenty", 6..9), ("five", 6..9), ("percent", 6..9), ("grew", 10..14)]);
        assert!(candidate_words("About 25% grew.", |text| {
            if text == "25%" { Ok("different".into()) } else { frontend(text) }
        }).is_err());
        assert!(candidate_words("About 25% grew.", |text| {
            if text == "About 25% grew." { Ok("about twenty five percent changed".into()) } else { frontend(text) }
        }).is_err());
        assert!(candidate_words("x25%", frontend).is_err());
        assert!(candidate_words("25%off", frontend).is_err());
        assert!(candidate_words(&format!("{} 25%", "word ".repeat(57)), frontend).is_err());
    }

    #[test]
    fn decimal_percentages_share_the_display_range_and_reject_ambiguous_forms() {
        fn frontend(text: &str) -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "About 12.5% grew." => "about twelve point five percent grew".into(),
                "12.5%" | "twelve point five percent" => "twelve point five percent".into(),
                "About" => "about".into(), "grew" => "grew".into(),
                _ => text.to_lowercase(),
            })
        }
        let words = candidate_words("About 12.5% grew.", frontend).unwrap();
        assert_eq!(words.iter().map(|w| (w.spoken.as_str(), w.source.clone())).collect::<Vec<_>>(),
            vec![("about", 0..5), ("twelve", 6..11), ("point", 6..11),
                ("five", 6..11), ("percent", 6..11), ("grew", 12..16)]);
        assert!(candidate_words("About 12.5% grew.", |text| {
            if text == "12.5%" { Ok("twelve percent".into()) } else { frontend(text) }
        }).is_err());
        assert!(candidate_words("About 12.5% grew.", |text| {
            if text == "About 12.5% grew." { Ok("about twelve point five percent fell".into()) } else { frontend(text) }
        }).is_err());
        for text in ["01.5%", "1.2345%", "1.5%off", "1.2.5%", "1.5%%"] {
            assert!(candidate_words(text, frontend).is_err(), "{text}");
        }
    }

    #[test]
    fn maps_verified_words_to_original_byte_ranges() {
        let words = candidate_words("The lighthouse shines!", echo).unwrap();
        assert_eq!(words.iter().map(|w| (&*w.spoken, w.source.clone())).collect::<Vec<_>>(),
            vec![("the", 0..3), ("lighthouse", 4..14), ("shines", 15..21)]);
    }
    #[test]
    fn maps_curly_apostrophes_and_typographic_punctuation_to_original_bytes() {
        let text = "“The captain’s ship—quiet and calm.”";
        let words = candidate_words(text, echo).unwrap();
        assert_eq!(words.iter().map(|word| &text[word.source.clone()]).collect::<Vec<_>>(),
            ["The", "captain’s", "ship", "quiet", "and", "calm"]);
        assert_eq!(words[1].spoken, "captain's");
        assert!(words.iter().all(|word| text.is_char_boundary(word.source.start) && text.is_char_boundary(word.source.end)));
    }
    #[test]
    fn refuses_unverified_expansions_and_context_changes() {
        for text in ["Dr. Smith", "Dr Smith", "12 cats", "NASA speaks", "café", "a-b", "word''s", "x marks"] {
            assert!(candidate_words(text, echo).is_err(), "{text}");
        }
        assert!(candidate_words("read this", |text| Ok(if text.contains(' ') { "different".into() } else { text.into() })).is_err());
        assert!(candidate_words("word", |_| Err("frontend failure".into())).is_err());
        assert!(candidate_words("NASA speaks", echo).unwrap_err().is::<UnsupportedTranscript>());
        assert!(!candidate_words("word", |_| Err("frontend failure".into())).unwrap_err().is::<UnsupportedTranscript>());
    }
    #[test]
    fn accented_words_require_matching_transcript_pronunciation_and_full_ranges() {
        let phonemes = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "Café opens." | "Cafe\u{301} opens." => "kæfeɪ oʊpənz",
                "Café" | "Cafe\u{301}" | "cafe" => "kæfeɪ",
                "opens" => "oʊpənz",
                "résumé" => "ɹɛzuːmeɪ", "resume" => "ɹɪzuːm",
                _ => return Err("unexpected test phrase".into()),
            }.into())
        };
        for text in ["Café opens.", "Cafe\u{301} opens."] {
            let words = candidate_words(text, phonemes).unwrap();
            assert_eq!(words[0].spoken, "cafe");
            assert_eq!(&text[words[0].source.clone()], text.split_whitespace().next().unwrap());
            assert_eq!(words[1].spoken, "opens");
        }
        assert!(candidate_words("résumé", phonemes).is_err());
        assert!(candidate_words("ÉLAN", phonemes).is_err());
        assert!(candidate_words("中文", phonemes).is_err());
        assert!(candidate_words("\u{301}a", phonemes).is_err());
    }
    #[test]
    fn titles_require_matching_pronunciation_and_preserve_source_ranges() {
        let phonemes = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "Dr. Smith waited." => "dɑktɚ smɪθ weɪɾɪd",
                "Dr." | "doctor" => "dɑktɚ", "Smith" => "smɪθ", "waited" => "weɪɾɪd",
                "Mr. Smith waited." => "mɪstɚ smɪθ weɪɾɪd",
                "Mr." | "mister" => "mɪstɚ",
                "Mrs. Smith waited." => "mɪsɪz smɪθ weɪɾɪd",
                "Mrs." | "misses" => "mɪsɪz",
                "Ms. Smith waited." => "ɛm ɛs smɪθ weɪɾɪd",
                "Ms." | "em ess" => "ɛm ɛs",
                _ => return Err("unexpected test phrase".into()),
            }.into())
        };
        for (text, spoken) in [("Dr. Smith waited.", "doctor"), ("Mr. Smith waited.", "mister")] {
            let words = candidate_words(text, phonemes).unwrap();
            assert_eq!(words[0].spoken, spoken);
            assert_eq!(&text[words[0].source.clone()], &text[..3]);
            assert_eq!(&text[words[1].source.clone()], "Smith");
        }
        assert!(candidate_words("Dr. Smith waited.", |s| if s == "doctor" { Ok("different".into()) } else { phonemes(s) }).is_err());
        assert!(candidate_words("Dr.", phonemes).is_err());
        assert!(candidate_words("Dr Smith", phonemes).is_err());
        assert!(candidate_words("DR. Smith", phonemes).is_err());
        let text = "Mrs. Smith waited.";
        let words = candidate_words(text, phonemes).unwrap();
        assert_eq!((&*words[0].spoken, &text[words[0].source.clone()]), ("misses", "Mrs."));
        let text = "Ms. Smith waited.";
        let words = candidate_words(text, phonemes).unwrap();
        assert_eq!((&*words[0].spoken, &*words[1].spoken), ("em", "ess"));
        assert_eq!(&text[words[0].source.clone()], "Ms.");
        assert_eq!(words[0].source, words[1].source);
        assert!(candidate_words(text, |s| if s == "em ess" { Ok("different".into()) } else { phonemes(s) }).is_err());
        assert!(candidate_words("Mrs. Smith waited.", |s| if s == "misses" { Ok("different".into()) } else { phonemes(s) }).is_err());
    }
    #[test]
    fn numbers_require_matching_pronunciation_and_standalone_source_ranges() {
        let phonemes = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "She paid 12 dollars." => "ʃi peɪd twɛlv dɑlɚz",
                "She paid 21 dollars." => "ʃi peɪd twɛnti wʌn dɑlɚz",
                "She" => "ʃi", "paid" => "peɪd", "12" | "twelve" => "twɛlv",
                "21" | "twenty one" => "twɛnti wʌn",
                "dollars" => "dɑlɚz", _ => return Err("unexpected test phrase".into()),
            }.into())
        };
        let text = "She paid 12 dollars.";
        let words = candidate_words(text, phonemes).unwrap();
        assert_eq!(words[2].spoken, "twelve");
        assert_eq!(&text[words[2].source.clone()], "12");
        let text = "She paid 21 dollars.";
        let words = candidate_words(text, phonemes).unwrap();
        assert_eq!((&*words[2].spoken, &*words[3].spoken), ("twenty", "one"));
        assert_eq!(&text[words[2].source.clone()], "21");
        assert_eq!(words[2].source, words[3].source);
        assert!(candidate_words("She paid 12 dollars.", |s| if s == "twelve" { Ok("different".into()) } else { phonemes(s) }).is_err());
        assert!(candidate_words(text, |s| if s == "twenty one" { Ok("different".into()) } else { phonemes(s) }).is_err());
        for text in ["12.5", "12,000", "012", "100 cats", "12th", "abc12", "12/2", "-12"] {
            assert!(candidate_words(text, echo).is_err(), "{text}");
        }
    }
    #[test]
    fn decimals_require_matching_pronunciation_and_keep_the_display_range() {
        let phonemes = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "She measured 12.50 meters." => "ʃi mɛʒɚd twɛlv pɔɪnt faɪv zɪɹoʊ mitɚz",
                "She" => "ʃi", "measured" => "mɛʒɚd", "meters" => "mitɚz",
                "12.50" | "twelve point five zero" => "twɛlv pɔɪnt faɪv zɪɹoʊ",
                _ => return Err("unexpected fixture".into()),
            }.into())
        };
        let text = "She measured 12.50 meters.";
        let words = candidate_words(text, phonemes).unwrap();
        let decimal: Vec<_> = words.iter().filter(|word| &text[word.source.clone()] == "12.50").collect();
        assert_eq!(decimal.iter().map(|word| word.spoken.as_str()).collect::<Vec<_>>(),
            ["twelve", "point", "five", "zero"]);
        assert!(decimal.iter().all(|word| word.source == decimal[0].source));
        assert!(candidate_words(text, |s| if s == "twelve point five zero" { Ok("different".into()) } else { phonemes(s) }).is_err());
        assert!(candidate_words(text, |s| if s == text { Ok("different context".into()) } else { phonemes(s) }).is_err());
        for value in ["01.5", "100.5", "1.2345", "1.2.3", "1.2kg", "-1.2", "1,234.5"] {
            assert!(candidate_words(value, echo).unwrap_err().is::<UnsupportedTranscript>(), "{value}");
        }
        let long = format!("{} 1.2", "word ".repeat(60));
        assert!(candidate_words(&long, echo).unwrap_err().is::<UnsupportedTranscript>());
    }
    #[test]
    fn hundreds_require_verified_reading_and_share_the_original_range() {
        let phonemes = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "She counted 101 stars." => "ʃi kaʊntɪd wʌn hʌndɹəd ænd wʌn stɑɹz",
                "She counted 240 stars." => "ʃi kaʊntɪd tuː hʌndɹəd fɔɹti stɑɹz",
                "She" => "ʃi", "counted" => "kaʊntɪd", "stars" => "stɑɹz",
                "101" | "one hundred and one" => "wʌn hʌndɹəd ænd wʌn",
                "240" | "two hundred forty" => "tuː hʌndɹəd fɔɹti",
                "two hundred and forty" => "tuː hʌndɹəd ænd fɔɹti",
                _ => return Err("unexpected fixture".into()),
            }.into())
        };
        for (text, digits, expected) in [
            ("She counted 101 stars.", "101", vec!["one", "hundred", "and", "one"]),
            ("She counted 240 stars.", "240", vec!["two", "hundred", "forty"]),
        ] {
            let words = candidate_words(text, phonemes).unwrap();
            let mapped: Vec<_> = words.iter().filter(|word| &text[word.source.clone()] == digits).collect();
            assert_eq!(mapped.iter().map(|word| word.spoken.as_str()).collect::<Vec<_>>(), expected);
            assert!(mapped.iter().all(|word| word.source == mapped[0].source));
            assert!(candidate_words(text, |s| if s == text { Ok("unexpected context".into()) } else { phonemes(s) }).is_err());
        }
        assert!(candidate_words("She counted 101 stars.", |s| if s == "one hundred and one" { Ok("different".into()) } else { phonemes(s) }).is_err());
        for digits in ["010", "1000", "1,000", "100.5", "100th", "-100"] {
            assert!(candidate_words(digits, echo).is_err(), "{digits}");
        }
        let long = format!("{} 101", "word ".repeat(60));
        assert!(candidate_words(&long, echo).unwrap_err().is::<UnsupportedTranscript>());
    }
    #[test]
    fn grouped_thousands_keep_the_original_range_and_require_matching_speech() {
        let phonemes = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "She counted 1,234 stars." => "ʃi kaʊntɪd wʌn θaʊzənd tu hʌndɹəd θɜɹti fɔɹ stɑɹz",
                "She" => "ʃi", "counted" => "kaʊntɪd", "stars" => "stɑɹz",
                "1,234" | "one thousand two hundred thirty four" => "wʌn θaʊzənd tu hʌndɹəd θɜɹti fɔɹ",
                "one thousand and two hundred and thirty four" | "one thousand two hundred and thirty four"
                    | "one thousand and two hundred thirty four" => "different",
                _ => return Err("unexpected fixture".into()),
            }.into())
        };
        let text = "She counted 1,234 stars.";
        let words = candidate_words(text, phonemes).unwrap();
        let mapped: Vec<_> = words.iter().filter(|word| &text[word.source.clone()] == "1,234").collect();
        assert_eq!(mapped.iter().map(|word| word.spoken.as_str()).collect::<Vec<_>>(),
            ["one", "thousand", "two", "hundred", "thirty", "four"]);
        assert!(mapped.iter().all(|word| word.source == mapped[0].source));
        assert!(candidate_words(text, |s| if s == text { Ok("changed context".into()) } else { phonemes(s) }).is_err());
        assert!(candidate_words(text, |s| if s == "one thousand two hundred thirty four" { Ok("different".into()) } else { phonemes(s) }).is_err());
        for text in ["1,234.5", "1,234,567", "0,123", "01,000", "12,34", "1,234th", "-1,234"] {
            assert!(candidate_words(text, echo).is_err(), "{text}");
        }
    }
    #[test]
    fn ungrouped_thousands_require_verified_cardinal_pronunciation() {
        let text = "She counted 1234 stars.";
        let phonemes = |value: &str| -> Result<String, Box<dyn Error>> {
            Ok(match value {
                "She counted 1234 stars." => "ʃi kaʊntɪd wʌn θaʊzənd tu hʌndɹəd θɜɹti fɔɹ stɑɹz",
                "She" => "ʃi", "counted" => "kaʊntɪd", "stars" => "stɑɹz",
                "1234" | "one thousand two hundred thirty four" => "wʌn θaʊzənd tu hʌndɹəd θɜɹti fɔɹ",
                _ => "different",
            }.into())
        };
        let words = candidate_words(text, phonemes).unwrap();
        let mapped: Vec<_> = words.iter().filter(|w| &text[w.source.clone()] == "1234").collect();
        assert_eq!(mapped.iter().map(|w| w.spoken.as_str()).collect::<Vec<_>>(),
            ["one", "thousand", "two", "hundred", "thirty", "four"]);
        assert!(mapped.iter().all(|w| w.source == mapped[0].source));
        assert!(candidate_words(text, |s| if s == text { Ok("different context".into()) } else { phonemes(s) }).is_err());
        assert!(candidate_words(text, |s| if s == "1234" { Ok("twelve thirty four".into()) } else { phonemes(s) }).is_err());
        for value in ["01234", "1234567", "1234th", "1234.5", "-1234"] {
            assert!(candidate_words(value, echo).is_err(), "{value}");
        }
        assert!(ungrouped_thousands_candidates("999999").is_some());
        let long = format!("{} 1234", "word ".repeat(60));
        assert!(candidate_words(&long, echo).unwrap_err().is::<UnsupportedTranscript>());
    }
    #[test]
    fn four_digit_hundreds_require_verified_pronunciation_and_share_source() {
        let text = "In 1990 it began.";
        let phonemes = |value: &str| -> Result<String, Box<dyn Error>> {
            Ok(match value {
                "In 1990 it began." => "ɪn naɪntiːn hʌndɹɪd naɪnti ɪt bɪɡæn",
                "In" => "ɪn", "it" => "ɪt", "began" => "bɪɡæn",
                "1990" | "nineteen hundred ninety" => "naɪntiːn hʌndɹɪd naɪnti",
                _ => "different",
            }.into())
        };
        let words = candidate_words(text, phonemes).unwrap();
        let mapped: Vec<_> = words.iter().filter(|word| &text[word.source.clone()] == "1990").collect();
        assert_eq!(mapped.iter().map(|word| word.spoken.as_str()).collect::<Vec<_>>(), ["nineteen", "hundred", "ninety"]);
        assert!(mapped.iter().all(|word| word.source == mapped[0].source));
        assert!(candidate_words(text, |s| if s == text { Ok("different context".into()) } else { phonemes(s) }).is_err());
        assert!(candidate_words(text, |s| if s == "1990" { Ok("different".into()) } else { phonemes(s) }).is_err());
        assert!(ungrouped_thousands_candidates("1905").unwrap().contains(&vec!["nineteen", "hundred", "five"]));
        assert!(ungrouped_thousands_candidates("1900").unwrap().contains(&vec!["nineteen", "hundred"]));
        assert!(ungrouped_thousands_candidates("2024").unwrap().contains(&vec!["two", "thousand", "twenty", "four"]));
    }
    #[test]
    fn hyphenated_words_require_verified_speech_and_share_display_range() {
        let text = "A well-known path.";
        let phonemes = |value: &str| -> Result<String, Box<dyn Error>> {
            Ok(match value {
                "A well-known path." => "ə wɛl noʊn pæθ",
                "A" => "ə", "path" => "pæθ",
                "well-known" | "well known" => "wɛl noʊn",
                _ => "different",
            }.into())
        };
        let words = candidate_words(text, phonemes).unwrap();
        assert_eq!(words.iter().map(|w| w.spoken.as_str()).collect::<Vec<_>>(), ["a", "well", "known", "path"]);
        assert_eq!(&text[words[1].source.clone()], "well-known");
        assert_eq!(words[1].source, words[2].source);
        assert!(candidate_words(text, |s| if s == "well known" { Ok("different".into()) } else { phonemes(s) }).is_err());
        assert!(candidate_words(text, |s| if s == text { Ok("different context".into()) } else { phonemes(s) }).is_err());
        for text in ["well--known", "-known", "known-", "X-ray", "NASA-built", "word-12"] {
            assert!(candidate_words(text, echo).is_err(), "{text}");
        }
        let long = format!("{} well-known", "word ".repeat(60));
        assert!(candidate_words(&long, echo).unwrap_err().is::<UnsupportedTranscript>());
    }
    #[test]
    fn clock_times_require_matching_pronunciation_and_keep_one_source_range() {
        let phonemes = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "At 3:30 now." => "æt θɹi θɜɹti naʊ",
                "At" => "æt", "3:30" | "three thirty" => "θɹi θɜɹti", "now" => "naʊ",
                _ => return Err("unexpected test phrase".into()),
            }.into())
        };
        let text = "At 3:30 now.";
        let words = candidate_words(text, phonemes).unwrap();
        assert_eq!((&*words[1].spoken, &*words[2].spoken), ("three", "thirty"));
        assert_eq!(&text[words[1].source.clone()], "3:30");
        assert_eq!(words[1].source, words[2].source);
        assert!(candidate_words(text, |s| if s == "three thirty" { Ok("different".into()) } else { phonemes(s) }).is_err());
        for text in ["0:30", "13:30", "03:30", "3:5", "3:60", "3:30:20", "3:30pm", "3:30.5", "1:02/3"] {
            assert!(candidate_words(text, echo).is_err(), "{text}");
        }
        let long = format!("{} 3:30", "word ".repeat(60));
        assert!(candidate_words(&long, echo).unwrap_err().is::<UnsupportedTranscript>());
        assert_eq!(clock_candidates("3", "05"), Some(vec![vec!["three", "oh", "five"], vec!["three", "zero", "five"]]));
        assert_eq!(clock_candidates("12", "00"), Some(vec![vec!["twelve", "o'clock"], vec!["twelve", "zero", "zero"]]));
        assert_eq!(clock_candidates("11", "59"), Some(vec![vec!["eleven", "fifty", "nine"]]));
    }
    #[test]
    fn clock_zero_readings_require_exact_isolated_and_context_pronunciations() {
        let phonemes = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "At 3:05 now." => "æt θɹi zɪɹoʊ faɪv naʊ",
                "At 12:00 now." => "æt twɛlv zɪɹoʊ zɪɹoʊ naʊ",
                "At" => "æt", "now" => "naʊ",
                "3:05" | "three zero five" => "θɹi zɪɹoʊ faɪv",
                "three oh five" => "θɹi oʊ faɪv",
                "12:00" | "twelve zero zero" => "twɛlv zɪɹoʊ zɪɹoʊ",
                "twelve o'clock" => "twɛlv əklɑk",
                _ => return Err("unexpected test phrase".into()),
            }.into())
        };
        for (text, source, expected) in [
            ("At 3:05 now.", "3:05", ["three", "zero", "five"]),
            ("At 12:00 now.", "12:00", ["twelve", "zero", "zero"]),
        ] {
            let words = candidate_words(text, phonemes).unwrap();
            assert_eq!(words[1..4].iter().map(|word| word.spoken.as_str()).collect::<Vec<_>>(), expected);
            assert!(words[1..4].iter().all(|word| &text[word.source.clone()] == source));
            assert!(candidate_words(text, |s| if s == text { Ok("different context".into()) } else { phonemes(s) }).is_err());
        }
        assert!(candidate_words("At 3:05 now.", |s| if s == "three zero five" { Ok("different".into()) } else { phonemes(s) }).is_err());
    }
    #[test]
    fn uppercase_words_require_a_verified_word_or_letter_name_pronunciation() {
        let phonemes = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "NASA called." => "næsə kɔld", "NASA" | "nasa" => "næsə", "called" => "kɔld",
                "FBI arrived." => "ɛfbi aɪ əraɪvd", "FBI" | "fbi" => "ɛfbiaɪ", "arrived" => "əraɪvd",
                "FBI whispers." => "ɛfbiɪ wɪspɚz", "whispers" => "wɪspɚz",
                "JPEG arrived." => "dʒeɪpɛɡ əraɪvd", "JPEG" | "jpeg" => "dʒeɪpɛɡ",
                "ef bee eye" => "ɛfbiaɪ", "en ay ess ay" => "ɛneɪɛseɪ",
                "jay pee ee gee" => "dʒeɪpiidʒi", "jay peg" => "dʒeɪpɛɡ", "you ess" => "juɛs",
                "N" => "ɛn", "A" => "eɪ", "S" => "ɛs", "F" => "ɛf", "B" => "bi", "I" => "aɪ",
                "J" => "dʒeɪ", "P" => "pi", "E" => "i", "G" => "dʒi",
                "US officials." => "juɛs əfɪʃəlz", "US" => "juɛs", "us" => "ʌs", "officials" => "əfɪʃəlz",
                _ => return Err("unexpected test phrase".into()),
            }.into())
        };
        let text = "NASA called.";
        let words = candidate_words(text, phonemes).unwrap();
        assert_eq!(words[0].spoken, "nasa");
        assert_eq!(&text[words[0].source.clone()], "NASA");
        let words = candidate_words("FBI arrived.", phonemes).unwrap();
        assert_eq!(words.iter().map(|word| (word.spoken.as_str(), word.source.clone())).collect::<Vec<_>>(),
            vec![("ef", 0..3), ("bee", 0..3), ("eye", 0..3), ("arrived", 4..11)]);
        assert!(candidate_words("FBI whispers.", phonemes).unwrap_err().is::<UnsupportedTranscript>());
        let words = candidate_words("JPEG arrived.", phonemes).unwrap();
        assert_eq!(words.iter().map(|word| (word.spoken.as_str(), word.source.clone())).collect::<Vec<_>>(),
            vec![("jay", 0..4), ("peg", 0..4), ("arrived", 5..12)]);
        assert!(candidate_words("JPEG arrived.", |s| if s == "jay peg" { Ok("different".into()) } else { phonemes(s) }).is_err());
        assert!(candidate_words("JPEG arrived.", |s| if s == "JPEG arrived." { Ok("unexpected".into()) } else { phonemes(s) }).is_err());
        let words = candidate_words("US officials.", phonemes).unwrap();
        assert_eq!((words[0].spoken.as_str(), words[1].spoken.as_str()), ("you", "ess"));
        assert!(candidate_words("ÉLAN", phonemes).is_err());
    }
    #[test]
    fn accepts_stress_variation_and_reduced_article_but_not_vowel_changes() {
        let f = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "A gentle breeze." => "ɐ dʒˈɛntəl bɹˈiːz.",
                "A" => "ˈeɪ", "gentle" => "dʒˌɛntəl", "breeze" => "bɹˈiːz",
                "He lives." => "hiː lˈɪvz.", "He" => "hiː", "lives" => "lˈaɪvz",
                _ => return Err("unexpected fixture".into()),
            }.into())
        };
        assert!(candidate_words("A gentle breeze.", f).is_ok());
        assert!(candidate_words("He lives.", f).is_err());
    }

    #[test]
    fn accepts_known_the_variants_only_when_the_whole_utterance_matches() {
        let f = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "The FBI arrived." => "ðɪ ɛfbiaɪ əraɪvd",
                "The ocean rose." => "ðiː oʊʃən roʊz",
                "The cat slept." => "ðæ kæt slɛpt",
                "The" => "ðə", "FBI" | "ef bee eye" => "ɛfbiaɪ", "arrived" => "əraɪvd",
                "ocean" => "oʊʃən", "rose" => "roʊz", "cat" => "kæt", "slept" => "slɛpt",
                _ => return Err("unexpected phrase".into()),
            }.into())
        };
        let text = "The FBI arrived.";
        let words = candidate_words(text, f).unwrap();
        assert_eq!(words.iter().map(|word| (word.spoken.as_str(), word.source.clone())).collect::<Vec<_>>(),
            vec![("the", 0..3), ("ef", 4..7), ("bee", 4..7), ("eye", 4..7), ("arrived", 8..15)]);
        assert!(candidate_words("The ocean rose.", f).is_ok());
        assert!(candidate_words("The cat slept.", f).unwrap_err().is::<UnsupportedTranscript>());
        assert!(candidate_words(text, |s| if s == "The" { Ok("unexpected".into()) } else { f(s) }).is_err());
    }

    #[test]
    fn hour_linking_r_requires_vowel_context_and_complete_match() {
        let f = |text: &str| -> Result<String, Box<dyn Error>> {
            Ok(match text {
                "The hour is late." => "ðɪ aʊɚɹ ɪz leɪt",
                "The hour passes." => "ðə aʊɚɹ pæsɪz",
                "The hour, is late." => "ðɪ aʊɚɹ ɪz leɪt",
                "The hour is wrong." => "ðɪ aʊɚɹ ɪz unexpected",
                "The" => "ðə", "hour" => "aʊɚ", "is" => "ɪz", "late" => "leɪt",
                "passes" => "pæsɪz", "wrong" => "ɹɒŋ",
                _ => return Err("unexpected phrase".into()),
            }.into())
        };
        let text = "The hour is late.";
        let words = candidate_words(text, f).unwrap();
        assert_eq!(words.iter().map(|word| &text[word.source.clone()]).collect::<Vec<_>>(),
            ["The", "hour", "is", "late"]);
        for rejected in ["The hour passes.", "The hour, is late.", "The hour is wrong."] {
            assert!(candidate_words(rejected, f).unwrap_err().is::<UnsupportedTranscript>());
        }
    }
}
