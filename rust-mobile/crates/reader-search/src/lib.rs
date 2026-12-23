//! Reusable per-book substring search with UTF-8 source offsets.

use reader_epub::Book;
use std::ops::Range;

/// The web reader measures input length in UTF-16 code units. Keep its
/// two-unit minimum while rejecting whitespace-only input before searching.
pub fn is_searchable(query: &str) -> bool {
    query.trim().encode_utf16().take(2).count() >= 2
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub chapter_index: usize,
    pub sentence_index: usize,
    pub sentence_id: String,
    /// Estimated book page using the web reader's 250-word convention.
    pub page_number: usize,
    /// Range in the original sentence, not in the lowercased index.
    pub bytes: Range<usize>,
}

struct Haystack {
    // ASCII lowercasing preserves byte offsets, so no source copy is needed.
    // Non-ASCII may expand or change byte lengths and still needs mapping.
    original: Option<String>,
    lowered: String,
}

impl Haystack {
    fn new(text: &str) -> Self {
        let lowered = if text.is_ascii() {
            text.to_ascii_lowercase()
        } else {
            let contextual = text.to_lowercase();
            let per_char: String = text.chars().flat_map(char::to_lowercase).collect();
            // Contextual lowercase can select a different character
            // (e.g. Greek final sigma); mapping is valid when lengths match.
            if contextual.len() == per_char.len() { contextual } else { per_char }
        };
        Self { original: (!text.is_ascii()).then(|| text.to_owned()), lowered }
    }

    fn hits<'a>(&'a self, query: &'a str) -> Hits<'a> {
        Hits { lowered: &self.lowered, query, offset: 0, mapper: self.original.as_deref().map(OriginalRangeMapper::new) }
    }
}

/// Overlapping matches in one text, as ranges of the original.
struct Hits<'a> { lowered: &'a str, query: &'a str, offset: usize, mapper: Option<OriginalRangeMapper<'a>> }

impl Hits<'_> {
    fn done(&self) -> bool { self.offset >= self.lowered.len() }
}

impl Iterator for Hits<'_> {
    type Item = Range<usize>;
    fn next(&mut self) -> Option<Range<usize>> {
        let start = self.offset + self.lowered.get(self.offset..)?.find(self.query)?;
        let end = start + self.query.len();
        self.offset = start + self.lowered[start..].chars().next()?.len_utf8();
        Some(self.mapper.as_mut().map_or(start..end, |mapper| mapper.range(start, end)))
    }
}

struct Unmarked {
    text: Haystack,
    /// Where each piece left out was, and its length, in reading order.
    cuts: Vec<(usize, usize)>,
}

impl Unmarked {
    fn new(sentence: &reader_epub::Sentence) -> Option<Box<Self>> {
        let source = &sentence.text;
        let mut marks: Vec<_> = sentence.formatting.iter().filter(|span| span.kind == reader_epub::notes::MARKER)
            .map(|span| (span.start_index, span.end_index)).collect();
        if marks.is_empty() { return None; }
        marks.sort_unstable();
        let mut text = String::with_capacity(source.len());
        let mut cuts = Vec::with_capacity(marks.len());
        let mut from = 0;
        for (start, mut end) in marks {
            let start = start.max(from);
            if start >= end { continue; }
            text.push_str(source.get(from..start)?);
            // "word ¹ next" has a space on both sides of the marker.
            if text.is_empty() || text.ends_with(char::is_whitespace) {
                let rest = source.get(end..)?;
                end += rest.len() - rest.trim_start().len();
            }
            cuts.push((start, end - start));
            from = end;
        }
        text.push_str(source.get(from..)?);
        Some(Box::new(Self { text: Haystack::new(&text), cuts }))
    }

    /// Put back what was left out before a position. A match does not take in
    /// a marker at either of its ends.
    fn original(&self, range: Range<usize>) -> Range<usize> {
        let map = |mut at: usize, is_end: bool| {
            for &(cut, length) in &self.cuts {
                if cut > at || (is_end && cut == at) { break; }
                at += length;
            }
            at
        };
        map(range.start, false)..map(range.end, true)
    }
}

struct SentenceIndex {
    chapter: usize,
    sentence: usize,
    id: String,
    page_number: usize,
    text: Haystack,
    /// The text without its note markers, which can interrupt a phrase.
    unmarked: Option<Box<Unmarked>>,
    /// A duplicate title that the reader neither shows nor speaks.
    hidden: bool,
}

pub struct SearchIndex {
    sentences: Vec<SentenceIndex>,
    chapter_start_pages: Vec<usize>,
    total_pages: usize,
}

