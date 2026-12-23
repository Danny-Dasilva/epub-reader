//! Text that the page shows and narration leaves out: note markers and notes,
//! web addresses, print page numbers and other matter that interrupts listening.
//!
//! A sentence keeps its full text for display, search and saved positions. Its
//! narration replaces each silent range with spaces of the same length, so word
//! timings remain valid offsets into the displayed text.
use crate::{attr, attr_has_token, navigation::SentenceLink, xml::Document, Book, Builder, Chapter, Sentence};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

/// Formatting kind of a note marker.
pub const MARKER: &str = "noteref";

/// A marker on the page and the note it stands for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub chapter: usize,
    pub sentence: usize,
    /// Byte range of the marker in the sentence's text.
    pub start: usize,
    pub end: usize,
    /// First sentence of the note, and the last one in the same chapter.
    pub target: (usize, usize),
    pub last: usize,
    /// The marker sits in a note and leads back to the text.
    pub back: bool,
}

impl Sentence {
    /// The words to narrate. Offsets match the displayed text; empty when the
    /// whole sentence is silent.
    pub fn spoken(&self) -> &str { self.spoken.as_deref().unwrap_or(&self.text) }

    pub fn is_silent(&self) -> bool { self.spoken.as_deref() == Some("") }

    /// The displayed text without its note markers.
    pub fn without_markers(&self) -> String {
        let mut text = String::with_capacity(self.text.len());
        let mut from = 0;
        let mut marks: Vec<_> = self.formatting.iter().filter(|span| span.kind == MARKER)
            .map(|span| (span.start_index, span.end_index)).collect();
        marks.sort_unstable();
        for (start, end) in marks {
            if start > from { text.push_str(self.text.get(from..start).unwrap_or("")); }
            from = from.max(end);
        }
        text.push_str(self.text.get(from..).unwrap_or(""));
        text
    }
}

impl Book {
    /// "Note 12", whichever way the marker is written.
    pub fn note_label(&self, note: &Note) -> String {
        let marker: String = self.chapters.get(note.chapter).and_then(|chapter| chapter.sentences.get(note.sentence))
            .and_then(|sentence| sentence.text.get(note.start..note.end)).unwrap_or_default().chars()
            .map(|c| "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|raised| raised == c).map_or(c, |digit| char::from(b'0' + digit as u8))).collect();
        format!("Note {}", marker.trim_matches(|c: char| c.is_whitespace() || matches!(c, '[' | ']' | '(' | ')')))
    }

    /// What a note says, followed by any note that it only points to, as in
    /// "See note 6." or "Ibid."
    pub fn note_text(&self, note: &Note) -> String {
        let mut text = self.own_note_text(note);
        let mut shown = vec![note.target];
        let mut last = (note, text.clone());
        while let Some(next) = pointed_to(&last.1).and_then(|to| self.other_note(last.0, &to)) {
            if shown.len() > 3 || shown.contains(&next.target) { break; }
            shown.push(next.target);
            let own = self.own_note_text(next);
            if own.is_empty() { break; }
            text.push_str(&format!("\n\n{}: {own}", self.note_label(next)));
            last = (next, own);
        }
        text
    }

    /// The note printed with another one that a reference in it names. Numbers
    /// can restart in each chapter, so the nearest earlier one comes first.
    fn other_note(&self, note: &Note, to: &Pointer) -> Option<&Note> {
        let others = || self.navigation.notes.iter()
            .filter(|other| !other.back && other.target.0 == note.target.0 && other.target != note.target);
        let wanted = match to {
            Pointer::Previous => return others().filter(|other| other.target < note.target).max_by_key(|other| other.target),
            Pointer::Number(number) => format!("Note {number}"),
        };
        others().filter(|other| other.target < note.target && self.note_label(other) == wanted).max_by_key(|other| other.target)
            .or_else(|| others().filter(|other| other.chapter == note.chapter && self.note_label(other) == wanted).min_by_key(|other| other.target))
    }

    /// The note's own words, without its number or return link.
    fn own_note_text(&self, note: &Note) -> String {
        let Some(chapter) = self.chapters.get(note.target.0) else { return String::new(); };
        let mut text = String::new();
        for sentence in chapter.sentences.iter().take(note.last + 1).skip(note.target.1) {
            let part = sentence.without_markers();
            if part.trim().is_empty() { continue; }
            if !text.is_empty() { text.push_str(if sentence.is_block_start { "\n\n" } else { " " }); }
            text.push_str(part.trim());
            if text.len() > 4_000 { text.push('…'); break; }
        }
        let body = match leading_key(&text) { Some((_, end)) => &text[end..], None => &text };
        let mut body = body.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '.' | ':' | ')' | ']')).trim_end();
        // Project Gutenberg prints "(return)" after the number.
        for prefix in ["()", "(return)", "(Return)"] { body = body.strip_prefix(prefix).unwrap_or(body).trim_start(); }
        // Brackets around the whole note belong to the printed layout.
        body.strip_prefix('[').and_then(|text| text.strip_suffix(']')).filter(|text| !text.contains([ '[', ']'])).unwrap_or(body).trim().into()
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Pointer { Number(String), Previous }

/// The other note that a short note sends the reader to. A reference to a
/// different chapter's notes, or one inside a longer note, is left as text.
fn pointed_to(text: &str) -> Option<Pointer> {
    if text.chars().count() > 160 { return None; }
    let lower = text.to_lowercase();
    if lower.strip_prefix("ibid").is_some_and(|rest| !rest.starts_with(char::is_alphanumeric)) { return Some(Pointer::Previous); }
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    if words.iter().any(|word| matches!(*word, "chapter" | "chapters" | "chap" | "ch" | "appendix" | "book" | "vol" | "volume")) { return None; }
    let at = words.windows(2).position(|pair| matches!(pair[0], "note" | "footnote" | "endnote" | "n" | "fn")
        && (1..=4).contains(&pair[1].len()) && pair[1].bytes().all(|byte| byte.is_ascii_digit()))?;
    words[..at].iter().any(|word| matches!(*word, "see" | "cf" | "compare" | "supra" | "as")).then(|| Pointer::Number(words[at + 1].into()))
}

/// Class rules from a book's stylesheets that decide whether text is raised
/// like a note marker, or not shown at all. Only simple selectors count; a
/// rule this reader does not fully understand must not hide any text.
#[derive(Default)]
pub(crate) struct Stylesheet { raised: HashMap<String, (bool, bool)>, hidden: HashMap<String, (bool, bool)> }

impl Stylesheet {
    pub fn parse(css: &str) -> Self {
        let mut sheet = Self::default();
        let mut plain = String::with_capacity(css.len());
        let mut rest = css;
        while let Some(start) = rest.find("/*") {
            plain.push_str(&rest[..start]);
            rest = rest[start + 2..].find("*/").map_or("", |end| &rest[start + 2 + end + 2..]);
        }
        plain.push_str(rest);
        let mut rest = plain.as_str();
        while let Some(open) = rest.find('{') {
            let selectors = rest[..open].rsplit(['}', ';']).next().unwrap_or("").trim();
            let body = &rest[open + 1..];
            let mut depth = 1;
            let end = body.bytes().position(|byte| {
                match byte { b'{' => depth += 1, b'}' => depth -= 1, _ => {} }
                depth == 0
            }).unwrap_or(body.len());
            // Rules for other media, such as the Kindle ones, do not apply here.
            if !selectors.starts_with('@') { sheet.rule(selectors, &body[..end]); }
            rest = body.get(end + 1..).unwrap_or("");
        }
        sheet
    }

