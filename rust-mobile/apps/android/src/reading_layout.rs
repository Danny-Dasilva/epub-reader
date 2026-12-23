//! Pure paragraph/image row planning for the Android reader.
//!
//! Global positions use the chapter's original single-space joined sentence
//! timeline, including a skipped synthetic title, matching audio highlights.
use reader_epub::{speech_cursor::first_title_is_duplicate, Chapter, ChapterImage};
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatRange {
    pub range: Range<usize>,
    pub kind: String,
}

#[derive(Debug)]
pub enum Row<'a> {
    Text {
        text: String,
        global_start: usize,
        formatting: Vec<FormatRange>,
        kind: Option<String>,
        level: Option<u8>,
        /// Columns of space before a line of preformatted text.
        indent: usize,
    },
    Image(&'a ChapterImage),
}

/// Reuse the actual selectable heading as the chapter title only when it is
/// the entire first visible row. Leading images and ambiguous blocks retain
/// their original order and the separate title.
pub fn merge_chapter_heading(chapter: &Chapter, rows: &[Row<'_>]) -> bool {
    first_title_is_duplicate(chapter)
        && matches!(rows.first(), Some(Row::Text { text, kind, .. })
            if kind.as_deref() == Some("heading") && text == &chapter.title)
}

/// Whether the chapter needs its name drawn above it. Its own first lines
/// often show the same heading, or are what an unnamed page is named after.
pub fn shows_own_name(chapter: &Chapter, name: &str) -> bool {
    let opening = name.trim_end_matches('…');
    first_title_is_duplicate(chapter) && (reader_epub::speech_cursor::title_heading(chapter).is_some()
        || chapter.sentences.get(1).is_some_and(|sentence| sentence.text.starts_with(opening)))
}

/// Opening a chapter from its start must show leading images as well as its
/// first visible text row. Resumes at later sentences use their own target.
pub fn initial_row_at_start(sentence_index: usize, row_count: usize) -> Option<usize> {
    (sentence_index == 0 && row_count != 0).then_some(0)
}

/// Offset to reveal for an original sentence index. A hidden synthetic title
/// redirects to the real heading without changing persisted progress indices.
pub fn target_offset(chapter: &Chapter, index: usize) -> Option<usize> {
    if index >= chapter.sentences.len() {
        return None;
    }
    let index = if index == 0 && first_title_is_duplicate(chapter) {
        1
    } else {
        index
    };
    Some(
        chapter
            .sentences
            .iter()
            .take(index)
            .map(|s| s.text.len() + 1)
            .sum(),
    )
}

/// Build the sentence-to-visible-row lookup once per chapter. Both sentence
/// offsets and text rows advance in reading order; images do not consume a
/// sentence offset. Empty or otherwise invisible sentences have no row.
pub fn sentence_rows(chapter: &Chapter, rows: &[Row<'_>]) -> Vec<Option<usize>> {
    let text_rows: Vec<_> = rows.iter().enumerate().filter_map(|(index, row)| match row {
        Row::Text { text, global_start, .. } => Some((*global_start, *global_start + text.len(), index)),
        Row::Image(_) => None,
    }).collect();
    let hide_title = first_title_is_duplicate(chapter);
    let mut row = 0;
    let mut offset = 0;
    chapter.sentences.iter().enumerate().map(|(index, sentence)| {
        let target = if hide_title && index == 0 { sentence.text.len() + 1 } else { offset };
        offset += sentence.text.len() + 1;
        while row < text_rows.len() && text_rows[row].1 <= target { row += 1; }
        text_rows.get(row).and_then(|&(start, end, index)|
            (start <= target && target < end).then_some(index))
    }).collect()
}

/// Visible sentence byte ranges relative to each text row; inter-sentence
/// spacing and synthetic duplicate headings are deliberately not clickable.
#[allow(dead_code)]
pub fn sentence_ranges(chapter: &Chapter, rows: &[Row<'_>]) -> Vec<Vec<(Range<usize>, usize)>> {
    let mut result = vec![Vec::new(); rows.len()];
    let row_indices = sentence_rows(chapter, rows);
    let hide_title = first_title_is_duplicate(chapter);
    let mut offset = 0usize;
    for (index, sentence) in chapter.sentences.iter().enumerate() {
        let end = offset + sentence.text.len();
        if !(hide_title && index == 0) {
            if let Some(row_index) = row_indices[index] {
                if let Row::Text { text, global_start, .. } = &rows[row_index] {
                    if let (Some(start), Some(end)) = (offset.checked_sub(*global_start), end.checked_sub(*global_start)) {
                        if start < end && end <= text.len()
                            && text.is_char_boundary(start) && text.is_char_boundary(end)
                        {
                            result[row_index].push((start..end, index));
                        }
                    }
                }
            }
        }
        offset = end + 1;
    }
    result
}

/// What a tap on part of a row's text does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Tap { Sentence(usize), Note(usize) }

/// Split a row's sentences around their note markers. A raised digit is far
/// smaller than a fingertip, so its target takes in its neighbours. `notes` are
/// in reading order, as positions in the row and what identifies each one.
#[allow(dead_code)]
pub fn tap_targets(text: &str, sentences: &[(Range<usize>, usize)], notes: &[(Range<usize>, usize)]) -> Vec<(Range<usize>, Tap)> {
    let mut targets: Vec<(Range<usize>, Tap)> = Vec::with_capacity(sentences.len() + notes.len() * 2);
    let mut reached = 0;
    for (index, (range, note)) in notes.iter().enumerate() {
        let start = text[..range.start].char_indices().rev().take(2).last().map_or(range.start, |(at, _)| at).max(reached);
        let limit = notes.get(index + 1).map_or(text.len(), |(next, _)| next.start);
        let end = text[range.end..].chars().next().map_or(range.end, |c| range.end + c.len_utf8()).min(limit);
        targets.push((start..end, Tap::Note(*note)));
        reached = end;
    }
    let marked = targets.len();
    let mut next = 0;
    for (range, sentence) in sentences {
        let mut from = range.start;
        while next < marked && targets[next].0.end <= from { next += 1; }
        for at in next..marked {
            let note = targets[at].0.clone();
            if note.start >= range.end { break; }
            if from < note.start { targets.push((from..note.start, Tap::Sentence(*sentence))); }
            from = from.max(note.end);
        }
        if from < range.end { targets.push((from..range.end, Tap::Sentence(*sentence))); }
    }
    targets
}

/// Room to leave before an indented line, in points. Deep nesting must still
/// leave most of a narrow screen for the text.
pub fn indent_width(columns: usize, text_size: f32) -> f32 {
    (columns as f32 * text_size * 0.5).min(120.)
}

/// The kind of a row that continues in the next one, without a paragraph's gap.
pub const LINE: &str = "line";

/// Whether a block that is not read aloud is a line of a listing, table or
/// index, rather than a paragraph of prose such as a note.
pub fn is_line(text: &str, formatting: &[FormatRange], kind: Option<&str>) -> bool {
    kind == Some("paragraph") && text.len() <= 160
        && formatting.iter().any(|format| format.kind == "quiet" && format.range == (0..text.len()))
        && (text.contains(" · ") || !text.ends_with(['.', '?', '!', '”', '"', ')']))
}

pub fn rows(chapter: &Chapter) -> Vec<Row<'_>> {
    let mut blocks = Vec::new();
    let mut text = String::new();
    let mut formats = Vec::new();
    let mut kind = None;
    let mut level = None;
    let mut block_start = 0;
    let indent = std::cell::Cell::new(0);
    let continues = std::cell::Cell::new(false);
    let mut global = 0;
    let hide_title = first_title_is_duplicate(chapter);
    // Images need not be stored in sentence order. Sort references stably so
    // each sentence consumes its images once, preserving the original order
    // of multiple images at the same position.
    let mut sorted_images: Vec<_> = chapter.images.iter()
        .filter(|image| image.sentence_index < chapter.sentences.len())
        .collect();
    sorted_images.sort_by_key(|image| image.sentence_index);
    let mut images = sorted_images.into_iter().peekable();
    let flush = |blocks: &mut Vec<Row<'_>>,
                 text: &mut String,
                 formats: &mut Vec<FormatRange>,
                 kind: &mut Option<String>,
                 level: &mut Option<u8>,
                 start| {
        if !text.is_empty() {
            let line = is_line(text, formats, kind.as_deref());
            if line || continues.get() {
                if let Some(Row::Text { text, formatting, kind, .. }) = blocks.last_mut() {
                    if continues.get() || is_line(text, formatting, kind.as_deref()) { *kind = Some(LINE.into()); }
                }
            }
            blocks.push(Row::Text {
                text: std::mem::take(text),
                global_start: start,
                formatting: std::mem::take(formats),
                kind: kind.take(),
                level: level.take(),
                indent: indent.take(),
            });
        }
    };
    for (index, sentence) in chapter.sentences.iter().enumerate() {
        let has_images = images.peek().is_some_and(|image| image.sentence_index == index);
        if has_images
            || sentence.is_block_start
            || (kind.is_some() && kind != sentence.block_type)
            || (!text.is_empty() && level != sentence.block_level)
        {
            flush(&mut blocks, &mut text, &mut formats, &mut kind, &mut level, block_start);
        }
        while images.peek().is_some_and(|image| image.sentence_index == index) {
            blocks.push(Row::Image(images.next().unwrap()));
        }
        if hide_title && index == 0 {
            global += sentence.text.len() + 1;
            continue;
        }
        if text.is_empty() {
            block_start = global;
            indent.set(chapter.indent(sentence));
            continues.set(chapter.continues_lines(sentence));
            kind = sentence.block_type.clone();
            level = sentence.block_level;
        } else {
            text.push(' ');
        }
        let relative = text.len();
        text.push_str(&sentence.text);
        if sentence.is_silent() && !sentence.text.is_empty() {
            formats.push(FormatRange { range: relative..text.len(), kind: "quiet".into() });
        }
        for f in &sentence.formatting {
            if f.start_index < f.end_index
                && f.end_index <= sentence.text.len()
                && sentence.text.is_char_boundary(f.start_index)
                && sentence.text.is_char_boundary(f.end_index)
            {
                formats.push(FormatRange {
                    range: relative + f.start_index..relative + f.end_index,
                    kind: f.kind.clone(),
                });
            }
        }
        global += sentence.text.len() + 1;
        if sentence.is_block_end {
            flush(&mut blocks, &mut text, &mut formats, &mut kind, &mut level, block_start);
        }
    }
    flush(&mut blocks, &mut text, &mut formats, &mut kind, &mut level, block_start);
    for image in chapter.images.iter()
        .filter(|image| image.sentence_index >= chapter.sentences.len()) {
        blocks.push(Row::Image(image));
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_that_are_not_read_aloud_close_up() {
        let quiet = |text: &str| Sentence { spoken: Some(String::new()), ..sentence(text, "paragraph", None, true, true) };
        let chapter = Chapter { id: "ch".into(), href: "ch.xhtml".into(), title: "Other".into(), sentences: vec![sentence("The table lists scores.", "paragraph", None, true, true), quiet("Name · Score"), quiet("Alice · 42"),
            sentence("After.", "paragraph", None, true, true), quiet("A note in full."), quiet("Another note.")],
            content: String::new(), plain_text: String::new(), images: vec![], linear: true };
        let kinds: Vec<_> = rows(&chapter).into_iter().filter_map(|row| match row { Row::Text { kind, .. } => kind, _ => None }).collect();
        assert_eq!(kinds, ["paragraph", "line", "paragraph", "paragraph", "paragraph", "paragraph"]);
    }

    #[test]
    fn note_markers_get_a_target_of_their_own() {
        use Tap::{Note, Sentence};
        let text = "One two¹ three.² Four.";
        let at = |part: &str| { let start = text.find(part).unwrap(); start..start + part.len() };
        let sentences = [(0..at("²").end, 3), (at("Four."), 4)];
        let targets = tap_targets(text, &sentences, &[(at("¹"), 7), (at("²"), 8)]);
        let named: Vec<_> = targets.iter().map(|(range, tap)| (&text[range.clone()], *tap)).collect();
        assert_eq!(named, [("wo¹ ", Note(7)), ("e.² ", Note(8)), ("One t", Sentence(3)), ("three"[..4].into(), Sentence(3)), ("Four.", Sentence(4))]);
        // Neighbouring markers keep their own targets, and none reaches past the row.
        let text = "¹²";
        assert_eq!(tap_targets(text, &[(0..4, 0)], &[(0..2, 1), (2..4, 2)]), [(0..2, Note(1)), (2..4, Note(2))]);
        assert_eq!(tap_targets("Plain.", &[(0..6, 5)], &[]), [(0..6, Sentence(5))]);
    }
    use reader_epub::Sentence;

    fn sentence(text: &str, kind: &str, level: Option<u8>, start: bool, end: bool) -> Sentence {
        Sentence { id: text.into(), chapter_id: "ch".into(), text: text.into(), start_index: 0,
            end_index: text.len(), formatting: vec![], block_type: Some(kind.into()),
            block_level: level, is_block_start: start, is_block_end: end , spoken: None}
    }

    #[test]
    fn preserves_heading_levels_and_sentence_offsets() {
        let chapter = Chapter { id: "ch".into(), href: "ch.xhtml".into(), title: "Other".into(),
            content: String::new(), plain_text: String::new(), images: vec![], linear: true,
            sentences: vec![sentence("Major", "heading", Some(1), true, true),
                sentence("Minor", "heading", Some(3), true, true),
                sentence("First.", "paragraph", None, true, false),
                sentence("Second.", "paragraph", None, false, true)] };
        let rows = rows(&chapter);
        assert!(matches!(&rows[0], Row::Text { text, level: Some(1), .. } if text == "Major"));
        assert!(matches!(&rows[1], Row::Text { text, level: Some(3), .. } if text == "Minor"));
        assert!(matches!(&rows[2], Row::Text { text, level: None, .. } if text == "First. Second."));
        assert_eq!(sentence_rows(&chapter, &rows), vec![Some(0), Some(1), Some(2), Some(2)]);
        assert_eq!(sentence_ranges(&chapter, &rows)[2], vec![(0..6, 2), (7..14, 3)]);
    }

    #[test]
    fn different_levels_do_not_merge_even_with_incomplete_block_flags() {
        let chapter = Chapter { id: "ch".into(), href: "ch.xhtml".into(), title: "Other".into(),
            content: String::new(), plain_text: String::new(), images: vec![], linear: true,
            sentences: vec![sentence("One", "heading", Some(1), false, false),
                sentence("Two", "heading", Some(2), false, false)] };
        let rows = rows(&chapter);
        assert_eq!(rows.len(), 2);
        assert_eq!(sentence_rows(&chapter, &rows), vec![Some(0), Some(1)]);
    }
}
