//! Text normalization and chunking for the experimental Sky voice.
use std::error::Error;
use unicode_categories::UnicodeCategories;
use unicode_normalization_alignments::UnicodeNormalization;

fn collapse_space(value: &str) -> String { value.split_whitespace().collect::<Vec<_>>().join(" ") }

/// eSpeak otherwise treats grouped English numbers as separate comma-delimited
/// clauses. Only remove commas from an entire, unambiguous integer token.
fn ungroup_integers(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() {
        let ch = text[pos..].chars().next().expect("valid UTF-8 boundary");
        let before = text[..pos].chars().next_back();
        if ch.is_ascii_digit() && before.is_none_or(|c| c.is_whitespace() || matches!(c, '(' | '[' | '"' | '“' | '«' | '—')) {
            let start = pos;
            let mut end = pos;
            while end < bytes.len() && bytes[end].is_ascii_digit() { end += 1; }
            let first_len = end - start;
            let mut groups = 0;
            while end < bytes.len() && bytes[end] == b',' {
                let group = end + 1;
                if group + 3 > bytes.len() || !bytes[group..group + 3].iter().all(u8::is_ascii_digit)
                    || bytes.get(group + 3).is_some_and(u8::is_ascii_digit) { break; }
                end = group + 3;
                groups += 1;
            }
            let after = text[end..].chars().next();
            let allowed_after = after.is_none_or(|c| c.is_whitespace()
                || matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | ')' | ']' | '"' | '”' | '»' | '—' | '…'));
            let numeric_continuation = (after == Some('.') || after == Some(','))
                && text[end + 1..].starts_with(|c: char| c.is_ascii_digit());
            if (1..=3).contains(&first_len) && bytes[start] != b'0' && (1..=3).contains(&groups)
                && allowed_after && !numeric_continuation {
                result.extend(text[start..end].chars().filter(|c| *c != ','));
                pos = end;
                continue;
            }
        }
        result.push(ch);
        pos += ch.len_utf8();
    }
    result
}

fn boundary(c: char) -> bool { matches!(c, '.' | '!' | '?' | ';' | ':' | '。' | '！' | '？' | '；' | '：') }

