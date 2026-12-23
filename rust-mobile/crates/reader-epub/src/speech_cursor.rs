//! Lazy narration traversal over the shared book without cloning its text.
use crate::{Book, Chapter};
use std::ops::Range;

/// Earlier EPUB and web imports prepend a synthetic title even when the book
/// already starts with the same heading. Keep both stored sentences and their
/// offsets, but avoid speaking the synthetic copy in that unambiguous case.
/// True only for the synthetic title immediately followed by the same real
/// heading. Display clients may hide the synthetic copy while retaining source
/// offsets and the real heading; ambiguous cases remain unchanged.
///
/// A short line such as "Chapter 6" may stand between the two.
///
/// A title that is only a numbered filename, such as "00.front matter", is
/// hidden in the same way: it is not part of the book's text.
pub fn first_title_is_duplicate(chapter: &Chapter) -> bool {
    let [first, second, ..] = chapter.sentences.as_slice() else {
        return false;
    };
    let title = chapter.title.as_str();
    let body = super::title_prefix(title).len();
    if first.block_type.is_none() && first.start_index == 0 && second.start_index == body
        && title.starts_with(|c: char| c.is_ascii_digit()) && super::numbered_filename_title(title, &chapter.href) {
        return true;
    }
    !title.is_empty()
        && first.start_index == 0
        && first.block_type.is_none()
        && (first.text == super::title_prefix(title).trim_end()
            || first.text == format!("{title}."))
        && title_heading(chapter).is_some_and(|heading| {
            let heading = &chapter.sentences[heading];
            heading.start_index <= body + 1 || heading.start_index - body <= 40
        })
}

/// The heading near the top of the chapter that repeats its title.
pub fn title_heading(chapter: &Chapter) -> Option<usize> {
    chapter.sentences.iter().enumerate().skip(1).take(3).find(|(_, sentence)| sentence.block_type.as_deref() == Some("heading")
        && sentence.is_block_start && (sentence.text == chapter.title
            // A note marker on the heading is not part of the title.
            || (sentence.spoken.is_some() && super::clean(&sentence.without_markers()) == chapter.title))).map(|(index, _)| index)
}

/// Check a stored sentence without constructing a cursor or scanning the
/// preceding text for byte offsets. Explicitly opened supplementary chapters
/// use the same within-chapter rule as linear chapters.
pub fn is_spoken_sentence(chapter: &Chapter, sentence: usize) -> bool {
    chapter.sentences.get(sentence).is_some_and(|sentence| !sentence.is_silent())
        && (sentence != 0 || !first_title_is_duplicate(chapter))
}

/// Just past the last sentence that is read out. Notes often close a chapter.
pub fn spoken_end(chapter: &Chapter) -> usize {
    chapter.sentences.iter().rposition(|sentence| !sentence.is_silent()).map_or(chapter.sentences.len(), |last| last + 1)
}

/// A spoken sentence followed immediately by another one in the same paragraph.
pub fn continues_paragraph(chapter: &Chapter, sentence: usize) -> bool {
    let Some([current, next, ..]) = chapter.sentences.get(sentence..) else { return false; };
    current.block_type.as_deref() == Some("paragraph")
        && next.block_type.as_deref() == Some("paragraph")
        && !current.is_block_end && !next.is_block_start
        && is_spoken_sentence(chapter, sentence + 1)
}

/// First spoken sentence at or after a stored index in this chapter, without
/// computing byte offsets or advancing into a later chapter.
pub fn next_spoken_sentence_in_chapter(chapter: &Chapter, start: usize) -> Option<usize> {
    (start..chapter.sentences.len()).find(|&sentence| is_spoken_sentence(chapter, sentence))
}

