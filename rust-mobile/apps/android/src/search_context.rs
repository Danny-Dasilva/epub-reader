//! Short, UTF-8-safe excerpts around search matches.
use std::ops::Range;

pub fn excerpt(text: &str, matched: &Range<usize>, context: usize) -> Option<(String, Range<usize>)> {
    if matched.start >= matched.end || matched.end > text.len()
        || !text.is_char_boundary(matched.start) || !text.is_char_boundary(matched.end) { return None; }
    let before = &text[..matched.start];
    let after = &text[matched.end..];
    let start = if context == 0 { matched.start } else {
        before.char_indices().rev().nth(context - 1).map_or(0, |(i, _)| i)
    };
    let end = after.char_indices().nth(context).map_or(text.len(), |(i, _)| matched.end + i);
    let prefix = if start > 0 { "..." } else { "" };
    let suffix = if end < text.len() { "..." } else { "" };
    let excerpt = format!("{prefix}{}{suffix}", &text[start..end]);
    let local_start = prefix.len() + matched.start - start;
    Some((excerpt, local_start..local_start + matched.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excerpt_preserves_multibyte_match_and_context() {
        let text = "one café мир 🚀 end";
        let start = text.find("мир").unwrap();
        let (display, range) = excerpt(text, &(start..start + "мир".len()), 2).unwrap();
        assert_eq!(display, "...é мир 🚀...");
        assert_eq!(&display[range], "мир");
        assert!(excerpt(text, &(start + 1..start + 2), 30).is_none());
    }
    #[test]
    fn zero_context_and_short_text() {
        assert_eq!(excerpt("abcdef", &(2..4), 0), Some(("...cd...".into(), 3..5)));
        assert_eq!(excerpt("abcd", &(1..3), 30), Some(("abcd".into(), 1..3)));
    }
}