fn between_digits(text: &str, offset: usize) -> bool {
    text[..offset].chars().next_back().is_some_and(|c| c.is_ascii_digit())
        && text[offset + 1..].chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// A title period before a following word is not a sentence boundary. Limit
/// this exception to known titles so ordinary sentence endings still split.
fn title_period(text: &str, offset: usize) -> bool {
    let prefix = &text[..offset];
    let title = ["Mrs", "Dr", "Mr", "Ms"].into_iter().find(|title| {
        prefix.strip_suffix(title).is_some_and(|before|
            before.chars().next_back().is_none_or(|c| !c.is_alphanumeric() && !c.is_mark()))
    });
    title.is_some() && text[offset + 1..].starts_with(char::is_whitespace)
        && text[offset + 1..].trim_start().chars().next().is_some_and(char::is_alphabetic)
}

/// Split on sentence punctuation, then limit long chunks to
/// 280 UTF-16 units. When a limit would bisect a surrogate pair, keep the pair
/// intact rather than producing invalid UTF-8 in the Rust probe.
pub fn split_text(text: &str, limit: usize) -> Result<Vec<String>, Box<dyn Error>> {
    if limit < 2 { return Err("chunk limit too small".into()); }
    let text = normalize(text)?;
    let mut sentences = Vec::new();
    let mut start = 0;
    for (offset, c) in text.char_indices() {
        if boundary(c) && !(c == '.' && title_period(&text, offset))
            && !(matches!(c, '.' | ':') && between_digits(&text, offset)) {
            let end = offset + c.len_utf8();
            let part = text[start..end].trim();
            if !part.is_empty() { sentences.push(part.to_owned()); }
            start = end;
        }
    }
    let part = text[start..].trim();
    if !part.is_empty() { sentences.push(part.to_owned()); }
    let mut chunks = Vec::new();
    for sentence in sentences {
        let mut remainder = sentence.as_str();
        while remainder.encode_utf16().count() > limit {
            let mut units = 0usize;
            let mut boundary_at = 0usize;
            let mut punctuation = None;
            let mut whitespace = None;
            for (offset, c) in remainder.char_indices() {
                let next = units + c.len_utf16();
                if units <= limit && c == ' ' { whitespace = Some((units, offset)); }
                if next <= limit && matches!(c, ',' | ';' | ':' | '，' | '；' | '：')
                    && !(c == ':' && between_digits(remainder, offset)) {
                    punctuation = Some((units, offset + c.len_utf8()));
                }
                if next <= limit { boundary_at = offset + c.len_utf8(); }
                if next > limit + 1 { break; }
                units = next;
            }
            let split = punctuation.filter(|(units, _)| *units >= limit / 2).map(|(_, offset)| offset)
                .or_else(|| whitespace.filter(|(units, _)| *units >= limit / 2).map(|(_, offset)| offset))
                .unwrap_or(boundary_at);
            if split == 0 { return Err("unable to split chunk".into()); }
            let part = remainder[..split].trim();
            if !part.is_empty() { chunks.push(part.to_owned()); }
            remainder = remainder[split..].trim();
        }
        if !remainder.is_empty() { chunks.push(remainder.to_owned()); }
    }
    Ok(chunks)
}

pub fn boundary_pause_ms(text: &str) -> u32 {
    match text.trim().chars().next_back() {
        Some('?' | '？') => 280, Some('!' | '！') => 240,
        Some('.' | '。') => 220, Some(';' | '；') => 160,
        Some(':' | '：') => 130, Some(',' | '，') => 90, _ => 80,
    }
}

pub fn normalize(text: &str) -> Result<String, Box<dyn Error>> {
    if text.contains('\0') { return Err("text contains a null byte".into()); }
    let normalized: String = text.nfkc().map(|(c, _)| c).filter_map(|c| match c {
        '\r' | '\n' | '\t' => Some(' '),
        c if c.is_other_control() || c.is_other_format() => None,
        c => Some(c),
    }).collect();
    let normalized = ungroup_integers(&collapse_space(&normalized));
    if normalized.is_empty() { return Err("empty normalized text".into()); }
    Ok(normalized)
}

fn is_punctuation(chars: &[char], index: usize) -> bool {
    let c = chars[index];
    if c == '.' && index > 0 && index + 1 < chars.len()
        && chars[index - 1].is_ascii_digit() && chars[index + 1].is_ascii_digit() { return false; }
    matches!(c, ';' | ':' | ',' | '.' | '!' | '?' | '¡' | '¿' | '—' | '…' | '"' | '«' | '»' | '“' | '”' | '(' | ')' | '[' | ']' | '{' | '}')
}

/// The web groups punctuation and adjacent spaces before calling eSpeak.
fn sections(text: &str) -> Vec<(String, bool)> {
    let chars: Vec<char> = text.chars().collect();
    let mut result = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < chars.len() {
        if !is_punctuation(&chars, i) { i += 1; continue; }
        let mut punctuation_start = i;
        while punctuation_start > start && chars[punctuation_start - 1].is_whitespace() { punctuation_start -= 1; }
        if punctuation_start > start { result.push((chars[start..punctuation_start].iter().collect(), false)); }
        let mut end = i + 1;
        loop {
            while end < chars.len() && chars[end].is_whitespace() { end += 1; }
            if end < chars.len() && is_punctuation(&chars, end) { end += 1; } else { break; }
        }
        result.push((chars[punctuation_start..end].iter().collect(), true));
        start = end;
        i = end;
    }
    if start < chars.len() { result.push((chars[start..].iter().collect(), false)); }
    result
}

/// Normalize and split punctuation like the web frontend, with an intentional
/// grouped-integer speech fix, using the caller's serialized eSpeak instance.
pub fn phonemize_with(
    text: &str,
    mut convert: impl FnMut(&str) -> Result<String, Box<dyn Error>>,
) -> Result<String, Box<dyn Error>> {
    let normalized = normalize(text)?;
    let mut output = String::new();
    for (piece, punctuation) in sections(&normalized) {
        if punctuation { output.push_str(&piece); }
        else if !piece.trim().is_empty() { output.push_str(&convert(&piece)?); }
    }
    let composed: String = output.nfc().map(|(c, _)| c).collect();
    let result = collapse_space(&composed);
    if result.is_empty() { return Err("no phonemes".into()); }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalizes_and_rejects_empty_or_nul() {
        assert_eq!(normalize(" Ａ\troom\n\u{200b} ").unwrap(), "A room");
        assert!(normalize("\0").is_err());
        assert!(normalize(" \u{200b}\n").is_err());
    }
    #[test]
    fn ungroup_only_complete_standalone_integers() {
        assert_eq!(normalize("He paid 1,234 coins and 2,000,000 more.").unwrap(),
            "He paid 1234 coins and 2000000 more.");
        for value in ["01,000", "0,123", "1,23", "1,234.56", "1,234,56", "1,000,000,000,000", "a1,234", "1,234th", "-1,234", "1,234/2"] {
            assert_eq!(normalize(value).unwrap(), value, "{value}");
        }
    }
    #[test]
    fn sections_preserve_punctuation_spaces_and_decimal_points() {
        assert_eq!(sections("Dr. Smith paid $12.50, then left!"), vec![
            ("Dr".into(), false), (". ".into(), true), ("Smith paid $12.50".into(), false),
            (", ".into(), true), ("then left".into(), false), ("!".into(), true)]);
        assert_eq!(sections("Hello ! ? world"), vec![("Hello".into(), false), (" ! ? ".into(), true), ("world".into(), false)]);
    }
    #[test]
    fn phonemization_keeps_web_punctuation_and_propagates_conversion_errors() {
        let output = phonemize_with("  Hello, world!  ", |piece| Ok(piece.to_uppercase())).unwrap();
        assert_eq!(output, "HELLO, WORLD!");
        assert!(phonemize_with("one, two", |_| Err("conversion failed".into())).is_err());
    }
    #[test]
    fn punctuation_at_chunk_limit_never_exceeds_utf16_budget() {
        for prefix in ["a".repeat(280), format!("{}aa", "😀".repeat(139))] {
            for mark in [",", "，"] {
                let input = format!("{prefix}{mark}remaining");
                let chunks = split_text(&input, 280).unwrap();
                assert_eq!(chunks.concat(), normalize(&input).unwrap());
                assert!(chunks.iter().all(|chunk| chunk.encode_utf16().count() <= 280), "{chunks:?}");
            }
        }
        let input = format!("{},remaining", "a".repeat(279));
        let chunks = split_text(&input, 280).unwrap();
        assert_eq!(chunks[0].encode_utf16().count(), 280);
        assert!(chunks[0].ends_with(','));
        assert_eq!(chunks.concat(), input);
    }
    #[test]
    fn chunks_match_web_boundaries_and_keep_utf8_valid() {
        assert_eq!(split_text("Dr. Smith paid $12.50, then left!", 280).unwrap(),
            ["Dr. Smith paid $12.50, then left!"]);
        assert_eq!(split_text("Mr. Jones met Mrs. Smith. Ms. Lee left.", 280).unwrap(),
            ["Mr. Jones met Mrs. Smith.", "Ms. Lee left."]);
        assert_eq!(split_text("I met Mr. Then I left. XDr. Smith waited.", 280).unwrap(),
            ["I met Mr. Then I left.", "XDr.", "Smith waited."]);
        assert_eq!(split_text("Hello! World? Yes.", 280).unwrap(), ["Hello!", "World?", "Yes."]);
        assert_eq!(split_text("At 3:30 we left: the train arrived.", 280).unwrap(),
            ["At 3:30 we left:", "the train arrived."]);
        assert_eq!(split_text("Version 3.14 is ready. Next 2.0 works!", 280).unwrap(),
            ["Version 3.14 is ready.", "Next 2.0 works!"]);
        assert_eq!(split_text("First 12. Then 50. End.", 280).unwrap(),
            ["First 12.", "Then 50.", "End."]);
        assert_eq!(split_text("abcdefghij, klmnopqrstuvw", 16).unwrap(), ["abcdefghij,", "klmnopqrstuvw"]);
        let long = format!("{}😀{}", "a".repeat(279), "b".repeat(10));
        let chunks = split_text(&long, 280).unwrap();
        assert_eq!(chunks.concat(), long);
        assert!(chunks.iter().all(|chunk| chunk.is_char_boundary(chunk.len())));
        assert_eq!(["?", "!", ".", ";", ":", ",", "x"].map(boundary_pause_ms), [280, 240, 220, 160, 130, 90, 80]);
    }
}