    fn rule(&mut self, selectors: &str, body: &str) {
        let (mut raised, mut hidden) = (None, None);
        for declaration in body.split(';') {
            let Some((name, value)) = declaration.split_once(':') else { continue };
            let value = value.trim().to_ascii_lowercase();
            let (value, important) = match value.split_once('!') {
                Some((value, _)) => (value.trim(), true),
                None => (value.as_str(), false),
            };
            match name.trim().to_ascii_lowercase().as_str() {
                "vertical-align" => raised = Some((is_raised(value), important)),
                "display" => hidden = Some((value == "none", important)),
                _ => {}
            }
        }
        if raised.is_none() && hidden.is_none() { return; }
        for selector in selectors.split(',').map(str::trim) {
            let last = selector.rsplit(|c: char| c.is_whitespace() || matches!(c, '>' | '+' | '~')).next().unwrap_or("");
            if last.is_empty() || last.contains([':', '[', '*', '|']) { continue; }
            let set = |map: &mut HashMap<String, (bool, bool)>, value: (bool, bool)| {
                let slot = map.entry(key(last)).or_insert(value);
                if value.1 || !slot.1 { *slot = value; }
            };
            if let Some(value) = raised { set(&mut self.raised, value); }
            if let Some(value) = hidden.filter(|_| last == selector) { set(&mut self.hidden, value); }
        }
    }
}

/// Element names are case-insensitive and class names are not.
fn key(selector: &str) -> String {
    let split = selector.find(['.', '#']).unwrap_or(selector.len());
    selector[..split].to_ascii_lowercase() + &selector[split..]
}

fn is_raised(value: &str) -> bool {
    matches!(value, "super" | "text-top")
        || value.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%').parse::<f32>().is_ok_and(|size| size > 0.)
}

/// The stylesheets that apply to one chapter, in cascade order.
#[derive(Default, Clone)]
pub(crate) struct Styles(pub Vec<Rc<Stylesheet>>);

impl Styles {
    fn find(&self, d: &Document, i: usize, name: &str, map: impl Fn(&Stylesheet) -> &HashMap<String, (bool, bool)>) -> bool {
        if self.0.is_empty() { return false; }
        let mut keys = Vec::new();
        if let Some(id) = attr(d, i, "id") { keys.push(format!("{name}#{id}")); keys.push(format!("#{id}")); }
        for class in attr(d, i, "class").unwrap_or("").split_whitespace() {
            keys.push(format!("{name}.{class}"));
            keys.push(format!(".{class}"));
        }
        keys.push(name.to_owned());
        keys.iter().find_map(|key| self.0.iter().rev().find_map(|sheet| map(sheet).get(key))).is_some_and(|value| value.0)
    }

    pub fn hides(&self, d: &Document, i: usize, name: &str) -> bool {
        self.find(d, i, name, |sheet| &sheet.hidden)
    }