/// Step through the same visible sentences and chapters as the reading view.
/// Manual navigation includes supplementary chapters. A stored duplicate
/// title represents the first visible sentence when deciding where to step.
pub fn adjacent_reading_sentence(
    book: &Book,
    chapter: usize,
    sentence: usize,
    forward: bool,
) -> Option<(usize, usize)> {
    let current = book.chapters.get(chapter)?;
    let count = current.sentences.len();
    let selected = sentence.min(count.saturating_sub(1));
    let first = usize::from(selected <= 1 && first_title_is_duplicate(current));
    let selected = selected.max(first);
    if forward {
        if let Some(next) = next_spoken_sentence_in_chapter(current, selected + 1) {
            return Some((chapter, next));
        }
        return book.chapters.iter().enumerate().skip(chapter + 1).find_map(|(index, item)| {
            next_spoken_sentence_in_chapter(item, 0).map(|sentence| (index, sentence))
        });
    }
    let last_spoken = |item: &Chapter, end: usize| (0..end).rev().find(|&sentence| is_spoken_sentence(item, sentence));
    last_spoken(current, selected).map(|sentence| (chapter, sentence)).or_else(||
        book.chapters[..chapter].iter().enumerate().rev().find_map(|(index, item)|
            last_spoken(item, item.sentences.len()).map(|sentence| (index, sentence))))
}

/// Sentence counts for the same traversal used by narration. The explicitly
/// selected chapter is included even when non-linear; later non-linear
/// chapters are skipped. `before` is a stored sentence index, not a spoken
/// sentence count, so a duplicate synthetic title is excluded from estimates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeechCounts {
    pub chapter_before: usize,
    pub chapter_total: usize,
    pub book_remaining: usize,
}

pub fn chapter_speech_counts(chapter: &Chapter, before: usize) -> (usize, usize) {
    let title = usize::from(first_title_is_duplicate(chapter));
    let spoken = |end: usize| chapter.sentences.iter().take(end).skip(title).filter(|sentence| !sentence.is_silent()).count();
    (spoken(before), spoken(chapter.sentences.len()))
}

pub fn speech_counts(book: &Book, chapter_index: usize, before: usize) -> Option<SpeechCounts> {
    let chapter = book.chapters.get(chapter_index)?;
    let (chapter_before, chapter_total) = chapter_speech_counts(chapter, before);
    let book_remaining = book.chapters.iter().skip(chapter_index + 1)
        .filter(|chapter| chapter.linear)
        .fold(chapter_total - chapter_before, |remaining, chapter| {
            remaining.saturating_add(chapter_speech_counts(chapter, 0).1)
        });
    Some(SpeechCounts { chapter_before, chapter_total, book_remaining })
}

/// Immutable per-book index for querying the same counts during frequent UI
/// redraws. Later-chapter totals are computed once rather than scanning every
/// remaining chapter on each word-highlight frame.
pub struct SpeechIndex { chapters: Vec<SpeechIndexChapter>, book_total: usize }

struct SpeechIndexChapter {
    /// Spoken sentences before each stored index, ending with the total.
    spoken: std::sync::Arc<[u32]>,
    total: usize,
    later_linear: usize,
    earlier_all: usize,
    text_bytes: Option<Vec<usize>>,
    later_linear_text_bytes: usize,
}

impl SpeechIndexChapter {
    fn before(&self, sentence: usize) -> usize { self.spoken[sentence.min(self.spoken.len() - 1)] as usize }
}

impl SpeechIndex {
    pub fn new(book: &Book) -> Self {
        Self::build(book, false)
    }

    pub fn with_text_sizes(book: &Book) -> Self {
        Self::build(book, true)
    }

