//! Explicit, opt-in rewrite for standalone English chapter headings.
use crate::transcript::{normalize_with_source_ranges, SpokenWord};
use std::ops::Range;

/// Only a whole heading block or the parser's matching synthetic first title
/// is eligible. A matching sentence in ordinary prose is not enough.
pub fn is_heading_context(
    text: &str,
    index: usize,
    chapter_title: &str,
    block_type: Option<&str>,
    is_block_start: bool,
    is_block_end: bool,
) -> bool {
    (block_type == Some("heading") && is_block_start && is_block_end)
        || (index == 0
            && block_type.is_none()
            && (text == chapter_title || text.strip_suffix('.') == Some(chapter_title)))
}

pub fn rewrite_chapter_heading(text: &str) -> Result<(String, Vec<SpokenWord>), String> {
    const SMALL: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = [
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let rest = text
        .strip_prefix("Chapter ")
        .ok_or("expected Chapter followed by a number")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0
        || digits > 2
        || (digits > 1 && rest.starts_with('0'))
        || !matches!(&rest[digits..], "" | "." | "!" | "?")
    {
        return Err("only standalone chapter headings numbered 1 through 99 are supported".into());
    }
    let n = rest[..digits]
        .parse::<usize>()
        .map_err(|_| "invalid chapter number")?;
    if n == 0 {
        return Err("chapter zero is unsupported".into());
    }
    let spelling = if n < 20 {
        SMALL[n].to_owned()
    } else if n % 10 == 0 {
        TENS[n / 10].to_owned()
    } else {
        format!("{} {}", TENS[n / 10], SMALL[n % 10])
    };
    let original_number = 8..8 + digits;
    let replacement = 8..8 + spelling.len();
    let tts_text = format!("Chapter {spelling}{}", &rest[digits..]);
    let words = normalize_with_source_ranges(&tts_text)?
        .into_iter()
        .map(|word| {
            let Range { start, end } = word.source;
            let source = if end <= replacement.start {
                start..end
            } else if start >= replacement.end {
                original_number.end + start - replacement.end
                    ..original_number.end + end - replacement.end
            } else if start >= replacement.start && end <= replacement.end {
                original_number.clone()
            } else {
                return Err("normalizer source crosses rewrite boundary".to_string());
            };
            Ok(SpokenWord {
                spoken: word.spoken,
                source,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok((tts_text, words))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spelled_words_share_exact_original_number_range() {
        let (tts, words) = rewrite_chapter_heading("Chapter 42.").unwrap();
        assert_eq!(tts, "Chapter forty two.");
        assert_eq!(
            words
                .iter()
                .map(|w| (&*w.spoken, w.source.clone()))
                .collect::<Vec<_>>(),
            [("chapter", 0..7), ("forty", 8..10), ("two", 8..10)]
        );
        assert_eq!(rewrite_chapter_heading("Chapter 1").unwrap().0, "Chapter one");
        assert_eq!(
            rewrite_chapter_heading("Chapter 19!").unwrap().0,
            "Chapter nineteen!"
        );
        assert_eq!(
            rewrite_chapter_heading("Chapter 90?").unwrap().0,
            "Chapter ninety?"
        );
    }
    #[test]
    fn ambiguous_and_out_of_scope_inputs_fail_closed() {
        for text in [
            "Chapter 0",
            "Chapter 01",
            "Chapter 100",
            "chapter 12",
            "Chapter 12: A Name",
            "Chapter 12.5",
            "It costs $12",
            "Chapter 1 2",
            "Chapter １２",
        ] {
            assert!(rewrite_chapter_heading(text).is_err(), "{text}");
        }
    }

    #[test]
    fn only_whole_headings_or_matching_synthetic_title_are_eligible() {
        assert!(is_heading_context("Chapter 42", 1, "Chapter 42", Some("heading"), true, true));
        assert!(is_heading_context("Chapter 42.", 0, "Chapter 42", None, false, false));
        assert!(!is_heading_context("Chapter 42.", 1, "Chapter 42", Some("paragraph"), true, true));
        assert!(!is_heading_context("Chapter 42.", 1, "Chapter 42", Some("heading"), true, false));
        assert!(!is_heading_context("Chapter 42.", 0, "Chapter 43", None, false, false));
    }

    #[test]
    fn every_supported_number_maps_to_the_exact_source_and_spoken_text() {
        for number in 1..=99 {
            let source = format!("Chapter {number}.");
            let (speech, mapped) = rewrite_chapter_heading(&source).unwrap();
            let normalized = normalize_with_source_ranges(&speech).unwrap();
            assert_eq!(mapped.iter().map(|w| &w.spoken).collect::<Vec<_>>(),
                normalized.iter().map(|w| &w.spoken).collect::<Vec<_>>());
            assert_eq!(&source[mapped[0].source.clone()], "Chapter");
            assert!(mapped[1..].iter().all(|w| &source[w.source.clone()] == number.to_string()));
        }
    }
}