    fn raises(&self, d: &Document, i: usize, name: &str) -> bool {
        name == "sup" || self.find(d, i, name, |sheet| &sheet.raised)
            || attr(d, i, "style").is_some_and(|style| style.split(';').filter_map(|part| part.split_once(':'))
                .any(|(name, value)| name.trim().eq_ignore_ascii_case("vertical-align") && is_raised(&value.trim().to_ascii_lowercase())))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LabelKind { Number, Symbol, Letter }

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Label { kind: LabelKind, key: String, shown: String, bracketed: bool }

fn invisible(c: char) -> bool { matches!(c, '\u{ad}' | '\u{200b}' | '\u{2060}' | '\u{feff}' | '\u{fe0e}' | '\u{fe0f}') }

fn raised_digit(digit: char) -> char {
    match digit { '1' => '¹', '2' => '²', '3' => '³', _ => char::from_u32('⁰' as u32 + digit as u32 - '0' as u32).unwrap_or(digit) }
}

fn plain_digit(c: char) -> Option<char> {
    match c {
        '0'..='9' => Some(c),
        '¹' => Some('1'), '²' => Some('2'), '³' => Some('3'),
        '⁰' | '⁴'..='⁹' => char::from_digit(c as u32 - '⁰' as u32, 10),
        _ => None,
    }
}

fn is_symbol(c: char) -> bool { matches!(c, '*' | '†' | '‡' | '§' | '¶' | '‖' | '※' | '⁂' | '⁎' | '∗' | '✱' | '#') }

/// Read a note marker such as "1", "[12]", "3a", "4,5", "*", "†" or "b".
pub(crate) fn label(text: &str) -> Option<Label> {
    let text: String = text.chars().filter(|c| !c.is_whitespace() && !invisible(*c)).take(17).collect();
    if text.is_empty() || text.chars().count() > 16 { return None; }
    let open = ['[', '(', '{', '〔', '［', '（'];
    let bare = text.trim_start_matches(open).trim_end_matches([']', ')', '}', '〕', '］', '）', '.', ':', ',']);
    let bracketed = text.starts_with(open);
    let bare = bare.strip_prefix(['注', '註']).filter(|rest| !rest.is_empty()).unwrap_or(bare);
    if bare.is_empty() { return None; }
    let raised = |key: &str| key.chars().map(|c| match c {
        '0'..='9' => raised_digit(c), '-' | '–' | '—' => '⁻', _ => c }).collect::<String>();
    let key: String = bare.chars().map(|c| plain_digit(c).unwrap_or(c)).collect();
    if key.starts_with(|c: char| c.is_ascii_digit()) {
        // "12a" is one marker; "4,5" and "4–6" are several printed together.
        let (last, numbers) = match key.char_indices().next_back() {
            Some((at, c)) if c.is_ascii_lowercase() => (c.is_ascii_lowercase(), &key[..at]),
            _ => (false, key.as_str()),
        };
        let valid = numbers.split([',', ';', '-', '–', '—']).all(|part|
            (1..=4).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit()));
        if !valid || (last && !numbers.bytes().all(|byte| byte.is_ascii_digit())) { return None; }
        return Some(Label { kind: LabelKind::Number, shown: raised(&key), key, bracketed });
    }
    let symbols = key.trim_end_matches(|c: char| c.is_ascii_digit());
    if symbols.chars().all(is_symbol) && symbols.chars().count() <= 4 {
        return Some(Label { kind: LabelKind::Symbol, shown: raised(&key), key, bracketed });
    }
    let roman = key.len() <= 6 && key.bytes().all(|byte| matches!(byte, b'i' | b'v' | b'x' | b'l' | b'c'));
    (roman || (key.len() == 1 && key.bytes().all(|byte| byte.is_ascii_alphabetic()))).then(|| Label {
        kind: LabelKind::Letter, shown: if bracketed { format!("[{key}]") } else { key.clone() }, key, bracketed })
}

/// The number, letter or symbol that a printed note begins with, and its end.
fn leading_key(text: &str) -> Option<(String, usize)> {
    let start = text.find(|c: char| !c.is_whitespace() && !matches!(c, '[' | '(' | '{' | '^'))?;
    let mut rest = &text[start..];
    let mut offset = start;
    for word in ["Footnote ", "footnote ", "Note ", "note "] {
        if let Some(after) = rest.strip_prefix(word).filter(|after| after.starts_with(|c: char| c.is_ascii_digit() || c.is_ascii_uppercase())) {
            offset += word.len();
            rest = after;
            break;
        }
    }
    let first = rest.chars().next()?;
    let (key, len) = if plain_digit(first).is_some() {
        let mut len = rest.find(|c| plain_digit(c).is_none()).unwrap_or(rest.len());
        let mut key: String = rest[..len].chars().filter_map(plain_digit).collect();
        if key.len() > 4 { return None; }
        let mut after = rest[len..].chars();
        if let Some(c) = after.next().filter(char::is_ascii_lowercase) {
            if after.next().is_none_or(|next| !next.is_alphanumeric()) { key.push(c); len += 1; }
        }
        (key, len)
    } else if is_symbol(first) {
        let len = rest.find(|c| !is_symbol(c)).unwrap_or(rest.len());
        (rest[..len].to_owned(), len)
    } else {
        let len = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        // A lone letter is a marker only when set off, as in "a." or "[B]".
        let closed = rest[len..].starts_with(['.', ')', ']', ':']);
        if !closed || len > 6 || (len > 1 && !rest[..len].bytes().all(|byte| matches!(byte, b'i' | b'v' | b'x' | b'l' | b'c'))) { return None; }
        (rest[..len].to_owned(), len)
    };
    let mut end = offset + len;
    if let Some(next) = text[end..].chars().next() { if matches!(next, ']' | ')' | '}') { end += next.len_utf8(); } }
    Some((key, end))
}

/// A marker found while reading a chapter. Offsets are into the chapter text.
pub(crate) struct Mark {
    pub range: Range<usize>,
    pub kind: LabelKind,
    pub key: String,
    pub href: Option<String>,
    /// Nothing but punctuation stands before it in its block.
    pub leading: bool,
    pub back: bool,
}

pub(crate) fn has_any(d: &Document, i: usize, key: &str, tokens: &[&str]) -> bool {
    attr(d, i, key).is_some_and(|value| value.split_whitespace().any(|part| tokens.iter().any(|token| part.eq_ignore_ascii_case(token))))
}

/// Markup that names an element as a reference to a note or a cited work.
fn is_declared_reference(d: &Document, i: usize) -> bool {
    has_any(d, i, "epub:type", &["noteref", "biblioref", "annoref"])
        || has_any(d, i, "role", &["doc-noteref", "doc-biblioref"])
        || has_any(d, i, "class", &["noteref", "note-ref", "footnote-ref", "footnoteref", "footnote-reference", "endnote-reference",
            "footnotereference", "endnotereference", "msofootnotereference", "msoendnotereference", "fnref", "fnanchor",
            "footnote-anchor", "endnote-anchor", "footnote-link", "endnote-link", "_idfootnotelink", "_idendnotelink",
            "sdfootnoteanc", "sdendnoteanc", "duokan-footnote", "footnote", "endnote", "biblioref"])
}

/// A cited work in brackets, such as "[Smith 2004]". Without a year it may be
/// a word of the sentence, as in "the profile of [HTML5]".
pub(crate) fn is_citation(d: &Document, i: usize, text: &str) -> bool {
    text.starts_with('[') && text.ends_with(']') && text.len() <= 48
        && text.split(|c: char| !c.is_ascii_digit()).any(|part| part.len() == 4) && is_declared_reference(d, i)
}

/// Containers that hold the notes themselves.
pub(crate) fn is_note_body(d: &Document, i: usize, name: &str) -> bool {
    matches!(name, "p" | "div" | "aside" | "li" | "ol" | "ul" | "section" | "dl" | "dd" | "blockquote" | "article" | "footer" | "table")
        && (has_any(d, i, "epub:type", &["footnote", "footnotes", "endnote", "endnotes", "rearnote", "rearnotes"])
            || (name == "aside" && has_any(d, i, "epub:type", &["note", "annotation"]))
            || has_any(d, i, "role", &["doc-footnote", "doc-endnote", "doc-endnotes"])
            || has_any(d, i, "class", &["footnote", "footnotes", "endnote", "endnotes", "_idfootnote", "_idfootnotes", "_idendnote",
                "_idendnotes", "footnote-list", "footnote-body", "footnote-text", "footnotetext", "endnotetext", "msofootnotetext",
                "msoendnotetext", "duokan-footnote-content", "duokan-footnote-item"])
            || (matches!(name, "ol" | "ul") && has_any(d, i, "class", &["references"]))
            || attr(d, i, "id").is_some_and(|id| (id.starts_with("sdfootnote") || id.starts_with("sdendnote")) && name == "div"))
}

/// Lists a listener does not follow: contents, indexes and cited works.
pub(crate) fn is_reference_matter(d: &Document, i: usize, name: &str) -> bool {
    !matches!(name, "a" | "span" | "li" | "p")
        && (has_any(d, i, "epub:type", &["index", "bibliography", "toc", "loi", "lot", "loa", "lov", "landmarks", "page-list"])
            || has_any(d, i, "role", &["doc-index", "doc-bibliography", "doc-toc", "doc-pagelist"]))
}

/// The licence text that Project Gutenberg wraps around every book.
pub(crate) fn is_boilerplate(d: &Document, i: usize) -> bool { has_any(d, i, "class", &["pg-boilerplate"]) }

/// Printed page and line numbers. Their class names vary, so the content must
/// also be nothing more than a number.
pub(crate) fn is_print_number(d: &Document, i: usize) -> bool {
    if !has_any(d, i, "class", &["pagenum", "pagenumber", "page-number", "page-num", "page_number", "pageno", "pgnum", "pagebreak", "x-ebookmaker-pageno",
        "lnum", "linenum", "line-num", "linenumber", "line-number", "lineno"]) { return false; }
    let text = d.text(i).to_lowercase();
    let mut text = text.trim_matches(|c: char| c.is_whitespace() || invisible(c) || matches!(c, '[' | ']' | '(' | ')' | '{' | '}' | '|' | '.' | '-' | '–' | '—'));
    for prefix in ["page", "pg", "p"] {
        if let Some(rest) = text.strip_prefix(prefix) { text = rest.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '_')); break; }
    }
    text.bytes().all(|byte| byte.is_ascii_digit()) || text.bytes().all(|byte| matches!(byte, b'i' | b'v' | b'x' | b'l' | b'c' | b'd' | b'm'))
}