impl SearchIndex {
    pub fn new(book: &Book) -> Self {
        let mut sentences = Vec::new();
        let mut chapter_start_pages = Vec::with_capacity(book.chapters.len());
        let mut words = 0usize;
        for (chapter, ch) in book.chapters.iter().enumerate() {
            chapter_start_pages.push(words / 250 + 1);
            let hides_title = reader_epub::speech_cursor::first_title_is_duplicate(ch);
            for (sentence, s) in ch.sentences.iter().enumerate() {
                let page_number = words / 250 + 1;
                words = words.saturating_add(s.text.split(js_whitespace).filter(|part| !part.is_empty()).count());
                sentences.push(SentenceIndex {
                    chapter,
                    sentence,
                    id: s.id.clone(),
                    page_number,
                    text: Haystack::new(&s.text),
                    unmarked: Unmarked::new(s),
                    hidden: hides_title && sentence == 0,
                });
            }
        }
        Self { sentences, chapter_start_pages, total_pages: words / 250 + 1 }
    }

    /// Estimated page and total pages for a sentence in the indexed book.
    pub fn page_for(&self, chapter: usize, sentence: usize) -> Option<(usize, usize)> {
        self.sentences.binary_search_by_key(&(chapter, sentence), |s| (s.chapter, s.sentence))
            .ok().map(|index| (self.sentences[index].page_number, self.total_pages))
    }

    /// The reader shows the chapter's starting page when it has no selected sentence.
    pub fn reading_page_for(&self, chapter: usize, sentence: usize) -> Option<(usize, usize)> {
        self.page_for(chapter, sentence).or_else(|| {
            self.chapter_start_pages.get(chapter).map(|&page| (page, self.total_pages))
        })
    }

    /// Returns (total pages, per-chapter runs of (first sentence, page)).
    pub fn pagination_runs(&self) -> (usize, Vec<Vec<(usize, usize)>>) {
        let mut chapters: Vec<_> = self.chapter_start_pages.iter().map(|&page| vec![(0, page)]).collect();
        for sentence in &self.sentences {
            let runs = &mut chapters[sentence.chapter];
            if runs.last().is_some_and(|&(_, page)| page != sentence.page_number) {
                runs.push((sentence.sentence, sentence.page_number));
            }
        }
        (self.total_pages, chapters)
    }

    /// Returns overlapping matches in reading order, up to `limit`.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Match> {
        self.search_inner(query, 0, limit, false, || true).expect("infallible search").0
    }

    /// Return the first `limit` matches and the total number of distinct
    /// source ranges, without retaining every result in a large book.
    pub fn search_with_total(&self, query: &str, limit: usize) -> (Vec<Match>, usize) {
        self.search_inner(query, 0, limit, true, || true).expect("infallible search")
    }

    /// Stops obsolete work without returning a misleading partial match count.
    /// Cancellation is checked between sentences and overlapping matches; an
    /// individual substring search still runs to completion.
    pub fn search_with_total_cancellable(&self, query: &str, limit: usize,
        keep_going: impl FnMut() -> bool) -> Option<(Vec<Match>, usize)> {
        self.search_inner(query, 0, limit, true, keep_going)
    }

    /// Return a bounded page in reading order and the full distinct-match count.
    /// Cancellation discards both the page and the count.
    pub fn search_page_with_total_cancellable(&self, query: &str, start: usize, limit: usize,
        keep_going: impl FnMut() -> bool) -> Option<(Vec<Match>, usize)> {
        self.search_inner(query, start, limit, true, keep_going)
    }

    /// Read one page without recounting the remainder of the book. A caller
    /// may reuse a total only while the query and this immutable index match.
    pub fn search_page_cancellable(&self, query: &str, start: usize, limit: usize,
        keep_going: impl FnMut() -> bool) -> Option<Vec<Match>> {
        self.search_inner(query, start, limit, false, keep_going).map(|(page, _)| page)
    }

    fn search_inner(&self, query: &str, start_at: usize, limit: usize, count_all: bool,
        mut keep_going: impl FnMut() -> bool) -> Option<(Vec<Match>, usize)> {
        if !is_searchable(query) || (limit == 0 && !count_all) {
            return keep_going().then(|| (Vec::new(), 0));
        }
        let query = query.trim().to_lowercase();
        let mut results = Vec::new();
        let mut total = 0;
        for sentence in self.sentences.iter().filter(|sentence| !sentence.hidden) {
            if !keep_going() { return None; }
            let mut last_range = None;
            let mut hits = sentence.text.hits(&query);
            // A phrase can run across a marker, and a marker can be searched
            // for too. Most hits are found both ways, at the same place.
            let mut merged = sentence.unmarked.as_ref().map(|unmarked| {
                let mut all: Vec<_> = hits.by_ref().chain(unmarked.text.hits(&query).map(|range| unmarked.original(range))).collect();
                all.sort_unstable_by_key(|range| (range.start, range.end));
                all.into_iter()
            });
            while merged.as_ref().map_or(!hits.done(), |merged| merged.len() != 0) {
                if !keep_going() { return None; }
                let Some(range) = (match &mut merged { Some(merged) => merged.next(), None => hits.next() }) else {
                    break;
                };
                // Lowercase expansion can produce the same original range for
                // two matches; show it only once for this sentence.
                if last_range.as_ref() != Some(&range) {
                    last_range = Some(range.clone());
                    total += 1;
                    if total > start_at && results.len() < limit { results.push(Match {
                        chapter_index: sentence.chapter,
                        sentence_index: sentence.sentence,
                        sentence_id: sentence.id.clone(),
                        page_number: sentence.page_number,
                        bytes: range,
                    }); }
                }
                if !count_all && results.len() == limit {
                    return keep_going().then_some((results, total));
                }
            }
        }
        keep_going().then_some((results, total))
    }
}