    fn build(book: &Book, index_text: bool) -> Self {
        let mut later_linear = 0usize;
        let mut later_linear_text_bytes = 0usize;
        let mut chapters = Vec::with_capacity(book.chapters.len());
        for chapter in book.chapters.iter().rev() {
            let title = usize::from(first_title_is_duplicate(chapter));
            let mut spoken = Vec::with_capacity(chapter.sentences.len() + 1);
            let mut text_bytes = index_text.then(|| Vec::with_capacity(chapter.sentences.len() + 1));
            let (mut count, mut bytes) = (0u32, 0usize);
            for (index, sentence) in chapter.sentences.iter().enumerate() {
                spoken.push(count);
                if let Some(prefixes) = &mut text_bytes { prefixes.push(bytes); }
                if index >= title && !sentence.is_silent() {
                    count += 1;
                    bytes = bytes.saturating_add(sentence.text.len());
                }
            }
            spoken.push(count);
            if let Some(prefixes) = &mut text_bytes { prefixes.push(bytes); }
            let total = count as usize;
            let chapter_text_bytes = text_bytes.as_ref().and_then(|prefixes| prefixes.last()).copied().unwrap_or(0);
            chapters.push(SpeechIndexChapter { spoken: spoken.into(), total, later_linear, earlier_all: 0, text_bytes, later_linear_text_bytes });
            if chapter.linear {
                later_linear = later_linear.saturating_add(total);
                later_linear_text_bytes = later_linear_text_bytes.saturating_add(chapter_text_bytes);
            }
        }
        chapters.reverse();
        let mut book_total = 0usize;
        for chapter in &mut chapters {
            chapter.earlier_all = book_total;
            book_total = book_total.saturating_add(chapter.total);
        }
        Self { chapters, book_total }
    }

    /// How many sentences are read out before each stored one, and in total at the
    /// end. `None` when the chapter has nothing to read.
    pub fn spoken_before(&self, chapter: usize) -> Option<std::sync::Arc<[u32]>> {
        self.chapters.get(chapter).filter(|chapter| chapter.total > 0).map(|chapter| chapter.spoken.clone())
    }

    /// Length of spoken text in stored sentence coordinates.
    pub fn text_bytes(&self, chapter: usize, range: Range<usize>) -> Option<usize> {
        let chapter = self.chapters.get(chapter)?;
        let prefixes = chapter.text_bytes.as_ref()?;
        let start = range.start.min(prefixes.len() - 1);
        let end = range.end.min(prefixes.len() - 1);
        Some(prefixes[end].saturating_sub(prefixes[start]))
    }

    pub fn later_linear_text_bytes(&self, chapter: usize) -> Option<usize> {
        let chapter = self.chapters.get(chapter)?;
        chapter.text_bytes.as_ref().map(|_| chapter.later_linear_text_bytes)
    }

    pub fn counts(&self, chapter: usize, before: usize) -> Option<SpeechCounts> {
        let chapter = self.chapters.get(chapter)?;
        let chapter_before = chapter.before(before);
        Some(SpeechCounts {
            chapter_before,
            chapter_total: chapter.total,
            book_remaining: (chapter.total - chapter_before).saturating_add(chapter.later_linear),
        })
    }

    /// Visible sentence position across every chapter, including explicitly
    /// selectable non-linear chapters. Hidden duplicate titles are excluded.
    pub fn book_position(&self, chapter: usize, before: usize) -> Option<(usize, usize)> {
        let chapter = self.chapters.get(chapter)?;
        let chapter_before = chapter.before(before);
        Some((chapter.earlier_all.saturating_add(chapter_before).min(self.book_total), self.book_total))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct SpeechSentence<'a> {
    pub text: &'a str,
    /// UTF-8 byte offset in the chapter's sentence text joined with single spaces.
    pub source_offset: usize,
    pub chapter: usize,
    pub sentence: usize,
}

/// Random access to the spoken entries of one chapter. Precomputing the
/// joined-text offsets avoids rescanning its prefix for every preload ticket.
pub struct ChapterSpeechLookup<'a> {
    chapter: &'a Chapter,
    chapter_index: usize,
    starts: Vec<usize>,
    skip_title: bool,
}