/// A link whose only purpose is to go back to where a note was called.
pub(crate) fn is_return_link(d: &Document, i: usize) -> bool {
    if attr(d, i, "href").is_none() { return false; }
    if attr_has_token(d, i, "epub:type", "backlink") || attr_has_token(d, i, "role", "doc-backlink") { return true; }
    let text = crate::clean(&d.text(i));
    if text.is_empty() || text.len() > 24 { return false; }
    if text.chars().all(|c| matches!(c, '↩' | '↑' | '⤴' | '⏎' | '←' | '⇐' | '⇑' | '⬆' | '▲' | '↵' | '⮐' | '^' | '↖' | '‹' | '›' | '«' | '»' | '¶' | '§' | '#') || invisible(c) || c.is_whitespace()) { return true; }
    let words = text.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    attr(d, i, "href").is_some_and(|href| href.contains('#')) && matches!(words.as_str(),
        "return" | "back" | "go back" | "return to text" | "back to text" | "return to reference" | "back to reference" | "jump back" | "return to top" | "back to top")
}

fn links(d: &Document, i: usize, out: &mut Vec<usize>) {
    if d.local(i).eq_ignore_ascii_case("a") && attr(d, i, "href").is_some() { out.push(i); }
    for &child in &d.nodes[i].children { links(d, child, out); }
}

/// The element's only visible child, for markup such as <a><sup>1</sup></a>.
fn only_child(d: &Document, i: usize) -> Option<usize> {
    let mut visible = d.nodes[i].children.iter().copied().filter(|&child| !d.text(child).trim().is_empty());
    visible.next().filter(|_| visible.next().is_none())
}

fn first_text(d: &Document, i: usize) -> Option<String> {
    if d.local(i) == "#text" { return Some(d.nodes[i].text.clone()).filter(|text| !text.is_empty()); }
    if matches!(d.local(i), "br" | "p" | "div") { return Some(" ".into()); }
    d.nodes[i].children.iter().find_map(|&child| first_text(d, child))
}

/// The start of the text that follows the element being read.
fn following(d: &Document, path: &[(usize, usize)]) -> String {
    for &(parent, at) in path.iter().rev() {
        if let Some(text) = d.nodes[parent].children[at + 1..].iter().find_map(|&next| first_text(d, next)) { return text.chars().take(12).collect(); }
        if matches!(d.local(parent), "p" | "div" | "li" | "td" | "th" | "blockquote" | "body" | "section") { break; }
    }
    String::new()
}