// Match JavaScript's /\s+/ word splitting, including BOM and excluding U+0085.
fn js_whitespace(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000d}' | '\u{0020}' | '\u{00a0}' | '\u{1680}'
        | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}'
        | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

// Match starts and ends increase monotonically, even for overlapping matches.
// Two independent cursors preserve that property without a per-character map
// or rescanning the beginning of a long sentence for every match.
struct OriginalCursor<'a> {
    chars: std::str::CharIndices<'a>,
    lower_end: usize,
    original_start: usize,
    original_end: usize,
}

impl<'a> OriginalCursor<'a> {
    fn new(original: &'a str) -> Self {
        Self { chars: original.char_indices(), lower_end: 0, original_start: 0, original_end: 0 }
    }

    fn advance_to(&mut self, offset: usize, inclusive_end: bool) {
        while if inclusive_end { self.lower_end < offset } else { self.lower_end <= offset } {
            let (at, c) = self.chars.next().expect("search match lies in original text");
            self.lower_end += c.to_lowercase().map(char::len_utf8).sum::<usize>();
            self.original_start = at;
            self.original_end = at + c.len_utf8();
        }
    }
}

struct OriginalRangeMapper<'a> {
    start: OriginalCursor<'a>,
    end: OriginalCursor<'a>,
}

impl<'a> OriginalRangeMapper<'a> {
    fn new(original: &'a str) -> Self {
        Self { start: OriginalCursor::new(original), end: OriginalCursor::new(original) }
    }

