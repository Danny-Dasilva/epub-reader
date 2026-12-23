//! Short, UTF-8-safe excerpts around search matches.
use std::ops::Range;

/// Show up to `before` and `after` characters around a match, cut between words.
pub fn excerpt(text: &str, matched: &Range<usize>, before: usize, after: usize) -> Option<(String, Range<usize>)> {
    if matched.start >= matched.end || matched.end > text.len()
        || !text.is_char_boundary(matched.start) || !text.is_char_boundary(matched.end) { return None; }
    let (lead, tail) = (&text[..matched.start], &text[matched.end..]);
    let mut start = if before == 0 { matched.start } else {
        lead.char_indices().rev().nth(before - 1).map_or(0, |(i, _)| i)
    };
    let mut end = tail.char_indices().nth(after).map_or(text.len(), |(i, _)| matched.end + i);
    // Drop a word cut in half. Keep it when it is the only context, as in
    // languages written without spaces.
    if text[..start].chars().next_back().is_some_and(|c| !c.is_whitespace()) {
        if let Some((i, c)) = text[start..matched.start].char_indices().find(|(_, c)| c.is_whitespace()) {
            start += i + c.len_utf8();
        }
    }
    if text[end..].chars().next().is_some_and(|c| !c.is_whitespace()) {
        if let Some((i, _)) = text[matched.end..end].char_indices().rev().find(|(_, c)| c.is_whitespace()) {
            end = matched.end + i;
        }
    }
    let prefix = if start > 0 { "…" } else { "" };
    let suffix = if end < text.len() { "…" } else { "" };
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
        let (display, range) = excerpt(text, &(start..start + "мир".len()), 2, 2).unwrap();
        assert_eq!(display, "…мир 🚀…");
        assert_eq!(&display[range], "мир");
        assert!(excerpt(text, &(start + 1..start + 2), 30, 30).is_none());
    }
    #[test]
    fn excerpts_are_cut_between_words_when_there_are_spaces() {
        let text = "that communicates the what, why and how of empathy in human interaction.";
        let start = text.find("empathy").unwrap();
        let (display, range) = excerpt(text, &(start..start + 7), 24, 12).unwrap();
        assert_eq!(display, "…what, why and how of empathy in human…");
        assert_eq!(&display[range], "empathy");
        // Without spaces there is no better place to cut.
        assert_eq!(excerpt("一二三四五", &(6..9), 1, 1).unwrap().0, "…二三四…");
    }
    #[test]
    fn zero_context_and_short_text() {
        assert_eq!(excerpt("abcdef", &(2..4), 0, 0), Some(("…cd…".into(), 3..5)));
        assert_eq!(excerpt("abcd", &(1..3), 30, 30), Some(("abcd".into(), 1..3)));
    }
}