/// Whether a raised number is an exponent, an isotope or a fraction, not a note.
fn is_arithmetic(before: &str, number: &str, after: &str) -> bool {
    let next = after.chars().next();
    if matches!(next, Some('/' | '⁄' | '⁺' | '⁻' | '+' | '−')) { return true; }
    let Some(previous) = before.chars().next_back() else { return false; };
    if matches!(previous, '/' | '⁄' | '^' | '×' | '=' | '+' | '−') { return true; }
    let word_after = after.chars().take_while(|c| c.is_alphabetic()).count();
    if previous.is_whitespace() {
        // A verse number or note precedes a word; an isotope precedes a symbol.
        return next.is_some_and(char::is_alphanumeric) && word_after < 3;
    }
    let small = matches!(number, "2" | "3");
    if previous.is_ascii_digit() {
        let digits = before.len() - before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let token = &before[before.len() - digits..];
        let year = digits == 4 && matches!(&token[..2], "10" | "11" | "12" | "13" | "14" | "15" | "16" | "17" | "18" | "19" | "20");
        return !year || before[..before.len() - digits].ends_with(['.', ',', '×']);
    }
    if previous.is_alphabetic() {
        let start = before.char_indices().rev().take_while(|(_, c)| c.is_alphanumeric()).last().map_or(0, |(at, _)| at);
        let word = &before[start..];
        let quantity = before[..start].trim_end().ends_with(|c: char| c.is_ascii_digit() || c == '/');
        return word.chars().any(|c| c.is_ascii_digit()) || word.chars().count() == 1
            || (small && matches!(word, "mm" | "cm" | "km" | "dm" | "nm" | "sin" | "cos" | "tan" | "log" | "ln"))
            || (small && quantity && matches!(word, "ft" | "in" | "yd" | "mi" | "sec" | "miles" | "feet" | "inches" | "meters" | "metres"));
    }
    // "(a + b)²" is a power; "(see below)²" is a note.
    if matches!(previous, ')' | ']') && small {
        let open = before.rfind(['(', '[']).unwrap_or(0);
        return !before[open..].split(|c: char| !c.is_alphabetic()).any(|word| word.chars().count() > 2);
    }
    false
}

/// Read a note marker at this element. Its label replaces the element's text.
pub(crate) fn marker(d: &Document, i: usize, name: &str, b: &Builder, styles: &Styles, raised: bool, math: bool) -> Option<(Mark, String)> {
    if math || !matches!(name, "a" | "sup" | "span" | "small" | "em" | "i" | "b" | "strong" | "font" | "cite") { return None; }
    let declared = is_declared_reference(d, i);
    let own_raised = styles.raises(d, i, name);
    if name != "a" && !own_raised && !declared { return None; }
    let text = d.text(i);
    let mut found = Vec::new();
    let href = if name == "a" { attr(d, i, "href") } else {
        links(d, i, &mut found);
        if found.len() > 1 { return None; }
        found.first().and_then(|&link| attr(d, link, "href"))
    };
    let image_only = text.trim().is_empty();
    if image_only {
        // Some publishers use a small picture as the marker.
        let mut pending = vec![i];
        let mut picture = None;
        while let Some(node) = pending.pop() {
            if matches!(d.local(node), "img" | "image") { picture = Some(node); }
            pending.extend(&d.nodes[node].children);
        }
        let picture = picture.filter(|_| href.is_some() && (declared || found.first().is_some_and(|&link| is_declared_reference(d, link))))?;
        let label = attr(d, picture, "alt").and_then(label).unwrap_or(Label { kind: LabelKind::Symbol, key: "*".into(), shown: "*".into(), bracketed: false });
        return Some(finish(label, href, b));
    }
    let label = label(&text)?;
    let mut raised = raised || own_raised;
    let mut inner = i;
    while let Some(child) = only_child(d, inner).filter(|&child| d.local(child) != "#text") {
        raised |= styles.raises(d, child, &d.local(child).to_ascii_lowercase());
        inner = child;
    }
    let fragment = href.and_then(|href| href.split_once('#')).map(|(_, id)| id.to_ascii_lowercase());
    let linked = fragment.as_deref().filter(|id| !id.is_empty()).is_some_and(|id| {
        let noted = ["fn", "ftn", "_ftn", "_edn", "edn", "en-", "cite_note"].iter().any(|prefix| id.starts_with(prefix)) || id.contains("note");
        match label.kind {
            LabelKind::Number | LabelKind::Symbol if raised || noted || label.kind == LabelKind::Symbol => true,
            LabelKind::Number => label.bracketed && label.key.len() < 4,
            LabelKind::Letter => raised || noted || label.bracketed,
            LabelKind::Symbol => true,
        }
    });
    let unlinked = || raised && match label.kind {
        LabelKind::Number => !is_arithmetic(&b.text, &label.key, &following(d, &b.path)),
        LabelKind::Symbol => true,
        LabelKind::Letter => false,
    };
    // A declared reference may wrap words of the sentence; those stay spoken.
    (declared || linked || unlinked()).then(|| finish(label, href, b))
}

fn finish(label: Label, href: Option<&str>, b: &Builder) -> (Mark, String) {
    let start = b.text.len();
    (Mark { range: start..start + label.shown.len(), kind: label.kind, key: label.key, href: href.map(Into::into),
        leading: is_leading(b, start), back: false }, label.shown)
}

pub(crate) fn is_leading(b: &Builder, start: usize) -> bool {
    let from = b.block_start.min(start);
    !b.text[from..start].chars().any(char::is_alphanumeric)
}