    fn range(&mut self, start: usize, end: usize) -> Range<usize> {
        self.start.advance_to(start, false);
        self.end.advance_to(end, true);
        self.start.original_start..self.end.original_end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_marker_does_not_interrupt_a_phrase() {
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        let sentence = &mut book.chapters[0].sentences[0];
        sentence.text = "Élan of the bond¹² that joins ³ us, the bond.".into();
        let mark = |mark: &str| { let start = sentence.text.find(mark).unwrap(); reader_epub::FormattingSpan {
            start_index: start, end_index: start + mark.len(), kind: reader_epub::notes::MARKER.into() } };
        sentence.formatting = vec![mark("¹²"), mark("³")];
        let text = sentence.text.clone();
        let index = SearchIndex::new(&book);
        let found = |query: &str| index.search(query, 50).into_iter().map(|hit| text[hit.bytes].to_owned()).collect::<Vec<_>>();
        assert_eq!(found("bond that"), ["bond¹² that"]);
        assert_eq!(found("joins us"), ["joins ³ us"]);
        assert_eq!(found("THE BOND"), ["the bond", "the bond"]); // each found once, without its marker
        assert_eq!(found("élan of"), ["Élan of"]);
        assert_eq!(found("¹²"), ["¹²"]);
        assert_eq!(index.search_with_total("bond", 1).1, 2);
    }

    #[test]
    fn a_hidden_duplicate_title_is_not_a_second_match() {
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        let chapter = &mut book.chapters[0];
        chapter.title = "Zebra".into();
        chapter.sentences.truncate(2);
        chapter.sentences[0].text = "Zebra.".into();
        chapter.sentences[0].block_type = None;
        chapter.sentences[0].start_index = 0;
        chapter.sentences[1].text = "Zebra".into();
        chapter.sentences[1].block_type = Some("heading".into());
        chapter.sentences[1].is_block_start = true;
        chapter.sentences[1].start_index = 8;
        let found = SearchIndex::new(&book).search("zebra", 10);
        assert_eq!(found.iter().map(|found| found.sentence_index).collect::<Vec<_>>(), [1]);
    }

    #[test]
    fn supplementary_character_query_matches_web_length_and_original_range() {
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        book.chapters[0].sentences[0].text = "A 🐈 and another 🐈.".into();
        let index = SearchIndex::new(&book);
        assert!(is_searchable("🐈"));
        assert!(!is_searchable("é"));
        assert!(!is_searchable("İ")); // Its lowercase expands, but the input is one UTF-16 unit.
        assert!(!is_searchable("  "));
        let (matches, total) = index.search_with_total("🐈", 50);
        assert_eq!(total, 2);
        for found in matches {
            assert_eq!(&book.chapters[found.chapter_index].sentences[found.sentence_index].text[found.bytes], "🐈");
        }
        assert!(index.search("İ", 50).is_empty());
    }

    #[test]
    fn unicode_case_mapping_points_to_original_text() {
        let mut book =
            reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub"))
                .unwrap();
        book.chapters[0].sentences[0].text = "🐈 İSTANBUL and istanbul".into();
        let index = SearchIndex::new(&book);
        let matches = index.search("i\u{307}st", 50);
        assert_eq!(matches.len(), 1);
        assert_eq!(
            &book.chapters[0].sentences[0].text[matches[0].bytes.clone()],
            "İST"
        );
        let matches = index.search("stan", 50);
        assert_eq!(matches.len(), 2);
        for m in matches {
            assert!(book.chapters[m.chapter_index].sentences[m.sentence_index]
                .text
                .is_char_boundary(m.bytes.start));
        }
    }

    #[test]
    fn supports_overlapping_matches_and_limit() {
        let mut book =
            reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub"))
                .unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        book.chapters[0].sentences[0].text = "banana".into();
        let index = SearchIndex::new(&book);
        let matches = index.search("ana", 50);
        assert_eq!(
            matches.iter().map(|m| m.bytes.clone()).collect::<Vec<_>>(),
            vec![1..4, 3..6]
        );
        assert_eq!(index.search("ana", 1).len(), 1);
        let (first, total) = index.search_with_total("ana", 1);
        assert_eq!(first.len(), 1);
        assert_eq!(total, 2);
        assert_eq!(index.search_with_total("ana", 0), (Vec::new(), 2));
        assert_eq!(index.search_with_total("  ", 50), (Vec::new(), 0));
        assert!(index.search("  ", 50).is_empty());
    }

    #[test]
    fn unicode_overlaps_keep_source_ranges_when_counting_many_matches() {
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        let text = "İanana ".repeat(10_000);
        book.chapters[0].sentences[0].text = text.clone();
        let (hits, total) = SearchIndex::new(&book).search_with_total("ana", 50);
        assert_eq!(total, 20_000);
        assert_eq!(hits.len(), 50);
        assert_eq!(hits[0].bytes, 2..5);
        assert_eq!(hits[1].bytes, 4..7);
        assert!(hits.iter().all(|hit| &text[hit.bytes.clone()] == "ana"));
    }

    #[test]
    fn pages_preserve_order_and_original_ranges_without_retaining_other_matches() {
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        let text = "İanana ".repeat(31);
        book.chapters[0].sentences[0].text = text.clone();
        let index = SearchIndex::new(&book);
        let all = index.search("ana", 100);
        let (first, total) = index.search_page_with_total_cancellable("ana", 0, 50, || true).unwrap();
        let (last, last_total) = index.search_page_with_total_cancellable("ana", 50, 50, || true).unwrap();
        assert_eq!((total, last_total), (62, 62));
        assert_eq!(first, all[..50]);
        assert_eq!(last, all[50..]);
        assert!(last.iter().all(|hit| &text[hit.bytes.clone()] == "ana"));
        assert_eq!(index.search_page_with_total_cancellable("ana", usize::MAX, 50, || true), Some((vec![], 62)));
        assert_eq!(index.search_page_with_total_cancellable("ana", 50, 50, || false), None);
        assert_eq!(index.search_page_cancellable("ana", 50, 50, || true), Some(all[50..].to_vec()));
    }

    #[test]
    fn page_search_stops_after_its_last_result_and_can_be_cancelled_mid_page() {
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        book.chapters[0].sentences[0].text = "needle ".repeat(10_000);
        let index = SearchIndex::new(&book);
        let mut checks = 0;
        let page = index.search_page_cancellable("needle", 50, 50, || {
            checks += 1;
            checks < 200
        }).expect("a full scan would have been cancelled");
        assert_eq!(page.len(), 50);
        assert_eq!(page[0].bytes, 350..356);
        let mut checks = 0;
        assert!(index.search_page_cancellable("needle", 50, 50, || {
            checks += 1;
            checks < 75
        }).is_none());
    }

    #[test]
    fn cancellable_search_discards_partial_counts_and_matches() {
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        book.chapters[0].sentences[0].text = "banana banana".into();
        let index = SearchIndex::new(&book);
        assert_eq!(index.search_with_total_cancellable("ana", 2, || true),
            Some(index.search_with_total("ana", 2)));
        let mut checks = 0;
        let cancelled = index.search_with_total_cancellable("ana", 2, || {
            checks += 1;
            checks < 4 // cancel after at least one match, before counting the rest
        });
        assert_eq!(cancelled, None);
        assert_eq!(checks, 4);
        assert_eq!(index.search_with_total_cancellable("ana", 2, || false), None);
        assert_eq!(index.search_with_total_cancellable(" ", 2, || false), None);
    }

    #[test]
    fn cancelling_an_in_flight_search_stops_the_worker() {
        use std::sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc};
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        book.chapters[0].sentences[0].text = "banana banana".into();
        let index = SearchIndex::new(&book);
        let active = Arc::new(AtomicBool::new(true));
        let worker_active = active.clone();
        let (started_tx, started_rx) = mpsc::channel();
        let (resume_tx, resume_rx) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let mut checks = 0;
            index.search_with_total_cancellable("ana", 10, || {
                checks += 1;
                if checks == 3 { started_tx.send(()).unwrap(); resume_rx.recv().unwrap(); }
                worker_active.load(Ordering::Relaxed)
            })
        });
        started_rx.recv().unwrap();
        active.store(false, Ordering::Relaxed);
        resume_tx.send(()).unwrap();
        assert_eq!(worker.join().unwrap(), None);
    }

    #[test]
    fn greek_final_sigma_matches_contextual_lowercase() {
        let mut book =
            reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub"))
                .unwrap();
        book.chapters.truncate(1);
        book.chapters[0].sentences.truncate(1);
        book.chapters[0].sentences[0].text = "Ο ΔΡΟΜΟΣ".into();
        let result = SearchIndex::new(&book).search("δρομος", 10);
        assert_eq!(result.len(), 1);
        assert_eq!(
            &book.chapters[0].sentences[0].text[result[0].bytes.clone()],
            "ΔΡΟΜΟΣ"
        );
    }

    #[test]
    fn search_pages_follow_web_word_boundaries_across_chapters() {
        let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        let sentence = |text: String| reader_epub::Sentence {
            id: String::new(), chapter_id: String::new(), text,
            start_index: 0, end_index: 0, formatting: vec![], block_type: None,
            block_level: None, is_block_start: false, is_block_end: false, spoken: None,
        };
        let chapter = |sentences| reader_epub::Chapter {
            id: String::new(), href: String::new(), title: String::new(), content: String::new(),
            plain_text: String::new(), sentences, images: vec![], linear: true,
        };
        book.chapters.truncate(1);
        book.chapters[0].sentences = vec![
            sentence(std::iter::repeat("word").take(249).collect::<Vec<_>>().join(" ")),
            sentence("needle".into()), sentence("needle\u{feff}two".into()),
        ];
        book.chapters.push(chapter(vec![sentence("needle\u{feff}two".into())]));
        book.chapters.push(chapter(vec![]));
        let hits = SearchIndex::new(&book).search("needle", 10);
        assert_eq!(hits.iter().map(|hit| (hit.chapter_index, hit.page_number)).collect::<Vec<_>>(),
            vec![(0, 1), (0, 2), (1, 2)]);
        let index = SearchIndex::new(&book);
        assert_eq!(index.page_for(0, 1), Some((1, 2)));
        assert_eq!(index.page_for(1, 0), Some((2, 2)));
        assert_eq!(index.page_for(1, 1), None);
        assert_eq!(index.page_for(2, 0), None);
        assert_eq!(index.reading_page_for(2, 0), Some((2, 2)));
        assert_eq!(index.reading_page_for(3, 0), None);
        assert_eq!(index.pagination_runs(), (2, vec![vec![(0, 1), (2, 2)], vec![(0, 2)], vec![(0, 2)]]));
        assert!(js_whitespace('\u{feff}'));
        assert!(!js_whitespace('\u{0085}'));
    }
}