impl<'a> ChapterSpeechLookup<'a> {
    pub fn new(book: &'a Book, chapter_index: usize) -> Option<Self> {
        let chapter = book.chapters.get(chapter_index)?;
        let mut offset = 0usize;
        let starts = chapter.sentences.iter().map(|sentence| {
            let start = offset;
            offset = offset.saturating_add(sentence.text.len()).saturating_add(1);
            start
        }).collect();
        Some(Self { chapter, chapter_index, starts, skip_title: first_title_is_duplicate(chapter) })
    }

    /// Unlike `SpeechCursor`, an out-of-range or skipped sentence does not
    /// advance into the next item; callers can safely reject that ticket.
    pub fn get(&self, sentence: usize) -> Option<SpeechSentence<'a>> {
        if sentence == 0 && self.skip_title { return None; }
        let text = self.chapter.sentences.get(sentence).filter(|sentence| !sentence.is_silent())?.spoken();
        Some(SpeechSentence { text, source_offset: *self.starts.get(sentence)?,
            chapter: self.chapter_index, sentence })
    }
}

pub struct SpeechCursor<'a> {
    book: &'a Book,
    chapter: usize,
    sentence: usize,
    source_offset: usize,
    start_chapter: usize,
}

impl<'a> SpeechCursor<'a> {
    pub fn new(book: &'a Book, chapter: usize, sentence: usize) -> Self {
        // Starting in the middle of a chapter must still include the skipped
        // sentences in source offsets. Out-of-range sentences skip the chapter,
        // matching the old playback queue behavior.
        let source_offset = book
            .chapters
            .get(chapter)
            .map(|c| {
                c.sentences
                    .iter()
                    .take(sentence)
                    .map(|s| s.text.len() + 1)
                    .sum()
            })
            .unwrap_or(0);
        Self {
            book,
            chapter,
            sentence,
            source_offset,
            start_chapter: chapter,
        }
    }
}