/// Silent ranges that only the finished text reveals: markers that lost their
/// markup, web addresses, and placeholders for missing pictures.
pub(crate) fn plain_text(text: &str, mut skip: Vec<Range<usize>>) -> (Vec<Mark>, Vec<Range<usize>>) {
    skip.sort_unstable_by_key(|range| range.start);
    let mut skip = skip.into_iter().peekable();
    let mut marks: Vec<Mark> = Vec::new();
    let mut silent = Vec::new();
    let leading = |at: usize| !text[text[..at].rfind('\n').map_or(0, |line| line + 1)..at].chars().any(char::is_alphanumeric);
    let mut add = |range: Range<usize>, key: String, kind| {
        let leading = leading(range.start);
        marks.push(Mark { range, kind, key, href: None, leading, back: false });
    };
    let mut resume = 0;
    for (at, c) in text.char_indices() {
        if at < resume { continue; }
        while skip.next_if(|range| range.end <= at).is_some() {}
        if skip.peek().is_some_and(|range| range.start <= at) { continue; }
        let rest = &text[at..];
        let before = &text[..at];
        match c {
            'h' | 'w' | 'f' | 'H' | 'W' if !before.ends_with(char::is_alphanumeric) => {
                let scheme = ["https://", "http://", "ftp://", "www."].iter()
                    .find(|scheme| rest.get(..scheme.len()).is_some_and(|start| start.eq_ignore_ascii_case(scheme)));
                let Some(scheme) = scheme else { continue; };
                let end = rest.find(|c: char| !c.is_ascii() || c.is_whitespace() || matches!(c, '<' | '>' | '"' | '|')).unwrap_or(rest.len());
                let end = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}', '\'', '’', '…']).len();
                if end <= scheme.len() { continue; }
                let mut host = scheme.len();
                if rest[host..end].to_ascii_lowercase().starts_with("www.") { host += 4; }
                let path = rest[host..end].find(['/', '?', '#', ':']).map_or(end, |path| host + path);
                if !rest[host..path].contains('.') || path == host { continue; }
                silent.push(at..at + host);
                if path < end { silent.push(at + path..at + end); }
                resume = at + end;
            }
            '[' => {
                if let Some(word) = ["[Illustration", "[Blank Page", "[Blank page"].iter().find(|word| rest.starts_with(**word)) {
                    silent.push(at..at + word.len());
                    resume = at + word.len();
                    continue;
                }
                let Some(close) = rest.find(']').filter(|close| *close <= 16) else { continue; };
                let Some(found) = label(&rest[..=close]).filter(|found| found.kind == LabelKind::Number && !found.key.split([',', ';', '-', '–', '—']).any(|part| part.len() > 3)) else { continue; };
                let after = rest[close + 1..].chars().next();
                let index = before.chars().next_back().is_some_and(char::is_alphanumeric)
                    && before.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').count() == 1;
                if index || before.ends_with(|c: char| c.is_ascii_digit()) || after.is_some_and(|c| c.is_alphanumeric() || c == '(') { continue; }
                add(at..at + close + 1, found.key, LabelKind::Number);
                resume = at + close + 1;
            }
            '¹' | '²' | '³' | '⁰' | '⁴'..='⁹' => {
                let end = rest.find(|c| plain_digit(c).is_none()).unwrap_or(rest.len());
                let number: String = rest[..end].chars().filter_map(plain_digit).collect();
                resume = at + end;
                if number.len() <= 3 && !before.ends_with(['⁻', '⁺']) && !is_arithmetic(before, &number, &rest[end..]) {
                    add(at..at + end, number, LabelKind::Number);
                }
            }
            '0'..='9' => {
                let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
                resume = at + end;
                let after = &rest[end..];
                if end > 3 || c == '0' { continue; }
                // A marker that a conversion left as plain text: “words.”12 Next
                let closed = after.is_empty() || after.starts_with(|c: char| c.is_whitespace() || matches!(c, '.' | ',' | ';' | ')' | '—'));
                let quoted = before.strip_suffix('”').is_some_and(|quote| quote.ends_with(|c: char| c.is_alphabetic() || matches!(c, '.' | ',' | '!' | '?' | '…' | '’')));
                let sentence = before.strip_suffix(['.', '!', '?']).is_some_and(|word| {
                    let count = word.chars().rev().take_while(|c| c.is_lowercase()).count();
                    let last = &word[word.char_indices().rev().take(count).last().map_or(word.len(), |(at, _)| at)..];
                    count >= 3 && !matches!(last, "vol" | "vols" | "fig" | "figs" | "sec" | "chap" | "part" | "page" | "ver" | "art" | "plate" | "col" | "line" | "book" | "eq" | "note" | "app")
                }) && (after.trim().is_empty() || after.starts_with('\n') || (after.starts_with(char::is_whitespace)
                    && after.trim_start().starts_with(|c: char| c.is_uppercase() || matches!(c, '“' | '‘' | '"'))));
                if closed && (quoted || sentence) { add(at..at + end, rest[..end].to_owned(), LabelKind::Number); }
            }
            '*' | '†' | '‡' => {
                let end = rest.find(|c| c != '*' && c != '†' && c != '‡').unwrap_or(rest.len());
                resume = at + end;
                let next = rest[end..].chars().next();
                let attached = before.ends_with(|c: char| c.is_alphabetic() || matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '”' | '’' | '"' | ')'));
                if attached && next.is_none_or(|c| !c.is_alphanumeric()) {
                    add(at..at + end, rest[..end].to_owned(), LabelKind::Symbol);
                } else if !before.ends_with(char::is_alphanumeric) && next.is_some_and(char::is_alphabetic) {
                    silent.push(at..at + end);
                }
            }
            _ => {}
        }
    }
    (marks, silent)
}

/// Replace silent ranges with spaces. Nothing is returned when all of the text
/// is spoken, and an empty string when none of it is.
pub(crate) fn narration(text: &str, silent: &[Range<usize>]) -> Option<String> {
    if silent.is_empty() { return None; }
    let mut out = String::with_capacity(text.len());
    let mut ranges = silent.to_vec();
    ranges.sort_unstable_by_key(|range| (range.start, range.end));
    let mut at = 0;
    for range in ranges {
        let (start, end) = (range.start.max(at), range.end.min(text.len()));
        if start >= end { continue; }
        out.push_str(&text[at..start]);
        out.extend(std::iter::repeat_n(' ', end - start));
        at = end;
    }
    out.push_str(&text[at..]);
    if out.chars().any(char::is_alphanumeric) { Some(out) } else { Some(String::new()) }
}

/// Note markers as sentences see them, for finding where sentences end.
pub(crate) fn masked(text: &str, offset: usize, marks: &[Mark]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut ranges: Vec<_> = marks.iter().filter(|mark| !mark.leading).map(|mark| mark.range.start + offset..mark.range.end + offset).collect();
    ranges.sort_unstable_by_key(|range| range.start);
    for range in ranges {
        if range.start < at { continue; }
        // "end. ¹ Next" belongs to the sentence that has just ended.
        let before = &text[at..range.start];
        let word = before.trim_end_matches(' ');
        let start = if word.ends_with(['.', '!', '?', '”', '"', '’', ')']) && text[range.end..].starts_with(char::is_whitespace) { at + word.len() } else { range.start };
        out.push_str(&text[at..start]);
        out.extend(std::iter::repeat_n(')', range.end - start));
        at = range.end;
    }
    out.push_str(&text[at..]);
    out
}

