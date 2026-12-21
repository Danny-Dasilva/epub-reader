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

pub fn rows(chapter: &Chapter) -> Vec<Row<'_>> {
    let mut blocks = Vec::new();
    let mut text = String::new();
    let mut formats = Vec::new();
    let mut kind = None;
    let mut level = None;
    let mut block_start = 0;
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
            blocks.push(Row::Text {
                text: std::mem::take(text),
                global_start: start,
                formatting: std::mem::take(formats),
                kind: kind.take(),
                level: level.take(),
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
            kind = sentence.block_type.clone();
            level = sentence.block_level;
        } else {
            text.push(' ');
        }
        let relative = text.len();
        text.push_str(&sentence.text);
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
    use reader_epub::Sentence;

    fn sentence(text: &str, kind: &str, level: Option<u8>, start: bool, end: bool) -> Sentence {
        Sentence { id: text.into(), chapter_id: "ch".into(), text: text.into(), start_index: 0,
            end_index: text.len(), formatting: vec![], block_type: Some(kind.into()),
            block_level: level, is_block_start: start, is_block_end: end }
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