impl<'a> Iterator for SpeechCursor<'a> {
    type Item = SpeechSentence<'a>;
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let chapter = self.book.chapters.get(self.chapter)?;
            // An explicitly selected non-linear chapter is readable, but
            // supplementary items are excluded from automatic continuation.
            if self.chapter != self.start_chapter && !chapter.linear {
                self.chapter += 1;
                self.sentence = 0;
                self.source_offset = 0;
                continue;
            }
            if let Some(sentence) = chapter.sentences.get(self.sentence) {
                if !is_spoken_sentence(chapter, self.sentence) {
                    self.source_offset += sentence.text.len() + 1;
                    self.sentence += 1;
                    continue;
                }
                let item = SpeechSentence {
                    text: sentence.spoken(),
                    source_offset: self.source_offset,
                    chapter: self.chapter,
                    sentence: self.sentence,
                };
                self.source_offset += sentence.text.len() + 1;
                self.sentence += 1;
                return Some(item);
            }
            self.chapter += 1;
            self.sentence = 0;
            self.source_offset = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Chapter, Sentence};
    fn sentence(text: &str) -> Sentence {
        Sentence {
            id: String::new(),
            chapter_id: String::new(),
            text: text.into(),
            start_index: 0,
            end_index: 0,
            formatting: vec![],
            block_type: None,
            block_level: None,
            is_block_start: false,
            is_block_end: false, spoken: None,
        }
    }
    fn chapter(sentences: &[&str]) -> Chapter {
        Chapter {
            id: String::new(),
            href: String::new(),
            title: String::new(),
            content: String::new(),
            plain_text: String::new(),
            sentences: sentences.iter().map(|s| sentence(s)).collect(),
            images: vec![],
            linear: true,
        }
    }
    #[test]
    fn skips_supplementary_chapters_after_explicit_start_but_keeps_them_directly_readable() {
        let mut book = book();
        book.chapters = vec![chapter(&["main one"]), chapter(&["notes"]), chapter(&["main two"]), chapter(&["appendix"])];
        book.chapters[1].linear = false;
        book.chapters[3].linear = false;
        let collect = |chapter| SpeechCursor::new(&book, chapter, 0).map(|s| (s.chapter, s.text)).collect::<Vec<_>>();
        assert_eq!(collect(0), [(0, "main one"), (2, "main two")]);
        assert_eq!(collect(1), [(1, "notes"), (2, "main two")]);
        assert_eq!(collect(2), [(2, "main two")]);
        assert_eq!(collect(3), [(3, "appendix")]);
        // Automatic narration ends at chapter 2, but the visible book
        // position still includes the later supplementary appendix.
        let index = SpeechIndex::new(&book);
        assert_eq!(index.counts(2, 1).unwrap().book_remaining, 0);
        assert_eq!(index.book_position(2, 1), Some((3, 4)));
        assert_eq!(index.book_position(3, 1), Some((4, 4)));
        assert_eq!(book.first_linear_chapter(), 0);
        book.chapters[0].linear = false;
        assert_eq!(book.first_linear_chapter(), 2);
        book.chapters[2].linear = false;
        assert_eq!(book.first_linear_chapter(), 0);
    }

    #[test]
    fn manual_stepping_uses_visible_headings_and_supplementary_chapters() {
        let mut opening = chapter(&["Opening.", "Opening", "First sentence."]);
        opening.title = "Opening".into();
        opening.plain_text = "Opening.\n\nOpening\n\nFirst sentence.".into();
        opening.sentences[1].block_type = Some("heading".into());
        opening.sentences[1].is_block_start = true;
        let mut notes = chapter(&["Supplementary notes."]);
        notes.linear = false;
        let mut book = book();
        book.chapters = vec![opening, chapter(&[]), notes, chapter(&["Following chapter."])];

        assert!(first_title_is_duplicate(&book.chapters[0]));
        assert_eq!(adjacent_reading_sentence(&book, 0, 0, true), Some((0, 2)));
        assert_eq!(adjacent_reading_sentence(&book, 0, 0, false), None);
        assert_eq!(adjacent_reading_sentence(&book, 0, 2, true), Some((2, 0)));
        assert_eq!(adjacent_reading_sentence(&book, 2, 0, false), Some((0, 2)));
        assert_eq!(adjacent_reading_sentence(&book, 2, 0, true), Some((3, 0)));
        assert_eq!(adjacent_reading_sentence(&book, 3, 0, false), Some((2, 0)));
        assert_eq!(adjacent_reading_sentence(&book, 3, 0, true), None);
        assert_eq!(SpeechCursor::new(&book, 0, 3).next().unwrap().chapter, 3);
    }
    fn book() -> Book {
        Book {
            navigation: Default::default(),
            unreadable_chapters: 0,
            id: String::new(),
            title: String::new(),
            author: String::new(),
            cover: None,
            chapters: vec![
                chapter(&["Café.", "Second!", "Third."]),
                chapter(&[]),
                chapter(&["新", "Done."]),
            ],
            toc: vec![],
        }
    }
    #[test]
    fn mid_chapter_resume_preserves_utf8_offsets_and_skips_empty_chapters() {
        let book = book();
        let items: Vec<_> = SpeechCursor::new(&book, 0, 1).collect();
        assert_eq!(
            items,
            vec![
                SpeechSentence {
                    text: "Second!",
                    source_offset: 7,
                    chapter: 0,
                    sentence: 1
                },
                SpeechSentence {
                    text: "Third.",
                    source_offset: 15,
                    chapter: 0,
                    sentence: 2
                },
                SpeechSentence {
                    text: "新",
                    source_offset: 0,
                    chapter: 2,
                    sentence: 0
                },
                SpeechSentence {
                    text: "Done.",
                    source_offset: 4,
                    chapter: 2,
                    sentence: 1
                },
            ]
        );
        assert!(std::ptr::eq(
            items[0].text.as_ptr(),
            book.chapters[0].sentences[1].text.as_ptr()
        ));
    }

    #[test]
    fn visible_book_position_clamps_empty_and_stale_chapter_positions() {
        let mut book = book();
        let index = SpeechIndex::new(&book);
        assert_eq!(index.book_position(1, usize::MAX), Some((3, 5)));
        assert_eq!(index.book_position(2, usize::MAX), Some((5, 5)));
        book.chapters.clear();
        assert_eq!(SpeechIndex::new(&book).book_position(0, 0), None);
    }
    #[test]
    fn out_of_range_resume_and_end_match_old_queue() {
        let book = book();
        let items: Vec<_> = SpeechCursor::new(&book, 0, 99).collect();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].chapter, 2);
        assert_eq!(items[0].source_offset, 0);
        assert_eq!(SpeechCursor::new(&book, 3, 0).count(), 0);
        assert_eq!(SpeechCursor::new(&book, 2, 2).count(), 0);
    }

    #[test]
    fn only_skips_a_confirmed_initial_heading_not_repeated_prose() {
        let mut book = book();
        let c = &mut book.chapters[0];
        c.title = "Hello.".into();
        c.plain_text = "Hello. More".into();
        c.sentences = vec![sentence("Hello.."), sentence("Hello."), sentence("More")];
        c.sentences[1].block_type = Some("heading".into());
        c.sentences[1].is_block_start = true;
        assert!(first_title_is_duplicate(c)); // Legacy web prefix has an extra period.
        assert_eq!(SpeechCursor::new(&book, 0, 0).next().unwrap().sentence, 1);
        book.chapters[0].sentences[1].block_type = Some("paragraph".into());
        assert!(!first_title_is_duplicate(&book.chapters[0]));
        assert_eq!(SpeechCursor::new(&book, 0, 0).next().unwrap().sentence, 0);
    }

    #[test]
    fn direct_spoken_check_matches_cursor_for_titles_and_supplementary_chapters() {
        let mut book = book();
        let chapter = &mut book.chapters[0];
        chapter.title = "Hello.".into();
        chapter.plain_text = "Hello. More".into();
        chapter.sentences = vec![sentence("Hello.."), sentence("Hello."), sentence("More")];
        chapter.sentences[1].block_type = Some("heading".into());
        chapter.sentences[1].is_block_start = true;
        for chapter_index in 0..book.chapters.len() {
            let chapter = &book.chapters[chapter_index];
            for index in 0..=chapter.sentences.len() {
                let mut cursor = SpeechCursor::new(&book, chapter_index, index);
                let first = cursor.next().filter(|item| item.chapter == chapter_index).map(|item| item.sentence);
                let second = first.and_then(|_| cursor.next().filter(|item| item.chapter == chapter_index).map(|item| item.sentence));
                let direct = next_spoken_sentence_in_chapter(chapter, index);
                let direct_second = direct.and_then(|first| first.checked_add(1))
                    .and_then(|next| next_spoken_sentence_in_chapter(chapter, next));
                assert_eq!((direct, direct_second), (first, second), "chapter {chapter_index}, start {index}");
                let cursor_matches = first == Some(index);
                assert_eq!(is_spoken_sentence(chapter, index), cursor_matches, "chapter {chapter_index}, sentence {index}");
            }
            assert_eq!(next_spoken_sentence_in_chapter(chapter, usize::MAX), None);
        }
    }

    #[test]
    fn pause_eligibility_preserves_paragraph_breaks_and_chapter_ends() {
        let mut chapter = chapter(&["First.", "Second.", "Third."]);
        for sentence in &mut chapter.sentences { sentence.block_type = Some("paragraph".into()); }
        assert!(continues_paragraph(&chapter, 0));
        chapter.sentences[1].is_block_end = true;
        chapter.sentences[2].is_block_start = true;
        assert!(!continues_paragraph(&chapter, 1));
        assert!(!continues_paragraph(&chapter, 2));
        assert!(!continues_paragraph(&chapter, usize::MAX));
        chapter.sentences[1].block_type = Some("heading".into());
        assert!(!continues_paragraph(&chapter, 0));
    }

    #[test]
    fn chapter_lookup_matches_cursor_offsets_and_skip_rules() {
        let mut book = book();
        let c = &mut book.chapters[0];
        c.title = "Café".into();
        c.plain_text = "Café chapter".into();
        c.sentences = vec![sentence("Café."), sentence("Café"), sentence("新"), sentence("Done.")];
        c.sentences[1].block_type = Some("heading".into());
        c.sentences[1].is_block_start = true;
        book.chapters[2].linear = false;
        for chapter in 0..book.chapters.len() {
            let lookup = ChapterSpeechLookup::new(&book, chapter).unwrap();
            for sentence in 0..=book.chapters[chapter].sentences.len() {
                let expected = SpeechCursor::new(&book, chapter, sentence).next()
                    .filter(|item| item.chapter == chapter && item.sentence == sentence);
                assert_eq!(lookup.get(sentence), expected, "chapter {chapter}, sentence {sentence}");
            }
        }
        assert!(ChapterSpeechLookup::new(&book, book.chapters.len()).is_none());
        book.chapters[0].sentences[1].block_type = Some("paragraph".into());
        let lookup = ChapterSpeechLookup::new(&book, 0).unwrap();
        assert_eq!(lookup.get(0), SpeechCursor::new(&book, 0, 0).next());
    }

    #[test]
    fn speech_estimates_match_cursor_with_duplicate_and_supplementary_chapters() {
        let mut book = book();
        let c = &mut book.chapters[0];
        c.title = "Hello.".into();
        c.plain_text = "Hello. More".into();
        c.sentences = vec![sentence("Hello.."), sentence("Hello."), sentence("More")];
        c.sentences[1].block_type = Some("heading".into());
        c.sentences[1].is_block_start = true;
        book.chapters[1] = chapter(&["supplementary"]);
        book.chapters[1].linear = false;
        let index = SpeechIndex::with_text_sizes(&book);
        for chapter in 0..book.chapters.len() {
            for before in 0..=book.chapters[chapter].sentences.len() + 1 {
                let counts = speech_counts(&book, chapter, before).unwrap();
                assert_eq!(index.counts(chapter, before), Some(counts));
                let spoken: Vec<_> = SpeechCursor::new(&book, chapter, before).collect();
                assert_eq!(counts.book_remaining, spoken.len());
                assert_eq!(counts.chapter_total - counts.chapter_before,
                    spoken.iter().filter(|item| item.chapter == chapter).count());
                let chapter_bytes = index.text_bytes(chapter, before..usize::MAX).unwrap();
                assert_eq!(chapter_bytes, spoken.iter().filter(|item| item.chapter == chapter)
                    .map(|item| item.text.len()).sum::<usize>());
                assert_eq!(chapter_bytes + index.later_linear_text_bytes(chapter).unwrap(),
                    spoken.iter().map(|item| item.text.len()).sum::<usize>());
            }
        }
        assert_eq!(speech_counts(&book, 0, 0), Some(SpeechCounts {
            chapter_before: 0, chapter_total: 2, book_remaining: 4,
        }));
        assert_eq!(speech_counts(&book, 1, 0).unwrap().book_remaining, 3);
        assert_eq!(speech_counts(&book, 3, 0), None);
        assert_eq!(index.counts(3, 0), None);
        assert_eq!(index.book_position(0, 0), Some((0, 5)));
        assert_eq!(index.book_position(0, 2), Some((1, 5)));
        assert_eq!(index.book_position(1, 0), Some((2, 5)));
        assert_eq!(index.book_position(2, usize::MAX), Some((5, 5)));
        assert_eq!(index.book_position(3, 0), None);
    }
}