/// What the notes pass needs from one chapter. Ranges are sentence indexes.
#[derive(Default)]
pub(crate) struct Found {
    pub marks: Vec<Placed>,
    /// Every link, with the sentence that holds it.
    pub links: Vec<(usize, String)>,
    pub bodies: Vec<Range<usize>>,
    pub reference: Vec<Range<usize>>,
    pub quiet: Vec<Range<usize>>,
    /// The page about the edition, which nobody opens a book to hear.
    pub copyright: bool,
}

pub(crate) struct Placed { pub sentence: usize, pub start: usize, pub end: usize, pub mark: Mark }

fn opens_with(sentence: &Sentence, key: &str) -> bool {
    leading_key(&sentence.text).is_some_and(|(found, _)| found.eq_ignore_ascii_case(key))
}

fn titled(chapter: &Chapter) -> String {
    let heading = chapter.sentences.iter().take(4).find(|sentence| sentence.block_type.as_deref() == Some("heading"));
    let title = heading.map_or_else(|| chapter.title.clone(), Sentence::without_markers);
    title.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

fn is_list_title(title: &str) -> bool {
    matches!(title, "contents" | "table of contents" | "list of illustrations" | "illustrations" | "list of figures" | "list of tables" | "list of maps")
}

/// Match markers to notes, then decide what continuous narration leaves out.
pub(crate) fn settle(chapters: &mut [Chapter], found: &[Found], contents: &[SentenceLink],
    resolve: &dyn Fn(usize, &str) -> Option<(usize, usize, usize)>) -> Vec<Note> {
    let mut notes = Vec::new();
    let mut body: Vec<Vec<bool>> = chapters.iter().map(|chapter| vec![false; chapter.sentences.len()]).collect();
    for (chapter, found) in found.iter().enumerate() {
        for range in &found.bodies { body[chapter][range.clone()].fill(true); }
    }
    let mut returns = Vec::new();
    for (chapter, own) in found.iter().enumerate() {
        for placed in &own.marks {
            let Some(target) = placed.mark.href.as_deref().filter(|href| href.contains('#')).and_then(|href| resolve(chapter, href)) else { continue; };
            let (to, first, last) = target;
            if to == chapter && (first..=last).contains(&placed.sentence) { continue; }
            let make = |back| Note { chapter, sentence: placed.sentence, start: placed.start, end: placed.end,
                target: (to, first), last: if back { first } else { last }, back };
            let later = (to, first) > (chapter, placed.sentence);
            let opens = opens_with(&chapters[to].sentences[first], &placed.mark.key);
            if placed.mark.back || (placed.mark.leading && !(later && opens && !body[chapter][placed.sentence])) {
                returns.push(make(true));
                continue;
            }
            let answered = || found[to].links.iter().filter(|(sentence, _)| (first..=last).contains(sentence)).any(|(_, href)|
                resolve(to, href).is_some_and(|(back, start, _)| back == chapter && start.abs_diff(placed.sentence) <= 1));
            let sentences = &chapters[to].sentences[first..=last];
            let size: usize = sentences.iter().map(|sentence| sentence.text.len()).sum();
            let heading = sentences.iter().any(|sentence| sentence.block_type.as_deref() == Some("heading"));
            if !body[to][first] && size < 20_000 && !heading && (opens || answered()) { body[to][first..=last].fill(true); }
            notes.push(make(false));
        }
    }
    notes.append(&mut returns);

    // "word.*" with a paragraph soon after that starts "* See": plain-text books
    // print their notes this way.
    for (chapter, own) in found.iter().enumerate() {
        let sentences = &chapters[chapter].sentences;
        for placed in own.marks.iter().filter(|placed| placed.mark.kind == LabelKind::Symbol && placed.mark.href.is_none() && !placed.mark.leading) {
            let first = (placed.sentence + 1..sentences.len().min(placed.sentence + 60)).find(|&at| !body[chapter][at]
                && sentences[at].is_block_start && sentences[at].text.strip_prefix(placed.mark.key.as_str())
                    .is_some_and(|rest| rest.trim_start().starts_with(|c: char| c.is_alphanumeric() || matches!(c, '“' | '"' | '‘' | '('))));
            let Some(first) = first else { continue; };
            let last = (first..sentences.len()).find(|&at| sentences[at].is_block_end).unwrap_or(first);
            body[chapter][first..=last].fill(true);
            notes.push(Note { chapter, sentence: placed.sentence, start: placed.start, end: placed.end, target: (chapter, first), last, back: false });
        }
    }

    // Notes without links, by number: first in the same chapter, then in a
    // chapter that holds the whole book's notes.
    let holds_notes: Vec<bool> = chapters.iter().map(|chapter| {
        let title = titled(chapter);
        matches!(title.as_str(), "notes" | "endnotes" | "footnotes" | "end notes" | "chapter notes" | "source notes" | "notes and references" | "references and notes")
            || title.starts_with("notes to ") || title.starts_with("notes on ")
    }).collect();
    struct Entry { chapter: usize, first: usize, last: usize, key: String }
    let mut entries: Vec<Entry> = Vec::new();
    for (chapter, item) in chapters.iter().enumerate() {
        let mut open = false;
        for (index, sentence) in item.sentences.iter().enumerate() {
            let inside = holds_notes[chapter] || body[chapter][index] || sentence.text.starts_with("[Footnote ");
            if !inside || sentence.block_type.as_deref() == Some("heading") { open = false; continue; }
            let key = sentence.is_block_start.then(|| leading_key(&sentence.text)).flatten()
                .filter(|(key, end)| !key.starts_with(|c: char| c.is_ascii_digit())
                    || sentence.text[*end..].starts_with(|c: char| c.is_whitespace() || matches!(c, '.' | ':' | ',')) || sentence.text[..*end].ends_with(']'));
            if let Some((key, _)) = key { entries.push(Entry { chapter, first: index, last: index, key }); open = true; }
            else if open { if let Some(entry) = entries.last_mut() { entry.last = index; } }
            if open { body[chapter][index] = true; }
        }
    }
    let mut used = vec![false; entries.len()];
    let mut pending: Vec<(usize, &Placed)> = Vec::new();
    let mut link = |chapter: usize, placed: &Placed, entry: &Entry| notes.push(Note { chapter, sentence: placed.sentence, start: placed.start,
        end: placed.end, target: (entry.chapter, entry.first), last: entry.last, back: false });
    for (chapter, own) in found.iter().enumerate() {
        for placed in own.marks.iter().filter(|placed| placed.mark.href.is_none() && !placed.mark.back && placed.mark.kind != LabelKind::Symbol && !body[chapter][placed.sentence]) {
            let local = entries.iter().enumerate().position(|(index, entry)| !used[index] && entry.chapter == chapter
                && entry.first > placed.sentence && entry.key == placed.mark.key);
            if let Some(index) = local { used[index] = true; link(chapter, placed, &entries[index]); }
            else if placed.mark.kind == LabelKind::Number { pending.push((chapter, placed)); }
        }
    }
    let number = |key: &str| key.parse::<u32>().ok();
    let mut groups: Vec<Vec<&Entry>> = Vec::new();
    for entry in entries.iter().filter(|entry| holds_notes[entry.chapter]) {
        let continues = groups.last().and_then(|group| group.last()).is_some_and(|last| number(&last.key) < number(&entry.key));
        if !continues { groups.push(Vec::new()); }
        groups.last_mut().expect("a group was just added").push(entry);
    }
    let mut callers: Vec<Vec<(usize, &Placed)>> = Vec::new();
    for item in pending {
        let continues = callers.last().and_then(|group| group.last()).is_some_and(|last|
            (groups.len() == 1 || last.0 == item.0) && number(&last.1.mark.key) < number(&item.1.mark.key));
        if !continues { callers.push(Vec::new()); }
        callers.last_mut().expect("a group was just added").push(item);
    }
    // Numbering that restarts must restart equally often on both sides, or a
    // marker could show some other chapter's note.
    if groups.len() == callers.len() {
        for (group, callers) in groups.iter().zip(&callers) {
            for (chapter, placed) in callers {
                if let Some(entry) = group.iter().find(|entry| entry.key == placed.mark.key) { link(*chapter, placed, entry); }
            }
        }
    }
    notes.sort_by_key(|note| (note.chapter, note.sentence, note.start));

    let mut supplementary = vec![false; chapters.len()];
    for (index, chapter) in chapters.iter_mut().enumerate() {
        let count = chapter.sentences.len();
        let mut aside = std::mem::take(&mut body[index]);
        for range in &found[index].reference { aside[range.clone()].fill(true); }
        // A run of links into the book is a contents list.
        let hidden = usize::from(crate::speech_cursor::first_title_is_duplicate(chapter));
        let mut listed = vec![false; count];
        let mut linked = vec![false; count];
        for link in contents.iter().filter(|link| link.chapter == index) { linked[link.sentence] = true; }
        let mut start = 0;
        while start < count {
            let end = (start..count).find(|&at| !linked[at]).unwrap_or(count);
            if end - start >= 5 {
                let heading = start.checked_sub(1).filter(|&at| at >= hidden && chapter.sentences[at].block_type.as_deref() == Some("heading")
                    && is_list_title(&chapter.sentences[at].text.to_lowercase()));
                listed[heading.unwrap_or(start)..end].fill(true);
            }
            start = end.max(start) + 1;
        }
        let mut quiet = vec![false; count];
        for range in &found[index].quiet { quiet[range.clone()].fill(true); }
        let counted: Vec<usize> = (hidden..count).filter(|&at| !quiet[at] && !chapter.sentences[at].is_silent()
            && chapter.sentences[at].block_type.as_deref() != Some("heading") && chapter.sentences[at].block_type.is_some()).collect();
        let size = |at: &usize| chapter.sentences[*at].text.len();
        let total: usize = counted.iter().map(size).sum();
        let read: usize = counted.iter().filter(|at| !aside[**at]).map(size).sum();
        let read_lists: usize = counted.iter().filter(|at| !aside[**at] && !listed[**at]).map(size).sum();
        let numbered = counted.iter().filter(|at| chapter.sentences[**at].text.contains(|c: char| c.is_ascii_digit())).count();
        let title = titled(chapter);
        let named = is_list_title(&title) || matches!(title.as_str(), "index" | "bibliography" | "works cited" | "references" | "selected bibliography");
        let own_heading = chapter.sentences.iter().skip(1).any(|sentence| sentence.block_type.as_deref() == Some("heading") && !sentence.is_silent());
        // A title page that also lists its chapters still announces its title.
        supplementary[index] = found[index].copyright || total > 0 && (read * 5 < total
            || (read_lists * 5 < total && (named || !own_heading)) || (named && numbered * 2 >= counted.len()));
        for (aside, listed) in aside.iter_mut().zip(listed) { *aside |= listed; }
        for (at, sentence) in chapter.sentences.iter_mut().enumerate() {
            if quiet[at] || (aside[at] && !supplementary[index]) { sentence.spoken = Some(String::new()); }
        }
    }
    // Such a chapter is still read when it is opened directly. A book that is
    // nothing but reference matter plays normally.
    let remaining = chapters.iter().zip(&supplementary).any(|(chapter, skip)| !skip && chapter.linear
        && chapter.sentences.iter().any(|sentence| sentence.block_type.as_deref() == Some("paragraph") && !sentence.is_silent()));
    if remaining {
        for (chapter, skip) in chapters.iter_mut().zip(supplementary) { if skip { chapter.linear = false; } }
    }
    notes
}
