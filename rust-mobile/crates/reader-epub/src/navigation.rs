//! The publisher's table of contents, resolved to reading positions.
//!
//! Chapter titles stay as parsed, because narration and saved positions depend
//! on them. Everything here is for display and navigation only.
use crate::{notes::Note, Chapter, TocItem};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Navigation {
    /// The contents in reading order. Never empty for a book with chapters.
    pub contents: Vec<ContentsEntry>,
    /// Sentences that are links to another place, such as an inline contents page.
    pub links: Vec<SentenceLink>,
    /// One display name for each chapter.
    pub names: Vec<String>,
    /// Note markers and the notes they open, in reading order.
    #[serde(default)]
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentsEntry {
    pub label: String,
    pub depth: usize,
    pub chapter: usize,
    pub sentence: usize,
    /// Text bytes up to the next entry, for estimating its length.
    pub bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentenceLink {
    pub chapter: usize,
    pub sentence: usize,
    pub target: (usize, usize),
}

/// The sentence an element ID starts at, and those of the block it names.
pub(crate) struct Anchor { pub sentence: usize, pub extent: std::ops::Range<usize> }

/// What one chapter file contributes: its archive path, its element IDs, and
/// the sentences that are links.
pub(crate) struct Marks {
    pub path: String,
    pub anchors: HashMap<String, Anchor>,
    pub links: Vec<(usize, String)>,
}

/// Finds the reading position that a link in the book leads to.
pub(crate) struct Places<'a> { files: HashMap<&'a str, usize>, marks: &'a [Marks] }

impl<'a> Places<'a> {
    pub fn new(marks: &'a [Marks]) -> Self {
        let mut files = HashMap::new();
        for (index, marks) in marks.iter().enumerate() {
            files.entry(marks.path.as_str()).or_insert(index);
        }
        Self { files, marks }
    }

    fn find(&self, from: &str, href: &str) -> Option<(usize, Option<&Anchor>)> {
        let chapter = if href.starts_with('#') { *self.files.get(from)? }
            else { *self.files.get(crate::normalize_path(crate::dir(from), href).ok()?.as_str())? };
        Some((chapter, href.split_once('#').and_then(|(_, id)| {
            let id = percent_encoding::percent_decode_str(id).decode_utf8().ok()?;
            self.marks[chapter].anchors.get(id.as_ref())
        })))
    }

    /// The chapter, first and last sentence of the block that a link names.
    pub fn resolve(&self, from: &str, href: &str) -> Option<(usize, usize, usize)> {
        let (chapter, anchor) = self.find(from, href)?;
        anchor.map(|anchor| (chapter, anchor.extent.start, anchor.extent.end - 1))
    }
}

impl Navigation {
    pub(crate) fn new(chapters: &[Chapter], marks: &[Marks], toc: &[TocItem], toc_path: &str) -> Self {
        let places = Places::new(marks);
        let resolve = |from: &str, href: &str| places.find(from, href)
            .map(|(chapter, anchor)| (chapter, anchor.map_or(0, |anchor| anchor.sentence)));
        let mut contents = Vec::new();
        fn flatten(items: &[TocItem], depth: usize, resolve: &dyn Fn(&str) -> Option<(usize, usize)>, out: &mut Vec<ContentsEntry>) {
            for item in items {
                let target = resolve(&item.href).filter(|_| !item.label.trim().is_empty() && !item.href.is_empty());
                if let Some((chapter, sentence)) = target {
                    out.push(ContentsEntry { label: item.label.trim().into(), depth, chapter, sentence, bytes: 0 });
                }
                flatten(&item.subitems, depth + usize::from(target.is_some()), resolve, out);
            }
        }
        flatten(toc, 0, &|href| resolve(toc_path, href), &mut contents);
        // A few books list an appendix or cover out of order.
        contents.sort_by_key(|entry| (entry.chapter, entry.sentence));
        let names = chapters.iter().enumerate().map(|(index, chapter)| contents.iter()
            .find(|entry| entry.chapter == index && entry.sentence == 0).map(|entry| entry.label.clone())
            .unwrap_or_else(|| fallback_name(chapter, index))).collect::<Vec<_>>();
        if contents.len() < 2 {
            contents = names.iter().enumerate().map(|(chapter, label)| ContentsEntry {
                label: label.clone(), depth: 0, chapter, sentence: 0, bytes: 0 }).collect();
        }
        let position = |entry: &ContentsEntry| chapters[..entry.chapter].iter().map(|chapter| chapter.plain_text.len()).sum::<usize>()
            + if entry.sentence == 0 { 0 } else {
                chapters[entry.chapter].sentences.get(entry.sentence).map_or(0, |sentence| sentence.start_index)
            };
        let starts = contents.iter().map(position).collect::<Vec<_>>();
        let end = chapters.iter().map(|chapter| chapter.plain_text.len()).sum::<usize>();
        for (index, entry) in contents.iter_mut().enumerate() {
            entry.bytes = starts.get(index + 1).copied().unwrap_or(end).saturating_sub(starts[index]);
        }
        let links = marks.iter().enumerate().flat_map(|(chapter, marks)| marks.links.iter()
            .filter_map(move |(sentence, href)| Some((chapter, *sentence, marks.path.as_str(), href.as_str()))))
            .filter_map(|(chapter, sentence, path, href)| {
                let target = resolve(path, href)?;
                (target != (chapter, sentence)).then_some(SentenceLink { chapter, sentence, target })
            }).collect();
        Self { contents, links, names, notes: Vec::new() }
    }

    /// The contents entry being read at a position.
    pub fn current(&self, chapter: usize, sentence: usize) -> Option<usize> {
        self.contents.partition_point(|entry| (entry.chapter, entry.sentence) <= (chapter, sentence)).checked_sub(1)
    }

    /// The name of the place being read. Front matter that the publisher leaves
    /// out of the contents keeps its own name instead of the previous entry's.
    pub fn name_at(&self, chapter: usize, sentence: usize) -> Option<&str> {
        self.current(chapter, sentence).map(|index| &self.contents[index])
            .filter(|entry| entry.chapter == chapter).map(|entry| entry.label.as_str())
            .or_else(|| self.names.get(chapter).map(String::as_str))
    }

    pub fn link(&self, chapter: usize, sentence: usize) -> Option<(usize, usize)> {
        self.links.iter().find(|link| (link.chapter, link.sentence) == (chapter, sentence)).map(|link| link.target)
    }

    /// Every note marker in a chapter with its index in `notes`, in reading order.
    pub fn numbered_notes_in(&self, chapter: usize) -> impl Iterator<Item = (usize, &Note)> {
        let first = self.notes.partition_point(|note| note.chapter < chapter);
        (first..).zip(self.notes_in(chapter))
    }

    /// The note markers in a chapter, in reading order.
    pub fn notes_in(&self, chapter: usize) -> &[Note] {
        let start = self.notes.partition_point(|note| note.chapter < chapter);
        &self.notes[start..start + self.notes[start..].partition_point(|note| note.chapter == chapter)]
    }

    /// Where a Next or Previous chapter control goes. Like most players, Previous
    /// first returns to the start of a chapter that is already under way.
    pub fn skip(&self, chapters: usize, chapter: usize, sentence: usize, forward: bool) -> Option<(usize, usize)> {
        let target = self.adjacent(chapters, chapter, sentence, forward)?;
        let just_started = !forward && target.0 == chapter && sentence - target.1 <= 2;
        if just_started { self.adjacent(chapters, target.0, target.1, false).or(Some(target)) } else { Some(target) }
    }

    /// Where the next or previous chapter starts. Chapters normally have a file
    /// each. When one file holds several, step through them too, without
    /// stopping at the subsections of a book whose chapters are files.
    pub fn adjacent(&self, chapters: usize, chapter: usize, sentence: usize, forward: bool) -> Option<(usize, usize)> {
        let level = (0..).take_while(|depth| self.contents.iter().any(|entry| entry.depth >= *depth))
            .find(|depth| self.contents.iter().filter(|entry| entry.depth == *depth).count() > 1);
        let mut starts = self.contents.iter().filter(|entry| level.is_some_and(|level| entry.depth <= level))
            .map(|entry| (entry.chapter, entry.sentence)).chain((0..chapters).map(|chapter| (chapter, 0)));
        if forward { starts.filter(|start| *start > (chapter, sentence)).min() }
        else { starts.by_ref().filter(|start| *start < (chapter, sentence)).max() }
    }
}

/// Conversion tools leave names such as "00.front matter" on the pages between
/// real chapters. The page's own opening words say more.
fn fallback_name(chapter: &Chapter, index: usize) -> String {
    let title = chapter.title.trim();
    let plain = title.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    if matches!(plain.as_str(), "cover" | "coverimage" | "coverpage") { return "Cover".into(); }
    if !title.is_empty() && !crate::numbered_filename_title(title, &chapter.href) { return title.into(); }
    let opening = chapter.plain_text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or("");
    if opening.is_empty() { return format!("Section {}", index + 1); }
    if opening.chars().count() <= 40 { return opening.into(); }
    let mut short = String::new();
    for word in opening.split_whitespace() {
        if !short.is_empty() && short.chars().count() + word.chars().count() >= 40 { break; }
        if !short.is_empty() { short.push(' '); }
        short.extend(word.chars().take(40));
    }
    short.truncate(short.trim_end_matches(|c: char| !c.is_alphanumeric()).len());
    short + "…"
}
