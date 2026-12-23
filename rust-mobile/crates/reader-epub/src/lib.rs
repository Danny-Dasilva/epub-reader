//! EPUB import and structured reading model. Offsets are UTF-8 byte offsets.
//! Images are retained separately from spoken text.
mod archive;
mod encoding;
pub mod navigation;
pub mod notes;
pub mod problem;
mod unspoken;
pub mod speech_cursor;
mod web_import;
mod xml;
use archive::{Archive, EntryError};
use base64::{engine::general_purpose::STANDARD, Engine};
use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
/// For the library's backup files, so that both use one version.
#[doc(hidden)]
pub use zip;
pub use web_import::import_web_book_json;
use xml::Document;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Book {
    pub id: String,
    pub title: String,
    pub author: String,
    pub cover: Option<String>,
    pub chapters: Vec<Chapter>,
    pub toc: Vec<TocItem>,
    /// Contents, links and display names for the reader. Older serialized books omit it.
    #[serde(default)]
    pub navigation: navigation::Navigation,
    /// Chapter files that were missing or damaged and are left out.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unreadable_chapters: usize,
}
fn is_zero(value: &usize) -> bool { *value == 0 }
impl Book {
    /// Whether every position and text range lies inside the book. A stored book
    /// from an untrusted file must pass this before the reader indexes into it.
    pub fn is_consistent(&self) -> bool {
        let sentences = |chapter: usize| self.chapters.get(chapter).map(|chapter| chapter.sentences.len());
        // The start of a chapter without sentences is a valid position too.
        let place = |chapter: usize, sentence: usize| sentences(chapter).is_some_and(|count| sentence < count.max(1));
        !self.chapters.is_empty()
            && self.chapters.iter().all(|chapter| chapter.images.iter().all(|image| image.sentence_index <= chapter.sentences.len())
                && chapter.sentences.iter().all(|sentence| sentence.start_index <= sentence.end_index
                    && sentence.formatting.iter().all(|span| sentence.text.get(span.start_index..span.end_index).is_some())
                    && sentence.spoken.as_ref().is_none_or(|spoken| spoken.is_empty() || spoken.len() == sentence.text.len())))
            && self.navigation.contents.iter().all(|entry| place(entry.chapter, entry.sentence))
            && self.navigation.links.iter().all(|link| place(link.chapter, link.sentence) && place(link.target.0, link.target.1))
            && self.navigation.notes.iter().all(|note| place(note.target.0, note.target.1) && place(note.target.0, note.last)
                && self.chapters.get(note.chapter).and_then(|chapter| chapter.sentences.get(note.sentence))
                    .is_some_and(|sentence| sentence.text.get(note.start..note.end).is_some()))
    }
    /// The name to show for a reading position, preferring the publisher's contents.
    pub fn place_name(&self, chapter: usize, sentence: usize) -> String {
        self.navigation.name_at(chapter, sentence).map(str::trim)
            .or_else(|| self.chapters.get(chapter).map(|chapter| chapter.title.trim()))
            .filter(|name| !name.is_empty()).map(str::to_owned)
            .unwrap_or_else(|| format!("Chapter {}", chapter + 1))
    }
    /// Preferred starting chapter for a new book; supplementary spine items
    /// remain available for direct navigation and saved-position restoration.
    pub fn first_linear_chapter(&self) -> usize {
        self.chapters.iter().position(|chapter| chapter.linear).unwrap_or(0)
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub id: String,
    pub href: String,
    pub title: String,
    pub content: String,
    pub plain_text: String,
    pub sentences: Vec<Sentence>,
    pub images: Vec<ChapterImage>,
    /// False for EPUB spine items marked linear="no". Old serialized books
    /// omitted this field and continue to treat every chapter as linear.
    #[serde(default = "default_linear")]
    pub linear: bool,
}
fn default_linear() -> bool { true }
impl Chapter {
    /// Columns of space before a line of preformatted text, such as a program
    /// listing. Sentences leave it out, and only the chapter's text keeps it.
    pub fn indent(&self, sentence: &Sentence) -> usize {
        let Some((_, space)) = self.line_start(sentence) else { return 0; };
        space.bytes().fold(0, |column, byte| if byte == b'\t' { (column / 4 + 1) * 4 } else { column + 1 })
    }

    /// Whether a block is the next line of the same preformatted text, with no
    /// blank line between them. Other blocks always have one.
    pub fn continues_lines(&self, sentence: &Sentence) -> bool {
        self.line_start(sentence).is_some_and(|(before, _)| before.ends_with('\n') && !before.trim_end_matches([' ', '\t', '\n']).is_empty()
            && !before[..before.len() - 1].trim_end_matches([' ', '\t']).ends_with('\n'))
    }

    /// The text before a block's own line, and the space that line begins with.
    fn line_start(&self, sentence: &Sentence) -> Option<(&str, &str)> {
        let at = sentence.start_index.checked_sub(title_prefix(&self.title).len()).filter(|_| sentence.is_block_start)?;
        let (before, rest) = self.plain_text.split_at_checked(at)?;
        let line = before.trim_end_matches([' ', '\t']).len();
        (rest.starts_with(&sentence.text) && (line == 0 || before[..line].ends_with('\n'))).then(|| before.split_at(line))
    }
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sentence {
    pub id: String,
    pub chapter_id: String,
    pub text: String,
    pub start_index: usize,
    pub end_index: usize,
    pub formatting: Vec<FormattingSpan>,
    pub block_type: Option<String>,
    pub block_level: Option<u8>,
    pub is_block_start: bool,
    pub is_block_end: bool,
    /// What narration reads when it is not all of the text. See `notes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoken: Option<String>,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormattingSpan {
    pub start_index: usize,
    pub end_index: usize,
    #[serde(rename = "type")]
    pub kind: String,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChapterImage {
    pub id: String,
    pub src: String,
    pub alt: String,
    pub sentence_index: usize,
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TocItem {
    pub id: String,
    pub href: String,
    pub label: String,
    pub subitems: Vec<TocItem>,
}

#[derive(Debug, Clone)]
struct Item {
    href: String,
    media_type: String,
    properties: String,
}
fn attr<'a>(d: &'a Document, i: usize, key: &str) -> Option<&'a str> {
    d.nodes[i].attrs.get(key).map(String::as_str)
}
fn attr_has_token(d: &Document, i: usize, key: &str, token: &str) -> bool {
    attr(d, i, key).is_some_and(|value| {
        value.split_whitespace().any(|part| part.eq_ignore_ascii_case(token))
    })
}
const INVALID_URL: &str = "invalid EPUB resource URL";
fn normalize_path(base: &str, href: &str) -> Result<String, String> {
    let raw = href.split(['#', '?']).next().unwrap_or("");
    // A literal colon in the first segment can introduce a URI scheme, but
    // colons in later relative path segments are valid filename characters.
    // Check before decoding so an escaped colon remains path data.
    if raw.split('/').next().is_some_and(|first| first.contains(':')) {
        return Err("external or absolute EPUB resource URL".into());
    }
    let href = percent_decode_str(raw)
        .decode_utf8()
        .map_err(|_| INVALID_URL)?;
    let encoded_scheme_with_slash = href
        .split_once(":/")
        .is_some_and(|(prefix, _)| !prefix.contains('/'));
    if href.starts_with('/') || href.contains('\\') || encoded_scheme_with_slash {
        return Err("external or absolute EPUB resource URL".into());
    }
    let joined = format!("{base}{href}");
    let mut parts = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err("EPUB path escapes archive".into());
                }
            }
            _ => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}
fn dir(path: &str) -> &str {
    path.rfind('/').map(|i| &path[..=i]).unwrap_or("")
}
fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Keep punctuation already present in a title; append a sentence terminator
/// only when the last character before closing quotes/brackets is not one.
fn title_prefix(title: &str) -> String {
    let end = title
        .trim_end()
        .trim_end_matches(['"', '\'', '”', '’', ')', ']', '}', '」', '』', '】']);
    let punctuation = if end.ends_with(['.', '!', '?', '…', '。', '！', '？']) {
        ""
    } else {
        "."
    };
    format!("{title}{punctuation}\n\n")
}
fn book_id(title: &str, author: &str) -> String {
    let mut hash = 0i32;
    for c in format!("{title}-{author}").to_lowercase().encode_utf16() {
        hash = hash.wrapping_mul(31).wrapping_add(c as i32)
    }
    let mut n = (hash as i64).unsigned_abs();
    if n == 0 {
        return "0".into();
    }
    let mut digits = Vec::new();
    while n > 0 {
        digits.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize] as char);
        n /= 36;
    }
    digits.iter().rev().collect()
}
fn data_url(archive: &Archive<'_>, path: &str, media: &str) -> Option<String> {
    archive
        .read(path)
        .ok()
        .map(|bytes| format!("data:{media};base64,{}", STANDARD.encode(bytes)))
}
fn image_media(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "svg" => "image/svg+xml",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => "image/png",
    }
}

/// Accept a bounded, strict base64 image URL embedded in chapter markup.
/// Other data types and malformed encodings are not usable reader images.
fn embedded_image_url(src: &str) -> Option<String> {
    use std::io::Read;
    const MAX_ENCODED_BYTES: usize = 64 * 1024 * 1024;
    if !src.get(..5)?.eq_ignore_ascii_case("data:") { return None; }
    let (header, data) = src[5..].split_once(',')?;
    let (media, encoding) = header.split_once(';')?;
    if !encoding.eq_ignore_ascii_case("base64") || data.is_empty() || data.len() > MAX_ENCODED_BYTES {
        return None;
    }
    let media = media.to_ascii_lowercase();
    if !matches!(media.as_str(), "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/svg+xml") {
        return None;
    }
    // Validate through a fixed-size buffer rather than allocating an entire
    // decoded image merely to check its base64 syntax. Consume to EOF so
    // invalid trailing data after an otherwise valid prefix is rejected.
    let mut decoded = base64::read::DecoderReader::new(data.as_bytes(), &STANDARD);
    let mut scratch = [0u8; 8192];
    let mut nonempty = false;
    loop {
        match decoded.read(&mut scratch) {
            Ok(0) => break,
            Ok(_) => nonempty = true,
            Err(_) => return None,
        }
    }
    if !nonempty { return None; }
    Some(format!("data:{media};base64,{data}"))
}

fn package_document(zip: &Archive<'_>) -> Result<(String, Document), String> {
    let container = Document::parse(&zip.text("META-INF/container.xml")?)
        .map_err(|e| format!("invalid EPUB container: {e}"))?;
    let root = container
        .first("rootfile")
        .ok_or("EPUB container has no rootfile")?;
    let package_path = normalize_path(
        "",
        attr(&container, root, "full-path").ok_or("EPUB container has no package path")?,
    )?;
    let opf = Document::parse(&zip.text(&package_path)?).map_err(|e| format!("invalid EPUB package: {e}"))?;
    Ok((package_path, opf))
}

fn title_and_author(opf: &Document) -> (String, String) {
    let metadata = |name: &str| {
        opf.first(name)
            .map(|i| clean(&opf.text(i)))
            .filter(|s| !s.is_empty())
    };
    (metadata("title").unwrap_or("Unknown Title".into()), metadata("creator").unwrap_or("Unknown Author".into()))
}

/// Title and author from the package alone, without reading any chapter.
pub fn read_title_and_author(reader: impl std::io::Read + std::io::Seek) -> Result<(String, String), String> {
    Ok(title_and_author(&package_document(&Archive::open_reader(reader)?)?.1))
}

/// Paths of the entries that META-INF/encryption.xml lists. Books commonly list
/// only obfuscated fonts, which this reader does not use.
fn encrypted_entries(zip: &Archive<'_>) -> Result<HashSet<String>, String> {
    let text = match zip.text("META-INF/encryption.xml") {
        Ok(text) => text,
        Err(EntryError::Limit(error)) => return Err(error),
        Err(EntryError::Unreadable(_)) => return Ok(HashSet::new()),
    };
    let Ok(document) = Document::parse(&text) else { return Ok(HashSet::new()); };
    Ok((1..document.nodes.len()).filter(|&i| document.local(i) == "CipherReference")
        .filter_map(|i| attr(&document, i, "URI"))
        // The paths start at the root of the archive, not at this file.
        .filter_map(|uri| normalize_path("", uri.trim_start_matches('/')).ok()).collect())
}

fn manifest_items(opf: &Document) -> HashMap<String, Item> {
    let mut manifest = HashMap::new();
    for i in 1..opf.nodes.len() {
        if opf.local(i) == "item" {
            if let (Some(id), Some(href)) = (attr(&opf, i, "id"), attr(&opf, i, "href")) {
                manifest.insert(
                    id.to_owned(),
                    Item {
                        href: href.to_owned(),
                        media_type: attr(&opf, i, "media-type").unwrap_or("").into(),
                        properties: attr(&opf, i, "properties").unwrap_or("").into(),
                    },
                );
            }
        }
    }
    manifest
}

fn cover_item<'a>(opf: &Document, manifest: &'a HashMap<String, Item>) -> Option<&'a Item> {
    let cover_id = (1..opf.nodes.len())
        .find(|&i| opf.local(i) == "meta" && attr(&opf, i, "name") == Some("cover"))
        .and_then(|i| attr(&opf, i, "content"));
    manifest
        .iter()
        .filter(|(_, item)| item.properties.split_whitespace().any(|p| p == "cover-image"))
        .min_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, item)| item)
        .or_else(|| cover_id.and_then(|id| manifest.get(id)))
}

fn package_cover(zip: &Archive<'_>, opf: &Document, package_path: &str, manifest: &HashMap<String, Item>, limit: Option<u64>) -> Option<String> {
    cover_item(opf, manifest).and_then(|it| {
        normalize_path(dir(&package_path), &it.href)
            .ok()
            .and_then(|path| {
                let media = if it.media_type.is_empty() { image_media(&path) } else { &it.media_type };
                if let Some(limit) = limit {
                    zip.read_bounded(&path, limit).ok()
                        .map(|bytes| format!("data:{media};base64,{}", STANDARD.encode(bytes)))
                } else { data_url(zip, &path, media) }
            })
    })
}

/// Stream a cover into a caller-owned temporary file without buffering the
/// image or entire EPUB. The archive's existing per-entry limits still apply.
pub fn copy_cover_from_reader(reader: impl std::io::Read + std::io::Seek,
    output: &mut impl std::io::Write) -> Result<bool, String> {
    let zip = Archive::open_reader(reader)?;
    let (package_path, opf) = package_document(&zip)?;
    let manifest = manifest_items(&opf);
    let Some(item) = cover_item(&opf, &manifest) else { return Ok(false); };
    let path = normalize_path(dir(&package_path), &item.href)?;
    let media = if item.media_type.is_empty() { image_media(&path) } else { &item.media_type };
    if !media.starts_with("image/") { return Ok(false); }
    zip.copy_to(&path, output)?;
    Ok(true)
}

/// Extract a cover without parsing chapter documents or constructing a book.
/// The same archive limits and cover selection rules apply as a full import.
pub fn extract_cover(bytes: &[u8]) -> Result<Option<String>, String> {
    let zip = Archive::open(bytes)?;
    let (package_path, opf) = package_document(&zip)?;
    let manifest = manifest_items(&opf);
    Ok(package_cover(&zip, &opf, &package_path, &manifest, None))
}

/// Extract a cover from a seekable EPUB without loading the whole file.
/// Covers larger than 5 MiB are omitted for bounded thumbnail preparation.
pub fn extract_cover_from_reader(reader: impl std::io::Read + std::io::Seek) -> Result<Option<String>, String> {
    let zip = Archive::open_reader(reader)?;
    let (package_path, opf) = package_document(&zip)?;
    let manifest = manifest_items(&opf);
    // Android's thumbnail decoder accepts an 8 MiB data URL; bound source
    // bytes before allocating the base64 representation.
    Ok(package_cover(&zip, &opf, &package_path, &manifest, Some(5 * 1024 * 1024)))
}

/// Parse EPUB bytes. Archive entries and expanded size are limited to reduce zip-bomb risk.
pub fn parse_epub(bytes: &[u8]) -> Result<Book, String> {
    parse_archive(Archive::open(bytes)?, &|| false)
}

/// Parse with a tighter expanded-archive limit for optional background work.
/// The normal per-entry and archive limits remain in force as well.
pub fn parse_epub_with_expanded_limit(bytes: &[u8], expanded_limit: u64) -> Result<Book, String> {
    parse_epub_with_expanded_limit_and_cancel(bytes, expanded_limit, &|| false)
}

/// Optional background parsing can stop between expensive chapter operations.
pub fn parse_epub_with_expanded_limit_and_cancel(bytes: &[u8], expanded_limit: u64, cancelled: &dyn Fn() -> bool) -> Result<Book, String> {
    if cancelled() { return Err("EPUB parse cancelled".into()); }
    parse_archive(Archive::open_limited(bytes, expanded_limit)?, cancelled)
}

fn parse_archive(zip: Archive<'_>, cancelled: &dyn Fn() -> bool) -> Result<Book, String> {
    if cancelled() { return Err("EPUB parse cancelled".into()); }
    let (package_path, opf) = package_document(&zip)?;
    let (title, author) = title_and_author(&opf);
    let manifest = manifest_items(&opf);
    let encrypted = encrypted_entries(&zip)?;
    let cover = package_cover(&zip, &opf, &package_path, &manifest, None);
    if cancelled() { return Err("EPUB parse cancelled".into()); }
    let mut chapters = Vec::new();
    let mut marks = Vec::new();
    let mut found = Vec::new();
    let mut stylesheets = HashMap::new();
    let mut unreadable = Vec::new();
    for i in 1..opf.nodes.len() {
        if opf.local(i) != "itemref" {
            continue;
        }
        let Some(id) = attr(&opf, i, "idref") else {
            continue;
        };
        let Some(item) = manifest.get(id) else {
            continue;
        };
        if cancelled() { return Err("EPUB parse cancelled".into()); }
        let path = match normalize_path(dir(&package_path), &item.href) {
            Err(error) if error == INVALID_URL => { unreadable.push(error); continue; }
            path => path?,
        };
        if encrypted.contains(&path) { return Err(problem::COPY_PROTECTED.into()); }
        // Leave out a chapter that is missing or damaged. Positions, contents and
        // note links below all count only the chapters that were kept.
        let content = match zip.text(&path) {
            Err(EntryError::Unreadable(error)) => { unreadable.push(error); continue; }
            content => content?,
        };
        if cancelled() { return Err("EPUB parse cancelled".into()); }
        let html = Document::parse(&content)
            .or_else(|_| Document::parse_html(&content))
            .map_err(|e| format!("{path}: {e}"))?;
        let styles = chapter_styles(&zip, &html, &path, &mut stylesheets);
        if let Some((mut chapter, chapter_marks, chapter_notes)) =
            extract_chapter_marks(&zip, &html, &path, id, &item.href, content, chapters.len(), styles)
        {
            chapter.linear = !attr(&opf, i, "linear").is_some_and(|value| value.eq_ignore_ascii_case("no"));
            chapters.push(chapter);
            marks.push(chapter_marks);
            found.push(chapter_notes)
        }
        if cancelled() { return Err("EPUB parse cancelled".into()); }
    }
    if let Some(error) = unreadable.first().filter(|_| chapters.is_empty()) {
        return Err(format!("{} {error}", problem::NO_READABLE_TEXT));
    }
    let nav_item = manifest
        .values()
        .find(|item| item.properties.split_whitespace().any(|s| s == "nav"));
    let ncx_item = opf
        .first("spine")
        .and_then(|i| attr(&opf, i, "toc"))
        .and_then(|id| manifest.get(id))
        .or_else(|| {
            manifest
                .values()
                .find(|item| item.media_type == "application/x-dtbncx+xml")
        });
    let load_navigation = |item: &Item| {
        let path = normalize_path(dir(&package_path), &item.href).ok()?;
        let document = Document::parse(&zip.text(&path).ok()?).ok()?;
        Some((document, path))
    };
    let (toc, toc_path) = nav_item
        .and_then(load_navigation)
        .map(|(d, path)| (parse_nav(&d), path))
        .filter(|(items, _)| !items.is_empty())
        .or_else(|| ncx_item.and_then(load_navigation).map(|(d, path)| (parse_ncx(&d), path)))
        .unwrap_or_default();
    let mut navigation = navigation::Navigation::new(&chapters, &marks, &toc, &toc_path);
    let places = navigation::Places::new(&marks);
    navigation.notes = notes::settle(&mut chapters, &found, &navigation.links,
        &|chapter, href| places.resolve(&marks[chapter].path, href));
    if cancelled() { return Err("EPUB parse cancelled".into()); }
    Ok(Book {
        id: book_id(&title, &author),
        title,
        author,
        cover,
        chapters,
        toc,
        navigation,
        unreadable_chapters: unreadable.len(),
    })
}
#[derive(Default)]
struct Builder {
    text: String,
    formats: Vec<(usize, usize, String)>,
    blocks: Vec<(usize, usize, String, Option<u8>)>,
    images: Vec<(usize, String, String)>,
    /// Element IDs, with the element that shows what each one names.
    anchors: Vec<(usize, String, Option<usize>)>,
    links: Vec<(usize, usize, String)>,
    /// Text range of each block element.
    extents: HashMap<usize, (usize, usize)>,
    /// Elements being read, each with the index of the child being read.
    path: Vec<(usize, usize)>,
    block_start: usize,
    marks: Vec<notes::Mark>,
    /// Text that is shown and not read aloud, besides note markers.
    silent: Vec<std::ops::Range<usize>>,
    code: Vec<std::ops::Range<usize>>,
    bodies: Vec<std::ops::Range<usize>>,
    reference: Vec<std::ops::Range<usize>>,
    quiet: Vec<std::ops::Range<usize>>,
    drawings: Vec<std::ops::Range<usize>>,
    styles: notes::Styles,
}
impl Builder {
    /// Trailing whitespace may already contain inline-image anchors. When a
    /// block separator replaces it, keep those anchors at the trimmed edge so
    /// they remain before the next block instead of moving into later prose.
    fn truncate_text(&mut self, end: usize) {
        self.text.truncate(end);
        // Traversal records anchors in nondecreasing order, so earlier
        // images cannot be affected once a position is already in range.
        for (position, _, _) in self.images.iter_mut().rev() {
            if *position <= end { break; }
            *position = end;
        }
    }
}
fn add_text(b: &mut Builder, s: &str) {
    for c in s.chars() {
        // Hyphenation hints and zero-width marks would split words in search
        // and narration. Joiners stay, because some scripts need them.
        if matches!(c, '\u{ad}' | '\u{200b}' | '\u{2060}' | '\u{feff}') { continue; }
        if c.is_whitespace() {
            if !b.text.is_empty() && !b.text.ends_with(char::is_whitespace) {
                b.text.push(' ')
            }
        } else {
            b.text.push(c)
        }
    }
}

/// Recognize simple inline `display: none !important` declarations. The
/// important priority matters: this extractor does not load stylesheets, and
/// their important rules could override a non-important inline declaration.
/// A displayed child cannot override an ancestor's display property. Do not
/// interpret styles containing quotes, escapes, comments or nested values;
/// a partial CSS parser must not mistake those constructs for declarations.
fn inline_display_none(style: &str) -> bool {
    fn css_trim(s: &str) -> &str {
        s.trim_matches([' ', '\t', '\n', '\r', '\u{000c}'])
    }
    if style.contains("/*") || style.bytes().any(|c| matches!(c, b'\'' | b'"' | b'\\' | b'(' | b')' | b'[' | b']' | b'{' | b'}')) {
        return false;
    }
    let mut display: Option<(bool, bool)> = None;
    for declaration in style.split(';') {
        let Some((name, value)) = declaration.split_once(':') else { continue };
        if !css_trim(name).eq_ignore_ascii_case("display") { continue; }
        let value = css_trim(value);
        let (value, important) = match value.rsplit_once('!') {
            Some((value, priority)) if css_trim(priority).eq_ignore_ascii_case("important") => (css_trim(value), true),
            Some(_) => continue,
            None => (value, false),
        };
        if value.is_empty() { continue; }
        if display.is_none_or(|(_, previous_important)| important || !previous_important) {
            display = Some((value.eq_ignore_ascii_case("none"), important));
        }
    }
    display.is_some_and(|(none, important)| none && important)
}

/// Subtrees excluded from rendered and narrated chapter content. Reuse the
/// same policy when selecting a synthetic chapter title. A note that the book
/// hides, to show it as a pop-up, stays available to its marker.
fn excluded_subtree(d: &Document, i: usize, name: &str, styles: &notes::Styles) -> bool {
    attr_has_token(d, i, "epub:type", "pagebreak")
        || attr_has_token(d, i, "role", "doc-pagebreak")
        || notes::is_print_number(d, i)
        || matches!(name, "head" | "style" | "script" | "nav" | "noscript" | "template")
        || unspoken::is_fallback(name)
        || ((attr(d, i, "hidden").is_some()
            || attr(d, i, "style").is_some_and(inline_display_none)
            || styles.hides(d, i, name)) && !notes::is_note_body(d, i, name))
}

/// The rules from a chapter's own style elements and linked stylesheets.
fn chapter_styles(zip: &Archive<'_>, d: &Document, path: &str, cache: &mut HashMap<String, std::rc::Rc<notes::Stylesheet>>) -> notes::Styles {
    let mut styles = notes::Styles::default();
    let Some(head) = d.first("head") else { return styles; };
    for &i in &d.nodes[head].children {
        if d.local(i).eq_ignore_ascii_case("style") {
            styles.0.push(notes::Stylesheet::parse(&d.text(i)).into());
        } else if d.local(i).eq_ignore_ascii_case("link") && attr_has_token(d, i, "rel", "stylesheet") {
            let Some(file) = attr(d, i, "href").and_then(|href| normalize_path(dir(path), href).ok()) else { continue; };
            let sheet = cache.entry(file).or_insert_with_key(|file| {
                let css = zip.read_bounded(file, 2 * 1024 * 1024).unwrap_or_default();
                notes::Stylesheet::parse(&String::from_utf8_lossy(&css)).into()
            });
            styles.0.push(sheet.clone());
        }
    }
    styles
}

fn is_block(name: &str) -> bool {
    matches!(name, "p" | "li" | "blockquote" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "div" | "section" | "article" | "main"
        | "aside" | "header" | "footer" | "figure" | "figcaption" | "table" | "caption" | "tr" | "dl" | "dt" | "dd" | "pre")
}

/// The element that an ID stands for: a note's own list item or paragraph, not
/// the empty anchor inside it. A term's text is in the definition after it.
fn anchor_owner(d: &Document, i: usize, name: &str, path: &[(usize, usize)]) -> Option<usize> {
    let owner = if is_block(name) { i } else {
        let blocks = || path.iter().rev().map(|&(node, _)| node).take(8);
        blocks().find(|&node| matches!(d.local(node), "li" | "dd" | "dt" | "aside" | "tr"))
            .or_else(|| blocks().find(|&node| is_block(d.local(node))))?
    };
    if d.local(owner) != "dt" { return Some(owner); }
    let parent = path.iter().rev().map(|&(node, _)| node).find(|&node| d.nodes[node].children.contains(&owner))?;
    d.nodes[parent].children.iter().copied().skip_while(|&node| node != owner).find(|&node| d.local(node) == "dd").or(Some(owner))
}

/// What surrounds an element while a chapter is read.
#[derive(Clone, Copy, Default)]
struct Inside { ruby: bool, pre: bool, math: bool, math_has_primary: bool, svg: bool, raised: bool, columns: bool }

fn visit(d: &Document, i: usize, b: &mut Builder) {
    visit_inside(d, i, b, Inside::default());
}

fn visit_inside(d: &Document, i: usize, b: &mut Builder, inside: Inside) {
    let Inside { ruby: inside_ruby, pre: inside_pre, math: inside_math, math_has_primary, svg: inside_svg, raised, columns } = inside;
    let n = &d.nodes[i];
    if n.name == "#text" {
        if inside_pre {
            // Preserve preformatted line breaks and indentation. XML/HTML
            // normally normalize CRLF before this point; handle a remaining
            // CR or CRLF as a single newline as well.
            let mut chars = n.text.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '\r' {
                    if chars.peek() == Some(&'\n') { chars.next(); }
                    b.text.push('\n');
                } else {
                    b.text.push(c);
                }
            }
        } else {
            add_text(b, &n.text);
        }
        return;
    }
    let name = d.local(i).to_ascii_lowercase();
    // The HTML fallback can retain an XHTML prefix as part of the tag name.
    // XML parsing already supplies the local name for namespaced elements.
    let math_name = name.rsplit(':').next().unwrap_or(&name);
    // SVG title and desc provide accessibility labels, not rendered text.
    // This reader does not narrate those labels; preserve visible SVG text.
    if inside_svg && matches!(math_name, "title" | "desc") {
        return;
    }
    let inside_svg = inside_svg || math_name == "svg";
    // MathML semantics can include TeX, content MathML, or other alternate
    // encodings alongside the expression. They are metadata, not extra prose.
    // If no primary expression exists, retain the annotation as a fallback.
    if math_has_primary && matches!(math_name, "annotation" | "annotation-xml") {
        return;
    }
    let inside_math = inside_math || math_name == "math";
    let math_has_primary = inside_math && math_name == "semantics" &&
        n.children.iter().any(|&child| {
            let name = d.local(child).rsplit(':').next().unwrap_or("");
            !name.eq_ignore_ascii_case("#text") && !name.eq_ignore_ascii_case("annotation")
                && !name.eq_ignore_ascii_case("annotation-xml")
        });
    // The flat reader does not yet render ruby annotations. Appending their
    // text to the base would interleave pronunciation and parenthesis markup
    // into both the visible prose and its narration. Keep the base and its
    // nested formatting; omit annotations only within a ruby container.
    if inside_ruby && matches!(name.as_str(), "rt" | "rp" | "rtc") {
        return;
    }
    let inside_ruby = inside_ruby || name == "ruby";
    let inside_pre = inside_pre || name == "pre";
    // EPUB pagination markers describe a position in a print edition, not
    // body prose. Some publishers put a visible numeral inside the marker;
    // including that label makes narration speak page numbers mid-sentence.
    // Do not infer pagination from numeric text alone.
    // Hidden elements are not part of the rendered book. Including their
    // descendants can duplicate alternate text or read concealed answers.
    // Do not use aria-hidden here: it affects accessibility rather than visual
    // rendering and visible text must remain available to the reader.
    if excluded_subtree(d, i, &name, &b.styles) {
        return;
    }
    add_anchors(d, i, &name, b);
    if name == "img" || name == "image" || (inside_svg && math_name == "image") {
        // Only a picture among words can stand for some of them.
        let block = b.path.iter().rev().map(|&(node, _)| node).find(|&node| is_block(d.local(node)));
        let words = block.is_some_and(|block| !clean(&d.text(block)).is_empty());
        if let Some(letters) = unspoken::pictured_letters(d, i).filter(|_| words) {
            b.text.push_str(&letters);
            return;
        }
        if let Some(src) = attr(d, i, "src").or_else(|| attr(d, i, "href")).or_else(|| attr(d, i, "xlink:href")) {
            b.images.push((
                b.text.len(),
                src.into(),
                attr(d, i, "alt").unwrap_or("").into(),
            ));
            let heading = block.is_some_and(|block| matches!(d.local(block), "h1" | "h2" | "h3" | "h4" | "h5" | "h6"));
            if let Some(title) = unspoken::pictured_heading(d, i).filter(|_| heading && !words) { b.text.push_str(&title); }
        }
        return;
    }
    if name == "br" {
        if !b.text.is_empty() && !b.text.ends_with('\n') {
            b.text.push('\n');
        }
        return;
    }
    // A thematic break is a block boundary even when a publisher puts it
    // between inline text nodes. Ignoring it joins the two sides into a
    // single word and a single spoken utterance.
    if name == "hr" {
        if !b.text.trim_end().is_empty() {
            // Do not truncate whitespace here: already recorded image and
            // formatting offsets refer to the current buffer positions.
            if !b.text.ends_with('\n') { b.text.push('\n'); }
            if !b.text.ends_with("\n\n") { b.text.push('\n'); }
        }
        return;
    }
    // Show a note marker as a small raised label whatever its markup was. It
    // is never part of the sentence that narration reads.
    let marker = notes::marker(d, i, &name, b, &b.styles, raised, inside_math);
    if let Some((mark, shown)) = marker {
        let mut inner = n.children.clone();
        while let Some(node) = inner.pop() {
            add_anchors(d, node, &d.local(node).to_ascii_lowercase(), b);
            inner.extend(&d.nodes[node].children);
        }
        b.text.push_str(&shown);
        b.formats.push((mark.range.start, mark.range.end, notes::MARKER.into()));
        b.marks.push(mark);
        return;
    }
    let lowered = name == "sub" || (inside_math && math_name == "msub");
    if name == "sup" || name == "sub" {
        if let Some(digits) = unspoken::shifted_digits(&d.text(i), !lowered) {
            b.text.push_str(&digits);
            return;
        }
    }
    if inside_math && matches!(math_name, "msup" | "msub") {
        let parts: Vec<usize> = n.children.iter().copied().filter(|&child| d.nodes[child].name != "#text").collect();
        if let Some(digits) = parts.get(1).filter(|_| parts.len() == 2).and_then(|&shifted| unspoken::shifted_digits(&d.text(shifted), !lowered)) {
            visit_inside(d, parts[0], b, inside);
            b.text.push_str(&digits);
            return;
        }
    }
    // These elements are block-level by default. Many EPUBs use divs or
    // sections instead of paragraphs; omitting their boundaries joins words
    // from adjacent blocks in both the reader and synthesized narration.
    // CSS display overrides are not interpreted by this text-only extractor.
    // A chapter's header and footer can contain its actual title or prose;
    // they are not necessarily page furniture and must not be discarded.
    let container_block = matches!(name.as_str(), "div" | "section" | "article" | "main" | "aside" | "header" | "footer" | "figure" | "figcaption" | "table" | "caption" | "tr" | "dl" | "dt" | "dd" | "pre");
    // Cells are separate pieces of visible content even when the XHTML has
    // no whitespace between tags. Keep them on the row without joining words.
    if matches!(name.as_str(), "td" | "th")
        && b.text.chars().next_back().is_some_and(|c| !c.is_whitespace())
    {
        b.text.push_str(if columns { " · " } else { " " });
    }
    let block = match name.as_str() {
        "p" => Some(("paragraph", None)),
        "li" => Some(("list-item", None)),
        "blockquote" => Some(("blockquote", None)),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => Some(("heading", name[1..].parse::<u8>().ok())),
        _ if container_block => Some(("paragraph", None)),
        _ => None,
    };
    if block.is_some() && !b.text.is_empty() && !b.text.ends_with('\n') {
        // Keep the existing buffer: cloning all accumulated chapter text at
        // every block boundary is quadratic for long chapters.
        let end = b.text.trim_end().len();
        b.truncate_text(end);
        b.text.push_str("\n\n")
    }
    let start = b.text.len();
    let outer_block = b.block_start;
    if block.is_some() { b.block_start = start; }
    let marks_before = b.marks.len();
    let raised = raised || name == "sup";
    let columns = if name == "table" { unspoken::is_data_table(d, i) } else { columns };
    // Browsers add the quotation marks; many publishers type them as well.
    let quoted = name == "q" && !clean(&d.text(i)).starts_with(['“', '"', '‘', '\'', '«']);
    if quoted { b.text.push('“'); }
    if inside_math && math_name == "msqrt" { b.text.push('√'); }
    b.path.push((i, 0));
    for (at, &c) in n.children.iter().enumerate() {
        if let Some(last) = b.path.last_mut() { last.1 = at; }
        visit_inside(d, c, b, Inside { ruby: inside_ruby, pre: inside_pre, math: inside_math, math_has_primary, svg: inside_svg, raised, columns });
        // Without a bar, "a/b" and "ab" would look the same.
        if inside_math && math_name == "mfrac" && at + 1 < n.children.len() && !b.text.ends_with(char::is_whitespace)
            && d.nodes[n.children[at + 1]].name != "#text" { b.text.push('/'); }
    }
    if name == "q" && quoted { b.text.push('”'); }
    b.path.pop();
    b.block_start = outer_block;
    let end = b.text.trim_end().len();
    if end > start {
        if name == "sup" && b.marks.len() > marks_before + 1 && !b.text[start..end].chars().any(char::is_alphabetic) {
            // Commas between markers that share one superscript.
            b.silent.push(start..end);
        }
        if name == "a" && notes::is_return_link(d, i) {
            b.formats.push((start, end, notes::MARKER.into()));
            let leading = notes::is_leading(b, start);
            b.marks.push(notes::Mark { range: start..end, kind: notes::LabelKind::Symbol, key: String::new(),
                href: attr(d, i, "href").map(Into::into), leading, back: true });
        }
        if matches!(name.as_str(), "pre" | "code" | "kbd" | "samp") { b.code.push(start..end); }
        if matches!(name.as_str(), "del" | "s" | "strike" | "button") || (name == "tr" && columns)
            || (name == "pre" && unspoken::is_listing(d, i, &b.text[start..end]))
            || (math_name == "math" && unspoken::is_long_formula(d, i, &b.text[start..end])) { b.silent.push(start..end); }
        // Labels scattered over a drawing.
        if math_name == "svg" { b.drawings.push(start..end); }
        if notes::is_citation(d, i, &b.text[start..end]) {
            b.formats.push((start, end, notes::MARKER.into()));
            b.silent.push(start..end);
        }
        if notes::is_note_body(d, i, &name) { b.bodies.push(start..end); }
        if notes::is_reference_matter(d, i, &name) { b.reference.push(start..end); }
        if notes::is_boilerplate(d, i) { b.quiet.push(start..end); }
        if block.is_some() { b.extents.insert(i, (start, end)); }
    }
    let kind = match name.as_str() {
        "b" | "strong" => Some("bold"),
        "i" | "em" => Some("italic"),
        "u" => Some("underline"),
        _ => None,
    };
    if let Some(kind) = kind {
        if end > start {
            b.formats.push((start, end, kind.into()))
        }
    }
    if name == "a" && end > start {
        if let Some(href) = attr(d, i, "href") { b.links.push((start, end, href.into())); }
    }
    if let Some((kind, level)) = block {
        if end > start {
            if name == "pre" {
                // Reader layouts join sentences in the same block with a
                // space, so give each explicit preformatted line its own
                // block while retaining any intra-line sentence splitting.
                let mut offset = start;
                for line in b.text[start..end].split_inclusive('\n') {
                    let line_end = line.trim_end().len();
                    if !line[..line_end].trim().is_empty() {
                        b.blocks.push((offset, offset + line_end, kind.into(), level));
                    }
                    offset += line.len();
                }
            } else {
                b.blocks.push((start, end, kind.into(), level));
            }
        }
    }
    // Separate a following inline sibling from every block, not only from
    // containers: <h1>Title</h1><span>Subtitle</span> otherwise becomes
    // "TitleSubtitle" when the source contains no intervening whitespace.
    if block.is_some() && end > start && !b.text.ends_with('\n') {
        b.truncate_text(end);
        b.text.push_str("\n\n");
    }
}

fn add_anchors(d: &Document, i: usize, name: &str, b: &mut Builder) {
    for key in ["id", "xml:id", "name"] {
        if let Some(id) = attr(d, i, key).filter(|_| key != "name" || name == "a") {
            let owner = anchor_owner(d, i, name, &b.path);
            b.anchors.push((b.text.len(), id.into(), owner));
        }
    }
}

fn visible_heading_title(d: &Document, root: usize, styles: &notes::Styles) -> Option<String> {
    // Preserve h1-before-h2-before-h3 precedence, while skipping excluded
    // ancestors and deriving text with the same filtering as the chapter.
    for wanted in ["h1", "h2", "h3"] {
        let mut pending = vec![root];
        while let Some(i) = pending.pop() {
            let name = d.local(i).to_ascii_lowercase();
            if excluded_subtree(d, i, &name, styles) {
                continue;
            }
            if name == wanted {
                let mut heading = Builder { styles: styles.clone(), ..Default::default() };
                visit(d, i, &mut heading);
                // A note on the heading is not part of the chapter's name.
                let mut title = heading.text;
                for mark in heading.marks.iter().rev() { title.replace_range(mark.range.clone(), ""); }
                let title = clean(&title);
                if !title.is_empty() && !title.chars().all(|c| c.is_ascii_digit()) {
                    return Some(title);
                }
            }
            pending.extend(d.nodes[i].children.iter().rev().copied());
        }
    }
    None
}

fn document_title(d: &Document) -> Option<String> {
    let html = d.nodes[0].children.iter().copied()
        .find(|&node| d.local(node).eq_ignore_ascii_case("html"))?;
    let head = d.nodes[html].children.iter().copied()
        .find(|&node| d.local(node).eq_ignore_ascii_case("head"))?;
    let title = d.nodes[head].children.iter().copied()
        .find(|&node| d.local(node).eq_ignore_ascii_case("title"))?;
    let text = clean(&d.text(title));
    (!text.is_empty() && !text.bytes().all(|byte| byte.is_ascii_digit())).then_some(text)
}

fn numbered_filename_title(title: &str, path: &str) -> bool {
    fn words(text: &str) -> impl Iterator<Item = &str> {
        text.split(|c: char| matches!(c, '.' | '-' | '_') || c.is_whitespace())
            .filter(|word| !word.is_empty())
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((stem, _)) = name.rsplit_once('.') else { return false; };
    if !words(stem).next().is_some_and(|word| word.bytes().all(|byte| byte.is_ascii_digit())) {
        return false;
    }
    let matches_title = |stem| {
        let mut title_words = words(title);
        words(stem).all(|word| title_words.next().is_some_and(|part| part.eq_ignore_ascii_case(word)))
            && title_words.next().is_none()
    };
    // EPUB conversion tools can append a numbered split suffix to the file
    // while retaining the unsplit filename as the document title.
    matches_title(stem) || stem.rsplit_once("_split").is_some_and(|(unsplit, number)|
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) && matches_title(unsplit))
}

/// Translate an index saved by the reader when it used the visible heading
/// for the synthetic title. The chapter body starts after two newlines in
/// both layouts, so its sentence boundaries and relative indexes are stable.
pub fn migrate_heading_title_position(chapter: &Chapter, index: usize, sentence: usize) -> usize {
    let Ok(doc) = Document::parse(&chapter.content).or_else(|_| Document::parse_html(&chapter.content)) else {
        return sentence;
    };
    if document_title(&doc).as_deref() != Some(chapter.title.as_str()) {
        return sentence;
    }
    let legacy_title = visible_heading_title(&doc, doc.first("body").unwrap_or(0), &notes::Styles::default())
        .unwrap_or_else(|| format!("Chapter {}", index + 1));
    remap_title_position(chapter, &legacy_title, sentence)
}

/// Translate a position saved when a numbered filename served as the title.
pub fn migrate_filename_title_position(chapter: &Chapter, previous_title: &str, sentence: usize) -> usize {
    if previous_title == chapter.title {
        return sentence;
    }
    let name = chapter.href.split(['#', '?']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
    let Ok(name) = percent_decode_str(name).decode_utf8() else { return sentence; };
    if !numbered_filename_title(previous_title, &name) {
        return sentence;
    }
    let Ok(doc) = Document::parse(&chapter.content).or_else(|_| Document::parse_html(&chapter.content)) else {
        return sentence;
    };
    if document_title(&doc).as_deref() != Some(previous_title) {
        return sentence;
    }
    remap_title_position(chapter, previous_title, sentence)
}

fn remap_title_position(chapter: &Chapter, old_title: &str, sentence: usize) -> usize {
    if old_title == chapter.title {
        return sentence;
    }
    let old_prefix = title_prefix(old_title);
    let old_count = sentence_ranges(&old_prefix).into_iter()
        .map(|(start, end)| split_long(&old_prefix, start, end).len())
        .sum::<usize>();
    let new_prefix = title_prefix(&chapter.title);
    let new_count = chapter.sentences.iter()
        .take_while(|item| item.start_index < new_prefix.len())
        .count();
    if sentence < old_count {
        sentence.min(new_count.saturating_sub(1))
    } else {
        (sentence - old_count).saturating_add(new_count)
    }
}

/// Trim whitespace without detaching combining marks from a whitespace base.
fn trim_grapheme_range(text: &str, start: usize, end: usize) -> Option<(usize, usize)> {
    use unicode_segmentation::UnicodeSegmentation;
    let part = &text[start..end];
    if part.is_ascii() {
        let trimmed = part.trim();
        return if trimmed.is_empty() { None } else {
            let first = part.len() - part.trim_start().len();
            Some((start + first, start + first + trimmed.len()))
        };
    }
    let keep = |g: &str| !g.chars().all(char::is_whitespace);
    let (first, _) = part.grapheme_indices(true).find(|(_, g)| keep(g))?;
    let (last, cluster) = part.grapheme_indices(true).rev().find(|(_, g)| keep(g))?;
    Some((start + first, start + last + cluster.len()))
}

fn sentence_ranges(text: &str) -> Vec<(usize, usize)> { sentence_ranges_with(text, &[]) }

/// "Fig. 2", "pp. 12–15" and "vol. IV" are one reference. These abbreviations
/// can also end a sentence, so only a number after them joins the two.
fn refers_to_number(abbreviation: &str, next: &str) -> bool {
    let number = next.trim_start_matches(['(', '[', '§']).starts_with(|c: char| c.is_ascii_digit());
    let roman = || {
        let word = next.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
        // "I" is more often the pronoun, unless the reference ends with it.
        let rest = next[word.len()..].trim_start();
        !word.is_empty() && word.bytes().all(|b| b"IVXLC".contains(&b))
            && (word != "I" || rest.is_empty() || rest.starts_with(|c: char| !c.is_alphabetic()) || rest.starts_with("of "))
    };
    match abbreviation {
        "fig" | "figs" | "vol" | "vols" | "ch" | "chap" | "chaps" | "bk" | "bks" | "pt" | "pts" | "sec" | "secs" | "art" | "arts" | "pl" =>
            number || roman(),
        "pp" | "no" | "nos" | "nr" | "eq" | "eqs" | "eqn" | "eqns" | "para" | "paras" | "ex" | "exs" | "ll" | "vv" | "nn" | "ver"
        | "tab" | "app" | "ca" | "approx" | "al" | "tel" | "rm" | "stat" => number,
        _ => false,
    }
}

/// `markers` holds the ends of note markers, in order. Publishers often set the
/// next sentence straight after one, with no space between.
fn sentence_ranges_with(text: &str, markers: &[usize]) -> Vec<(usize, usize)> {
    use unicode_segmentation::UnicodeSegmentation;
    let mut ranges = Vec::new();
    let mut start = 0;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    // Most books are ASCII-heavy. For Unicode, advance one grapheme iterator
    // only as far as the next candidate terminator instead of allocating a
    // second full-chapter index.
    let mut grapheme_boundaries = (!text.is_ascii()).then(|| {
        text.grapheme_indices(true).map(|(i, _)| i).chain(std::iter::once(text.len())).peekable()
    });
    for (idx, &(i, c)) in chars.iter().enumerate() {
        if i < start { continue; }
        if !matches!(c, '.' | '!' | '?' | '。' | '！' | '？' | '\n') {
            continue;
        }
        let mut end = i + c.len_utf8();
        if c == '.' {
            let before = &text[start..i];
            let last = before
                .split_whitespace()
                .last()
                .unwrap_or("")
                // Opening quotation marks and brackets are not part of an
                // abbreviation; otherwise dialogue like “Dr. Lee” is split
                // after the title and becomes two separate utterances.
                .trim_start_matches(['"', '\'', '“', '‘', '(', '[', '{', '「', '『', '【'])
                .to_ascii_lowercase();
            // An initialism followed by a lowercase word (e.g. “U.S.
            // government”) is a continuation. A following uppercase word is
            // ambiguous, so do not silently merge two possible sentences.
            let mut parts = last.split('.');
            let first = parts.next().unwrap_or("");
            let initialism = first.len() == 1
                && first.as_bytes()[0].is_ascii_alphabetic()
                && parts.clone().next().is_some()
                && parts.all(|part| part.len() == 1 && part.as_bytes()[0].is_ascii_alphabetic());
            let next = text[end..].trim_start_matches(|c: char| c.is_whitespace() && c != '\n');
            let initialism_continues =
                initialism && next.chars().next().is_some_and(char::is_lowercase);
            if matches!(
                last.as_str(),
                "mr" | "mrs"
                    | "ms"
                    | "dr"
                    | "prof"
                    | "rev"
                    | "hon"
                    | "gen"
                    | "col"
                    | "lt"
                    | "capt"
                    | "sgt"
                    | "adm"
                    | "mt"
                    | "jan"
                    | "feb"
                    | "mar"
                    | "apr"
                    | "aug"
                    | "sep"
                    | "sept"
                    | "oct"
                    | "nov"
                    | "dec"
                    | "sr"
                    | "jr"
                    | "st"
                    | "vs"
                    | "gov"
                    | "messrs"
                    | "cf"
                    | "viz"
                    | "e.g"
                    | "i.e"
            ) || (last == "etc" && next.chars().next().is_some_and(char::is_lowercase))
                || refers_to_number(&last, next)
                || initialism_continues
                || (last.chars().count() == 1 && last.chars().all(char::is_alphabetic))
                || (i > 0
                    && text[..i].chars().last().is_some_and(|c| c.is_ascii_digit())
                    && text[end..]
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_digit()))
            {
                continue;
            }
        }
        if c != '\n' {
            let mut next = idx + 1;
            while next < chars.len() && matches!(chars[next].1, '"' | '\'' | '”' | '’' | ')' | ']' | '}' | '」' | '』' | '】' | '）')
            {
                end = chars[next].0 + chars[next].1.len_utf8();
                next += 1
            }
            // A punctuation character or closing quote can itself carry a
            // variation selector or combining mark. Include its entire
            // grapheme before deciding whether the next sentence begins.
            if let Some(boundaries) = grapheme_boundaries.as_mut() {
                while boundaries.peek().is_some_and(|&v| v < end) { boundaries.next(); }
                end = *boundaries.peek().expect("end-of-text grapheme boundary");
            }
            let following = text[end..].chars().next();
            // CJK full-width sentence terminators do not require a following
            // space. Keep adjacent terminators together (e.g. "？！").
            let cjk_terminator = matches!(c, '。' | '！' | '？');
            let after_marker = markers.binary_search(&end).is_ok()
                && following.is_some_and(|c| c.is_uppercase() || matches!(c, '“' | '‘' | '"'));
            if !after_marker && following.is_some_and(|v| !v.is_whitespace()
                && (!cjk_terminator || matches!(v, '.' | '!' | '?' | '。' | '！' | '？')))
            {
                continue;
            }
        }
        if let Some(range) = trim_grapheme_range(text, start, end) {
            ranges.push(range)
        }
        start = end;
    }
    if let Some(range) = trim_grapheme_range(text, start, text.len()) {
        ranges.push(range)
    }
    ranges
}
fn split_long(text: &str, start: usize, end: usize) -> Vec<(usize, usize)> {
    use unicode_segmentation::UnicodeSegmentation;
    const MAX: usize = 200;
    let mut result = Vec::new();
    let mut p = start;
    // Scan the whole range for ASCII only once. Repeating this (or counting
    // every remaining character) for each piece makes a long paragraph
    // quadratic in length, even though each proposed cut is near MAX.
    let is_ascii = text[start..end].is_ascii();
    while text[p..end].chars().nth(MAX).is_some() {
        let mut cut = p;
        let mut fallback = p;
        for (n, (off, c)) in text[p..end].char_indices().enumerate() {
            if n >= MAX {
                break;
            }
            if c.is_whitespace() {
                fallback = p + off + c.len_utf8()
            }
            if n >= MAX / 2 && matches!(c, ',' | ';' | ':' | '—') {
                cut = p + off + c.len_utf8()
            }
        }
        if cut == p {
            cut = fallback
        }
        if cut == p {
            cut = p + text[p..end]
                .char_indices()
                .nth(MAX)
                .map(|x| x.0)
                .unwrap_or(end - p)
        }
        // A character limit can fall inside a user-perceived character: for
        // example between a base and combining accent, or inside a ZWJ emoji.
        // Prefer the preceding grapheme boundary. If the first grapheme alone
        // exceeds the soft limit, keep it intact and make forward progress.
        if is_ascii {
            // CRLF is the only multi-code-point ASCII grapheme cluster.
            if cut < end && text.as_bytes()[cut - 1] == b'\r' && text.as_bytes()[cut] == b'\n' {
                cut = if cut - 1 > p { cut - 1 } else { cut + 1 };
            }
        } else {
            let wanted = cut - p;
            let mut previous = 0;
            let mut boundary = None;
            for (offset, _) in text[p..end].grapheme_indices(true).skip(1) {
                if offset >= wanted {
                    boundary = Some(if offset == wanted || previous == 0 { offset } else { previous });
                    break;
                }
                previous = offset;
            }
            cut = p + boundary.unwrap_or(end - p);
        }
        if let Some(range) = trim_grapheme_range(text, p, cut) {
            result.push(range)
        }
        p = cut;
    }
    if let Some(range) = trim_grapheme_range(text, p, end) {
        result.push(range)
    }
    result
}
fn extract_chapter_marks(
    zip: &Archive<'_>,
    d: &Document,
    path: &str,
    id: &str,
    href: &str,
    content: String,
    index: usize,
    styles: notes::Styles,
) -> Option<(Chapter, navigation::Marks, notes::Found)> {
    let root = d.first("body").unwrap_or(0);
    let title = match document_title(d) {
        Some(title) if !numbered_filename_title(&title, path) => Some(title),
        fallback => visible_heading_title(d, root, &styles).or(fallback),
    }.unwrap_or_else(|| format!("Chapter {}", index + 1));
    let mut b = Builder { styles, ..Default::default() };
    visit(d, root, &mut b);
    // Ordinary text never begins with whitespace, but a leading <pre> can
    // deliberately begin with indentation. Preserve its byte offsets.
    b.truncate_text(b.text.trim_end().len());
    if b.text.is_empty() && b.images.is_empty() {
        return None;
    }
    let plain_text = b.text.clone();
    let prefix = title_prefix(&title);
    let offset = prefix.len();
    let spoken = format!("{prefix}{}", b.text);
    let (plain, silent) = notes::plain_text(&b.text,
        b.code.iter().cloned().chain(b.marks.iter().map(|mark| mark.range.clone())).collect());
    for mark in &plain { b.formats.push((mark.range.start, mark.range.end, notes::MARKER.into())); }
    b.marks.extend(plain);
    b.marks.sort_by_key(|mark| mark.range.start);
    b.silent.extend(silent);
    b.silent.extend(unspoken::spans(&b.text));
    // A fixed-layout page may have no words outside its drawing.
    if b.drawings.iter().map(|range| range.len()).sum::<usize>() * 2 < b.text.len() { b.silent.append(&mut b.drawings); }
    b.silent.extend(b.marks.iter().map(|mark| mark.range.clone()));
    b.silent.sort_unstable_by_key(|range| (range.end, range.start));
    let mut all_ranges = Vec::new();
    if !b.text.is_empty() {
        // A marker after a full stop must not hide the end of the sentence.
        let masked = notes::masked(&spoken, offset, &b.marks);
        let ends: Vec<usize> = b.marks.iter().filter(|mark| !mark.leading).map(|mark| mark.range.end + offset).collect();
        for (start, end) in sentence_ranges_with(&masked, &ends) {
            all_ranges.extend(split_long(&masked, start, end));
        }
    }
    let sentences = all_ranges
        .iter()
        .enumerate()
        .map(|(n, &(start, end))| {
            let formatting = b
                .formats
                .iter()
                .filter_map(|(s, e, kind)| {
                    let s = s + offset;
                    let e = e + offset;
                    if s < end && e > start {
                        Some(FormattingSpan {
                            start_index: s.saturating_sub(start),
                            end_index: e.min(end) - start,
                            kind: kind.clone(),
                        })
                    } else {
                        None
                    }
                })
                .collect();
            let block = b
                .blocks
                .iter()
                .find(|(s, e, _, _)| s + offset < end && e + offset > start);
            let (block_type, block_level, is_block_start, is_block_end) =
                if let Some((s, e, kind, level)) = block {
                    let first = n == 0 || all_ranges[n - 1].1 <= s + offset;
                    let last = n + 1 == all_ranges.len() || all_ranges[n + 1].0 >= e + offset;
                    (Some(kind.clone()), *level, first, last)
                } else {
                    (None, None, false, false)
                };
            let text = &spoken[start..end];
            let silent: Vec<_> = b.silent[b.silent.partition_point(|range| range.end + offset <= start)..].iter()
                .map(|range| range.start + offset..range.end + offset).take_while(|range| range.start < end)
                .map(|range| range.start.saturating_sub(start)..range.end.min(end) - start).collect();
            Sentence {
                spoken: notes::narration(text, &silent),
                id: format!("{id}-s{n}"),
                chapter_id: id.into(),
                text: text.into(),
                start_index: start,
                end_index: end,
                formatting,
                block_type,
                block_level,
                is_block_start,
                is_block_end,
            }
        })
        .collect::<Vec<_>>();
    let images = b
        .images
        .iter()
        .enumerate()
        .filter_map(|(n, (pos, src, alt))| {
            let found = if src.get(..5).is_some_and(|prefix| prefix.eq_ignore_ascii_case("data:")) {
                embedded_image_url(src)
            } else {
                normalize_path(dir(path), src).ok().and_then(|path| data_url(zip, &path, image_media(&path)))
            };
            // Readers show the description where a picture cannot be shown.
            let src = found.or_else(|| (!alt.trim().is_empty()).then(String::new))?;
            let at = pos + offset;
            let sentence_index = all_ranges
                .iter()
                .position(|(s, _)| *s >= at)
                .unwrap_or(sentences.len());
            Some(ChapterImage {
                id: format!("{id}-img{n}"),
                src,
                alt: alt.clone(),
                sentence_index,
            })
        })
        .collect();
    // Sentences that a range of text covers. Blocks and sentences share edges.
    let covered = |range: &std::ops::Range<usize>| {
        let first = all_ranges.partition_point(|(_, end)| *end <= range.start + offset);
        first..all_ranges.partition_point(|(start, _)| *start < range.end + offset).max(first)
    };
    // An ID above the first text is the chapter's start, including its images.
    let mut starts: Vec<(usize, usize)> = b.blocks.iter().map(|(start, end, _, _)| (*start, *end)).collect();
    starts.sort_unstable();
    let mut anchors = HashMap::new();
    for (position, id, owner) in b.anchors {
        let sentence = if b.text.get(..position).is_none_or(|before| before.trim().is_empty()) { 0 }
            else { all_ranges.partition_point(|(_, end)| *end <= position + offset).min(all_ranges.len().saturating_sub(1)) };
        // An anchor in an empty paragraph names the paragraph after it.
        let extent = owner.and_then(|owner| b.extents.get(&owner).copied())
            .or_else(|| starts.get(starts.partition_point(|(start, _)| *start < position)).copied());
        let extent = extent.map_or(sentence..sentence, |(start, end)| covered(&(start..end)));
        let extent = if extent.is_empty() { sentence..sentence + 1 } else { extent };
        anchors.entry(id).or_insert(navigation::Anchor { sentence, extent });
    }
    // Only a sentence that is mostly link acts as one, so a reference inside prose still plays.
    let mut found = notes::Found::default();
    let mut links = Vec::new();
    for (start, end, href) in b.links {
        found.links.push((covered(&(start..end)).start, href.clone()));
        let (start, end) = (start + offset, end + offset);
        let first = all_ranges.partition_point(|(_, sentence_end)| *sentence_end <= start);
        for (index, (from, to)) in all_ranges.iter().enumerate().skip(first).take_while(|(_, (from, _))| *from < end) {
            if (end.min(*to) - start.max(*from)) * 2 > to - from { links.push((index, href.clone())); }
        }
    }
    found.bodies = b.bodies.iter().map(covered).collect();
    found.reference = b.reference.iter().map(covered).collect();
    found.quiet = b.quiet.iter().map(covered).collect();
    found.copyright = unspoken::is_copyright_page(&title, &plain_text)
        || (plain_text.len() < 9000 && (0..d.nodes.len()).any(|i| attr_has_token(d, i, "epub:type", "copyright-page") || attr_has_token(d, i, "role", "doc-copyright-page")));
    for mark in b.marks {
        let sentence = covered(&mark.range).start;
        if let Some(href) = &mark.href { found.links.push((sentence, href.clone())); }
        let Some(&(from, to)) = all_ranges.get(sentence) else { continue; };
        let (start, end) = (mark.range.start + offset, mark.range.end + offset);
        if start >= from && end <= to { found.marks.push(notes::Placed { sentence, start: start - from, end: end - from, mark }); }
    }
    let marks = navigation::Marks { path: path.into(), anchors, links };
    Some((Chapter {
        id: id.into(),
        href: href.into(),
        title,
        content,
        plain_text,
        sentences,
        images,
        linear: true,
    }, marks, found))
}
fn child_named(d: &Document, parent: usize, name: &str) -> Option<usize> {
    d.nodes[parent]
        .children
        .iter()
        .copied()
        .find(|&i| d.local(i).eq_ignore_ascii_case(name))
}
fn parse_nav(d: &Document) -> Vec<TocItem> {
    let nav = (1..d.nodes.len())
        .find(|&i| {
            d.local(i) == "nav"
                && (attr(d, i, "epub:type")
                    .is_some_and(|t| t.split_whitespace().any(|x| x == "toc"))
                    || attr(d, i, "role") == Some("doc-toc"))
        })
        .or_else(|| d.first("nav"));
    fn list(d: &Document, ol: usize, next: &mut usize) -> Vec<TocItem> {
        let mut out = Vec::new();
        for &li in &d.nodes[ol].children {
            if d.local(li) != "li" {
                continue;
            }
            let anchor = child_named(d, li, "a").or_else(|| child_named(d, li, "span"));
            let children = child_named(d, li, "ol")
                .map(|nested| list(d, nested, next))
                .unwrap_or_default();
            if let Some(a) = anchor {
                let id = attr(d, a, "id")
                    .map(str::to_owned)
                    .or_else(|| attr(d, li, "id").map(str::to_owned))
                    .unwrap_or_else(|| {
                        let id = format!("toc-{}", *next);
                        *next += 1;
                        id
                    });
                out.push(TocItem {
                    id,
                    href: attr(d, a, "href").unwrap_or("").into(),
                    label: clean(&d.text(a)),
                    subitems: children,
                });
            } else {
                out.extend(children);
            }
        }
        out
    }
    nav.and_then(|n| child_named(d, n, "ol"))
        .map(|ol| list(d, ol, &mut 0))
        .unwrap_or_default()
}
fn parse_ncx(d: &Document) -> Vec<TocItem> {
    fn points(d: &Document, parent: usize, next: &mut usize) -> Vec<TocItem> {
        d.nodes[parent]
            .children
            .iter()
            .copied()
            .filter(|&i| d.local(i) == "navPoint")
            .map(|i| {
                let id = attr(d, i, "id").map(str::to_owned).unwrap_or_else(|| {
                    let id = format!("toc-{}", *next);
                    *next += 1;
                    id
                });
                let label = child_named(d, i, "navLabel")
                    .map(|n| clean(&d.text(n)))
                    .unwrap_or_default();
                let href = child_named(d, i, "content")
                    .and_then(|n| attr(d, n, "src"))
                    .unwrap_or("")
                    .to_owned();
                TocItem {
                    id,
                    href,
                    label,
                    subitems: points(d, i, next),
                }
            })
            .collect()
    }
    d.first("navMap")
        .map(|i| points(d, i, &mut 0))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn extract_chapter(zip: &Archive<'_>, d: &Document, path: &str, id: &str, href: &str, content: String, index: usize) -> Option<Chapter> {
        extract_chapter_marks(zip, d, path, id, href, content, index, chapter_styles(zip, d, path, &mut HashMap::new())).map(|(chapter, _, _)| chapter)
    }

    #[test]
    fn cover_extraction_does_not_parse_chapters_and_matches_full_import() {
        use std::io::{Cursor, Write};
        let image = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub"))
            .unwrap().read("images/red.png").unwrap();
        let make_book = |chapter: &[u8]| {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            let container = br#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#;
            let package = br#"<package><metadata><title>Cover</title></metadata><manifest><item id="cover" href="cover.png" media-type="image/png" properties="cover-image"/><item id="chapter" href="chapter.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="chapter"/></spine></package>"#;
            for (name, data) in [("META-INF/container.xml", container.as_slice()), ("book.opf", package.as_slice()),
                ("cover.png", image.as_slice()), ("chapter.xhtml", chapter)] {
                zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(data).unwrap();
            }
            zip.finish().unwrap().into_inner()
        };
        let valid = make_book(b"<html><body><p>Words.</p></body></html>");
        let extracted = extract_cover(&valid).unwrap();
        assert!(extracted.as_deref().is_some_and(|cover| cover.starts_with("data:image/png;base64,")));
        assert_eq!(extracted, parse_epub(&valid).unwrap().cover);
        let invalid_chapter = make_book(&[0xff, 0xfe, 0xff]);
        assert_eq!(extract_cover(&invalid_chapter).unwrap(), extracted);
        assert!(parse_epub(&invalid_chapter).is_err());
        assert!(extract_cover(b"not a zip").is_err());
    }

    #[test]
    fn seekable_cover_extraction_does_not_read_unrelated_large_entries() {
        use std::io::{Cursor, Read, Seek, SeekFrom, Write};
        use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
        struct CountingReader { inner: Cursor<Vec<u8>>, bytes: Arc<AtomicUsize> }
        impl Read for CountingReader {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let count = self.inner.read(buf)?;
                self.bytes.fetch_add(count, Ordering::Relaxed);
                Ok(count)
            }
        }
        impl Seek for CountingReader {
            fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> { self.inner.seek(position) }
        }
        let image = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub"))
            .unwrap().read("images/red.png").unwrap();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let container = br#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#;
        let package = br#"<package><manifest><item id="cover" href="cover.png" media-type="image/png" properties="cover-image"/></manifest></package>"#;
        for (name, data) in [("META-INF/container.xml", container.as_slice()), ("book.opf", package.as_slice()),
            ("cover.png", image.as_slice())] {
            zip.start_file(name, options).unwrap(); zip.write_all(data).unwrap();
        }
        zip.start_file("unrelated.bin", options).unwrap();
        zip.write_all(&vec![0; 4 * 1024 * 1024]).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        let expected = extract_cover(&bytes).unwrap();
        let read = Arc::new(AtomicUsize::new(0));
        let actual = extract_cover_from_reader(CountingReader { inner: Cursor::new(bytes), bytes: read.clone() }).unwrap();
        assert_eq!(actual, expected);
        assert!(actual.is_some());
        assert!(read.load(Ordering::Relaxed) < 256 * 1024, "unrelated entry was read");
    }

    #[test]
    fn background_cover_extraction_skips_oversized_cover_before_reading_it() {
        use std::io::{Cursor, Write};
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let container = br#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#;
        let package = br#"<package><manifest><item id="cover" href="cover.png" media-type="image/png" properties="cover-image"/></manifest></package>"#;
        for (name, data) in [("META-INF/container.xml", container.as_slice()), ("book.opf", package.as_slice())] {
            zip.start_file(name, options).unwrap(); zip.write_all(data).unwrap();
        }
        zip.start_file("cover.png", options).unwrap();
        zip.write_all(&vec![0; 5 * 1024 * 1024 + 1]).unwrap();
        let bytes = zip.finish().unwrap().into_inner();
        assert!(extract_cover(&bytes).unwrap().is_some());
        assert_eq!(extract_cover_from_reader(Cursor::new(&bytes)).unwrap(), None);
        struct CountWrites(usize);
        impl Write for CountWrites {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> { self.0 += data.len(); Ok(data.len()) }
            fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
        }
        let mut output = CountWrites(0);
        assert!(copy_cover_from_reader(Cursor::new(&bytes), &mut output).unwrap());
        assert_eq!(output.0, 5 * 1024 * 1024 + 1);
        struct FailWrites;
        impl Write for FailWrites {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> { Err(std::io::Error::other("disk full")) }
            fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
        }
        assert!(copy_cover_from_reader(Cursor::new(bytes), &mut FailWrites).is_err());
    }

    #[test]
    fn svg_accessibility_metadata_is_not_mixed_with_visible_text() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html xmlns:s="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><body><p>α Before.</p><s:svg><s:title>BADTITLE</s:title><s:desc>BADDESC</s:desc><s:text><b>猫 visible.</b></s:text><s:image xlink:href="images/red.png" alt="svg image"/></s:svg><p>After.</p><p><desc>ordinary desc</desc> <title>ordinary title</title>.</p></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let mut builder = Builder::default();
            visit(&doc, doc.first("body").unwrap(), &mut builder);
            assert!(builder.images.iter().all(|(position, _, _)| builder.text.is_char_boundary(*position)));
            assert!(builder.formats.iter().all(|(start, end, _)| builder.text.is_char_boundary(*start) && builder.text.is_char_boundary(*end)));
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            assert!(!chapter.plain_text.contains("BAD"));
            assert!(chapter.plain_text.contains("ordinary desc"));
            assert!(chapter.plain_text.contains("ordinary title"));
            let visible = chapter.sentences.iter().find(|s| s.text.contains("猫 visible.")).unwrap();
            let bold = visible.formatting.iter().find(|f| f.kind == "bold").unwrap();
            assert_eq!(&visible.text[bold.start_index..bold.end_index], "猫 visible.");
            let after = chapter.sentences.iter().position(|s| s.text == "After.").unwrap();
            assert_eq!(chapter.images.iter().map(|image| (image.alt.as_str(), image.sentence_index)).collect::<Vec<_>>(), [("svg image", after)]);
        }
    }

    #[test]
    fn mathml_alternate_annotations_do_not_duplicate_primary_text() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        // The prefix must work in XML and when retained as a literal prefix
        // by the HTML5 fallback. An ordinary annotation outside MathML stays.
        let content = r#"<html xmlns:m="http://www.w3.org/1998/Math/MathML"><body><p>Start <m:math><m:semantics><m:mrow><b>α</b><m:mo>+</m:mo><m:mi>x</m:mi></m:mrow><m:annotation encoding="application/x-tex">BADTEX</m:annotation><m:annotation-xml encoding="application/mathml-content+xml"><m:ci>BADXML</m:ci></m:annotation-xml></m:semantics></m:math> end <annotation>keep</annotation>.</p></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "Start α+x end keep.");
            let sentence = chapter.sentences.iter().find(|s| s.text.contains('α')).unwrap();
            let bold = sentence.formatting.iter().find(|f| f.kind == "bold").unwrap();
            assert_eq!(&sentence.text[bold.start_index..bold.end_index], "α");
            assert!(chapter.sentences.iter().all(|s| !s.text.contains("BAD")));
        }
    }

    #[test]
    fn mathml_annotation_only_fallback_and_unrelated_semantics_are_preserved() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html><body><p><math><semantics><annotation>fallback</annotation></semantics></math> <semantics><annotation>ordinary</annotation></semantics>.</p></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "fallback ordinary.");
        }
    }

    #[test]
    fn image_before_a_following_block_stays_before_it_after_trailing_space_trim() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = "<html><body><pre><i>Before.</i>    <img src=\"data:image/png;base64,YQ==\" alt=\"first\"/><img src=\"data:image/png;base64,Yg==\" alt=\"second\"/></pre><p><b>After.</b></p></body></html>";
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let mut builder = Builder::default();
            visit(&doc, doc.first("body").unwrap(), &mut builder);
            let text_len = builder.text.len();
            assert!(builder.images.iter().all(|(position, _, _)| *position <= text_len && builder.text.is_char_boundary(*position)));
            assert!(builder.formats.iter().all(|(start, end, _)| start < end && *end <= text_len && builder.text.is_char_boundary(*start) && builder.text.is_char_boundary(*end)));
            assert!(builder.blocks.iter().all(|(start, end, _, _)| start < end && *end <= text_len && builder.text.is_char_boundary(*start) && builder.text.is_char_boundary(*end)));
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            let after = chapter.sentences.iter().position(|s| s.text == "After.").unwrap();
            assert_eq!(chapter.images.iter().map(|image| (image.alt.as_str(), image.sentence_index)).collect::<Vec<_>>(), vec![("first", after), ("second", after)]);
            let sentence = &chapter.sentences[after];
            assert!(sentence.formatting.iter().any(|span| &sentence.text[span.start_index..span.end_index] == "After."));
            assert_eq!(sentence.block_type.as_deref(), Some("paragraph"));
            assert!(sentence.is_block_start && sentence.is_block_end);
            let spoken = format!("{}{}", title_prefix(&chapter.title), chapter.plain_text);
            for sentence in &chapter.sentences {
                assert_eq!(&spoken[sentence.start_index..sentence.end_index], sentence.text);
            }
        }
    }

    #[test]
    fn preformatted_lines_keep_separation_indentation_and_offsets() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = "<html><body><pre>  First <b>bright</b> line\r\n    Second <img src=\"data:image/png;base64,YQ==\" alt=\"mark\"/>line</pre><span>After.</span></body></html>";
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "  First bright line\n    Second line\n\nAfter.");
            let texts: Vec<_> = chapter.sentences.iter().map(|sentence| sentence.text.as_str()).collect();
            assert_eq!(&texts[texts.len() - 3..], ["First bright line", "Second line", "After."]);
            let first = &chapter.sentences[chapter.sentences.len() - 3];
            assert!(first.formatting.iter().any(|span| span.kind == "bold" && &first.text[span.start_index..span.end_index] == "bright"));
            assert!(first.is_block_start && first.is_block_end);
            let second = &chapter.sentences[chapter.sentences.len() - 2];
            assert!(second.is_block_start && second.is_block_end);
            assert_eq!(chapter.images.len(), 1);
            assert_eq!(chapter.images[0].sentence_index, chapter.sentences.len() - 1);
        }
    }

    #[test]
    fn preformatted_line_blocks_keep_sentences_on_the_same_line_together() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = "<html><body><pre>First. Again!\nNext.</pre></body></html>";
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            let lines = &chapter.sentences[chapter.sentences.len() - 3..];
            assert_eq!(lines.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(), ["First.", "Again!", "Next."]);
            assert!(lines[0].is_block_start && !lines[0].is_block_end);
            assert!(!lines[1].is_block_start && lines[1].is_block_end);
            assert!(lines[2].is_block_start && lines[2].is_block_end);
        }
    }

    #[test]
    fn imports_mathml_annotations_through_xml_and_html_fallback() {
        use std::io::{Cursor, Read, Write};
        let original = include_bytes!("../../../../e2e/fixtures/sample-image.epub");
        for separator in [" ", "&nbsp;"] {
            let content = format!(r#"<html xmlns:M="http://www.w3.org/1998/Math/MathML"><body><p>Before{separator}<M:Math><M:Semantics><M:Mrow><b>α</b><M:Mi>x</M:Mi></M:Mrow><M:Annotation>duplicate</M:Annotation><M:Annotation-Xml><M:Mi>alternate</M:Mi></M:Annotation-Xml></M:Semantics></M:Math> after.</p></body></html>"#);
            if separator == "&nbsp;" { assert!(Document::parse(&content).is_err()); }
            let mut input = zip::ZipArchive::new(Cursor::new(original)).unwrap();
            let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for i in 0..input.len() {
                let mut entry = input.by_index(i).unwrap();
                let name = entry.name().unwrap().into_owned();
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                if name == "chapter1.xhtml" { bytes = content.as_bytes().to_vec(); }
                output.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                output.write_all(&bytes).unwrap();
            }
            let book = parse_epub(&output.finish().unwrap().into_inner()).unwrap();
            let chapter = &book.chapters[0];
            assert!(!chapter.plain_text.contains("duplicate"));
            assert!(!chapter.plain_text.contains("alternate"));
            let sentence = chapter.sentences.iter().find(|s| s.text.contains('α')).unwrap();
            assert!(sentence.text.contains("αx after."));
            let bold = sentence.formatting.iter().find(|f| f.kind == "bold").unwrap();
            assert_eq!(&sentence.text[bold.start_index..bold.end_index], "α");
        }
    }

    #[test]
    fn imports_preformatted_lines_through_xml_and_html_fallback() {
        use std::io::{Cursor, Read, Write};
        let original = include_bytes!("../../../../e2e/fixtures/sample-image.epub");
        for separator in [" ", "&nbsp;"] {
            let content = format!("<html><body><pre>  First{separator}line\r\n    Second line.</pre><span>After.</span></body></html>");
            if separator == "&nbsp;" { assert!(Document::parse(&content).is_err()); }
            let mut input = zip::ZipArchive::new(Cursor::new(original)).unwrap();
            let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for i in 0..input.len() {
                let mut entry = input.by_index(i).unwrap();
                let name = entry.name().unwrap().into_owned();
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                if name == "chapter1.xhtml" { bytes = content.as_bytes().to_vec(); }
                output.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                output.write_all(&bytes).unwrap();
            }
            let book = parse_epub(&output.finish().unwrap().into_inner()).unwrap();
            let chapter = &book.chapters[0];
            assert!(chapter.plain_text.starts_with("  First"));
            assert!(chapter.plain_text.contains("\n    Second line."));
            let sentences: Vec<_> = chapter.sentences.iter().map(|s| s.text.as_str()).collect();
            assert_eq!(&sentences[sentences.len() - 2..], ["Second line.", "After."]);
            assert!(chapter.sentences[chapter.sentences.len() - 3].is_block_end);
            assert!(chapter.sentences[chapter.sentences.len() - 2].is_block_start);
        }
    }

    #[test]
    fn thematic_breaks_separate_inline_prose_for_narration() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html><body><div>Before<hr/>After<hr/>Final.</div></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "Before\n\nAfter\n\nFinal.");
            let sentences = chapter.sentences.iter().map(|sentence| sentence.text.as_str()).collect::<Vec<_>>();
            assert_eq!(&sentences[1..], ["Before", "After", "Final."]);
        }
    }

    #[test]
    fn thematic_breaks_at_edges_and_hidden_breaks_do_not_add_spurious_prose() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html><body><div><hr/>First <hr/><hr/>Second<hr hidden="hidden"/> tail<hr/></div></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "First \n\nSecond tail");
            let sentences = chapter.sentences.iter().map(|sentence| sentence.text.as_str()).collect::<Vec<_>>();
            assert_eq!(&sentences[1..], ["First", "Second tail"]);
        }
    }

    #[test]
    fn thematic_break_retains_formatting_offsets_on_both_sides() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html><body><div><strong>Before<hr/>After</strong></div></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            for sentence in chapter.sentences.iter().skip(1) {
                assert!(sentence.formatting.iter().any(|format| format.kind == "bold"
                    && &sentence.text[format.start_index..format.end_index] == sentence.text));
            }
        }
    }

    #[test]
    fn thematic_break_preserves_image_order_and_preceding_formatting() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html><body><div><b>Before </b><img src="images/red.png" alt="red"/><hr/>After.</div></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "Before \n\nAfter.");
            let before = chapter.sentences.iter().position(|s| s.text == "Before").unwrap();
            let after = chapter.sentences.iter().position(|s| s.text == "After.").unwrap();
            assert!(chapter.sentences[before].formatting.iter().any(|f| f.kind == "bold"
                && &chapter.sentences[before].text[f.start_index..f.end_index] == "Before"));
            assert_eq!(chapter.images.len(), 1);
            assert_eq!(chapter.images[0].alt, "red");
            assert_eq!(chapter.images[0].sentence_index, after);
            assert!(before < after);
        }
    }

    #[test]
    fn ruby_annotations_do_not_become_body_prose_or_narration() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p>前に<ruby><rb><strong>明日</strong></rb><rp>(</rp><rt>あした</rt><rp>)</rp><rtc><rt>tomorrow</rt></rtc></ruby>に行く。</p></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter.xhtml", "ch", "chapter.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "前に明日に行く。");
            let text = chapter.sentences.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
            assert!(text.contains("前に明日に行く。"));
            assert!(!text.contains("あした"));
            assert!(!text.contains("tomorrow"));
            assert!(chapter.sentences.iter().any(|sentence| sentence.formatting.iter().any(|span| {
                span.kind == "bold" && &sentence.text[span.start_index..span.end_index] == "明日"
            })));
        }
    }

    #[test]
    fn imports_ruby_chapters_via_xml_and_html_fallback() {
        use std::io::{Cursor, Read, Write};
        let original = include_bytes!("../../../../e2e/fixtures/sample-image.epub");
        for separator in [" ", "&nbsp;"] {
            let content = format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p>Read{separator}<ruby>東京<rp>(</rp><rt>とうきょう</rt><rp>)</rp></ruby> today.</p></body></html>"#);
            if separator == "&nbsp;" { assert!(Document::parse(&content).is_err()); }
            let mut input = zip::ZipArchive::new(Cursor::new(original)).unwrap();
            let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for i in 0..input.len() {
                let mut entry = input.by_index(i).unwrap();
                let name = entry.name().unwrap().into_owned();
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                if name == "chapter1.xhtml" { bytes = content.as_bytes().to_vec(); }
                output.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                output.write_all(&bytes).unwrap();
            }
            let book = parse_epub(&output.finish().unwrap().into_inner()).unwrap();
            let chapter = &book.chapters[0];
            assert_eq!(chapter.plain_text, "Read 東京 today.");
            assert!(chapter.sentences.iter().any(|sentence| sentence.text == "Read 東京 today."));
        }
    }

    #[test]
    fn inline_base64_images_are_validated_and_preserve_archive_images() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let png = archive.read("images/red.png").unwrap();
        let encoded = STANDARD.encode(&png);
        let content = format!(r#"<html><body><p>Before.</p><img src="DATA:image/PNG;BASE64,{encoded}" alt="inline"/><img src="images/red.png" alt="archive"/><img src="data:image/png;base64,%%%" alt="malformed"/><img src="data:text/html;base64,SGVsbG8=" alt="unsupported"/><img src="https://example.org/test.png" alt="remote"/><p>After.</p></body></html>"#);
        for doc in [Document::parse(&content).unwrap(), Document::parse_html(&content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "book.xhtml", "c", "book.xhtml", content.clone(), 0).unwrap();
            assert_eq!(chapter.images.iter().map(|image| image.alt.as_str()).collect::<Vec<_>>(), ["inline", "archive", "malformed", "unsupported", "remote"]);
            assert!(chapter.images[2..].iter().all(|image| image.src.is_empty()));
            for image in &chapter.images[..2] {
                assert_eq!(image.src, format!("data:image/png;base64,{encoded}"));
                assert!(image.sentence_index <= chapter.sentences.len());
            }
        }
        assert!(embedded_image_url("data:image/png;base64,").is_none());
        assert!(embedded_image_url("data:image/png;charset=utf-8;base64,SGVsbG8=").is_none());
        for bad in ["YQ==AAAA", "YQ==A", "YR==", "SGVsbG8", "SGVs\nbG8="] {
            assert!(embedded_image_url(&format!("data:image/png;base64,{bad}")).is_none(), "accepted {bad:?}");
        }
        // Check past the decoder's buffer, not just the first valid prefix.
        let long = STANDARD.encode(vec![0x5a; 10_001]);
        assert!(embedded_image_url(&format!("data:image/png;base64,{long}")).is_some());
        assert!(embedded_image_url(&format!("data:image/png;base64,{long}AAAA")).is_none());
        let oversized = format!("data:image/png;base64,{}", "A".repeat(64 * 1024 * 1024 + 1));
        assert!(embedded_image_url(&oversized).is_none());
    }
    #[test]
    fn imports_epub_with_inline_and_relative_images() {
        use std::io::{Cursor, Read, Write};
        let source_bytes = include_bytes!("../../../../e2e/fixtures/sample-image.epub");
        let image = Archive::open(source_bytes).unwrap().read("images/red.png").unwrap();
        let encoded = STANDARD.encode(image);
        let mut source = zip::ZipArchive::new(Cursor::new(source_bytes)).unwrap();
        let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..source.len() {
            let mut file = source.by_index(i).unwrap();
            let name = file.name().unwrap().into_owned();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            if name == "chapter1.xhtml" {
                bytes = format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Pictures</h1><p>Before.</p><img src="data:image/png;base64,{encoded}" alt="inline"/><p>Between.</p><img src="images/red.png" alt="archive"/><p>After.</p></body></html>"#).into_bytes();
            }
            output.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            output.write_all(&bytes).unwrap();
        }
        let book = parse_epub(&output.finish().unwrap().into_inner()).unwrap();
        let chapter = &book.chapters[0];
        assert_eq!(chapter.images.iter().map(|image| image.alt.as_str()).collect::<Vec<_>>(), ["inline", "archive"]);
        assert!(chapter.images.iter().all(|image| image.src == format!("data:image/png;base64,{encoded}")));
        assert!(chapter.images[0].sentence_index < chapter.images[1].sentence_index);
        assert!(chapter.plain_text.contains("Before.") && chapter.plain_text.contains("After."));
    }
    #[test]
    fn chapter_header_and_footer_preserve_visible_book_content() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><header><h1>A New Dawn</h1><span>By the sea.</span><span hidden="hidden">Hidden header.</span></header><main><p>The story begins.</p></main><footer><p>The end.</p><nav><p>Skip navigation.</p></nav></footer></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter1.xhtml", "c", "chapter1.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.title, "A New Dawn");
            assert_eq!(chapter.plain_text, "A New Dawn\n\nBy the sea.\n\nThe story begins.\n\nThe end.");
            assert!(chapter.sentences.iter().any(|s| s.text == "The end."));
            assert!(!chapter.plain_text.contains("Hidden header."));
            assert!(!chapter.plain_text.contains("Skip navigation."));
        }
    }
    #[test]
    fn important_inline_display_none_excludes_text_images_and_title_candidates() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html xmlns="http://www.w3.org/1999/xhtml"><body>
          <h1 style="color:red; DISPLAY : none !important">Hidden title</h1>
          <h1>Visible title</h1>
          <p>Before <span style="display:none!important"><b>hidden words</b><img src="images/red.png"/></span> after.</p>
          <p style="display:none;display:block">Visible override.</p>
          <p style="display:none !important;display:block">Hidden important.</p>
          <p style="display:none !important;display:block !important">Visible important override.</p>
          </body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "chapter1.xhtml", "c", "chapter1.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.title, "Visible title");
            assert!(chapter.plain_text.contains("Before after."));
            assert!(chapter.plain_text.contains("Visible override."));
            assert!(chapter.plain_text.contains("Visible important override."));
            assert!(!chapter.plain_text.contains("hidden words"));
            assert!(!chapter.plain_text.contains("Hidden important."));
            assert!(!chapter.plain_text.contains("Hidden title"));
            assert!(chapter.images.is_empty());
        }
    }
    #[test]
    fn inline_display_detection_does_not_guess_inside_complex_css() {
        assert!(inline_display_none("color:red; display : NONE ! important"));
        assert!(!inline_display_none("display:none"));
        assert!(!inline_display_none("display:none;display:block"));
        assert!(inline_display_none("display:none!important;display:block"));
        assert!(!inline_display_none("display:none!important;display:block!important"));
        for style in ["content:';display:none;'", "background:url(data:image/png;a=b);display:none", "/*x*/display:none", "display:n\\6f ne", "display:none\u{a0}!important", "display\u{a0}:none!important"] {
            assert!(!inline_display_none(style), "{style}");
        }
    }
    #[test]
    fn imports_chapter_whose_only_content_is_inside_header_and_footer() {
        use std::io::{Cursor, Read, Write};
        let mut source = zip::ZipArchive::new(Cursor::new(include_bytes!("../../../../e2e/fixtures/sample-image.epub"))).unwrap();
        let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..source.len() {
            let mut file = source.by_index(i).unwrap();
            let name = file.name().unwrap().into_owned();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            if name == "chapter1.xhtml" {
                bytes = br#"<html xmlns="http://www.w3.org/1999/xhtml"><body><header><h1>Interlude</h1></header><footer><p>Closing words.</p></footer></body></html>"#.to_vec();
            }
            output.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            output.write_all(&bytes).unwrap();
        }
        let book = parse_epub(&output.finish().unwrap().into_inner()).unwrap();
        let chapter = &book.chapters[0];
        assert_eq!(chapter.title, "Interlude");
        assert_eq!(chapter.plain_text, "Interlude\n\nClosing words.");
        assert!(chapter.sentences.iter().any(|s| s.text == "Closing words."));
    }
    #[test]
    fn table_cells_and_rows_remain_distinct_in_reading_text() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html><body><h1>Results</h1><p>Before.</p><table><caption>Scores</caption><thead><tr><th>Name</th><th>Score</th></tr></thead><tbody><tr><td><b>Álice</b></td><td>42</td><td hidden="hidden">secret</td></tr><tr><td>Bob</td><td>17</td></tr></tbody></table><p>After.</p></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "book.xhtml", "c", "book.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "Results\n\nBefore.\n\nScores\n\nName · Score\n\nÁlice · 42\n\nBob · 17\n\nAfter.");
            let spoken = format!("{}{}", title_prefix(&chapter.title), chapter.plain_text);
            for sentence in &chapter.sentences {
                assert_eq!(&spoken[sentence.start_index..sentence.end_index], sentence.text);
                for span in &sentence.formatting {
                    assert!(sentence.text.is_char_boundary(span.start_index));
                    assert!(sentence.text.is_char_boundary(span.end_index));
                    assert!(span.end_index <= sentence.text.len());
                }
            }
            let alice = chapter.sentences.iter().find(|s| s.text == "Álice · 42").unwrap();
            assert!(alice.formatting.iter().any(|span| span.kind == "bold" && &alice.text[span.start_index..span.end_index] == "Álice"));
        }
    }
    #[test]
    fn synthetic_title_uses_visible_heading_and_excludes_hidden_descendants() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html><body><section hidden="hidden"><h1>Secret title</h1></section><template><h1>Template title</h1></template><h2>Secondary heading</h2><h1>42</h1><h1>Visible <span hidden="hidden">secret</span>Heading</h1><p>Actual text.</p></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "book.xhtml", "c", "book.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.title, "Visible Heading");
            assert_eq!(chapter.sentences.first().unwrap().text, "Visible Heading.");
            assert!(!chapter.plain_text.contains("secret"));
            assert!(!chapter.sentences.iter().any(|sentence| sentence.text.to_lowercase().contains("secret") || sentence.text.contains("Template title")));
        }
    }
    #[test]
    fn distinct_document_title_restores_the_original_chapter_track() {
        let book = parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
        let chapter = &book.chapters[0];
        assert_eq!(chapter.title, "Chapter 1");
        assert_eq!(chapter.sentences[0].text, "Chapter 1.");
        assert_eq!(chapter.sentences[1].text, "Chapter 1: The Beginning");
        assert_eq!(chapter.sentences[2].text, "This is the first sentence of the test book.");
        assert_eq!(speech_cursor::chapter_speech_counts(chapter, 2), (2, 13));
        assert_eq!(migrate_heading_title_position(chapter, 0, 2), 2);
    }
    #[test]
    fn numbered_filename_metadata_uses_the_visible_chapter_heading() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        for (path, metadata, heading) in [
            ("00.front_matter_split4.xhtml", "00.front matter", "Preface"),
            ("01-1.chapters.xhtml", "01-1.chapters", "Together"),
            ("01.chapters.xhtml", "01. chapters", "Conclusion"),
        ] {
            let content = format!("<html><head><title>{metadata}</title></head><body><h1>{heading}</h1><p>Keep this reading position.</p><p>And its completion.</p></body></html>");
            let doc = Document::parse(&content).unwrap();
            let old = extract_chapter(&archive, &doc, "generic.xhtml", "c", path, content.clone(), 0).unwrap();
            let updated = extract_chapter(&archive, &doc, path, "c", path, content, 0).unwrap();
            assert_eq!(old.title, metadata);
            assert_eq!(updated.title, heading);
            assert!(speech_cursor::first_title_is_duplicate(&updated));
            for text in ["Keep this reading position.", "And its completion."] {
                let old_index = old.sentences.iter().position(|item| item.text == text).unwrap();
                let new_index = updated.sentences.iter().position(|item| item.text == text).unwrap();
                assert_eq!(migrate_filename_title_position(&updated, metadata, old_index), new_index);
                assert_eq!(migrate_heading_title_position(&updated, 0, new_index), new_index);
            }
        }
    }
    #[test]
    fn maps_old_body_positions_after_a_title_changes_sentence_count() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = "<html><head><title>The first part. The second part!</title></head><body><h1>A heading</h1><p>Some prose.</p></body></html>";
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "book.xhtml", "c", "book.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.sentences[3].text, "Some prose.");
            assert_eq!(migrate_heading_title_position(&chapter, 0, 0), 0);
            assert_eq!(migrate_heading_title_position(&chapter, 0, 1), 2);
            assert_eq!(migrate_heading_title_position(&chapter, 0, 2), 3);
        }
    }
    #[test]
    fn definition_lists_keep_term_and_definition_separate() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = "<html><body>Before<dl><dt><b>Café</b></dt><dd>A small coffeehouse.</dd><dt>Quay</dt><dd>A wharf.</dd></dl>After.</body></html>";
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "book.xhtml", "c", "book.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "Before\n\nCafé\n\nA small coffeehouse.\n\nQuay\n\nA wharf.\n\nAfter.");
            let cafe = chapter.sentences.iter().find(|s| s.text == "Café").unwrap();
            assert!(cafe.formatting.iter().any(|span| span.kind == "bold" && &cafe.text[span.start_index..span.end_index] == "Café"));
        }
    }

    #[test]
    fn imports_definition_lists_through_xml_and_html_fallback() {
        use std::io::{Cursor, Read, Write};
        let original = include_bytes!("../../../../e2e/fixtures/sample-image.epub");
        for separator in [" ", "&nbsp;"] {
            let content = format!(r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><dl><dt>Café</dt><dd>A{separator}coffeehouse.</dd><dt>Quay</dt><dd>A wharf.</dd></dl></body></html>"#);
            if separator == "&nbsp;" { assert!(Document::parse(&content).is_err()); }
            let mut input = zip::ZipArchive::new(Cursor::new(original)).unwrap();
            let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for i in 0..input.len() {
                let mut entry = input.by_index(i).unwrap();
                let name = entry.name().unwrap().into_owned();
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                if name == "chapter1.xhtml" { bytes = content.as_bytes().to_vec(); }
                output.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                output.write_all(&bytes).unwrap();
            }
            let book = parse_epub(&output.finish().unwrap().into_inner()).unwrap();
            let chapter = &book.chapters[0];
            assert_eq!(chapter.plain_text, "Café\n\nA coffeehouse.\n\nQuay\n\nA wharf.");
            assert!(chapter.sentences.iter().any(|sentence| sentence.text == "Café"));
            assert!(chapter.sentences.iter().any(|sentence| sentence.text == "A coffeehouse."));
        }
    }

    #[test]
    fn block_containers_separate_adjacent_text_and_preserve_nested_blocks() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = "<html><body>Before<div>First <b>bright</b> block.</div><div><p>Second paragraph.</p><p>Third paragraph.</p></div>After<section>Fourth.</section>Tail</body></html>";
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "book.xhtml", "c", "book.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "Before\n\nFirst bright block.\n\nSecond paragraph.\n\nThird paragraph.\n\nAfter\n\nFourth.\n\nTail");
            let spoken = format!("{}{}", title_prefix(&chapter.title), chapter.plain_text);
            for sentence in &chapter.sentences {
                assert_eq!(&spoken[sentence.start_index..sentence.end_index], sentence.text);
                for span in &sentence.formatting {
                    assert!(sentence.text.is_char_boundary(span.start_index));
                    assert!(sentence.text.is_char_boundary(span.end_index));
                    assert!(span.start_index < span.end_index && span.end_index <= sentence.text.len());
                }
            }
            let first = chapter.sentences.iter().find(|s| s.text == "First bright block.").unwrap();
            assert_eq!(first.block_type.as_deref(), Some("paragraph"));
            assert!(first.formatting.iter().any(|span| span.kind == "bold" && &first.text[span.start_index..span.end_index] == "bright"));
        }
    }
    #[test]
    fn spine_linear_no_is_preserved_and_old_serialized_chapters_default_to_linear() {
        use std::io::{Cursor, Read, Write};
        let fixture = include_bytes!("../../../../e2e/fixtures/sample-image.epub");
        let mut source = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
        let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..source.len() {
            let mut file = source.by_index(i).unwrap();
            let name = file.name().unwrap().to_string();
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            if name == "content.opf" {
                let xml = String::from_utf8(bytes).unwrap()
                    .replace("</manifest>", "<item id=\"supp\" href=\"chapter1.xhtml\" media-type=\"application/xhtml+xml\"/></manifest>")
                    .replace("<itemref idref=\"ch1\"/>", "<itemref idref=\"supp\" linear=\"no\"/><itemref idref=\"ch1\"/>");
                bytes = xml.into_bytes();
            }
            output.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            output.write_all(&bytes).unwrap();
        }
        let book = parse_epub(&output.finish().unwrap().into_inner()).unwrap();
        assert_eq!(book.chapters.iter().map(|c| c.linear).collect::<Vec<_>>(), [false, true]);
        assert_eq!(book.first_linear_chapter(), 1);
        assert!(speech_cursor::SpeechCursor::new(&book, 1, 0).all(|s| s.chapter == 1));
        let mut legacy = serde_json::to_value(&book).unwrap();
        for chapter in legacy["chapters"].as_array_mut().unwrap() { chapter.as_object_mut().unwrap().remove("linear"); }
        let restored: Book = serde_json::from_value(legacy).unwrap();
        assert!(restored.chapters.iter().all(|chapter| chapter.linear));
        let roundtrip: Book = serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
        assert!(!roundtrip.chapters[0].linear);
    }
    #[test]
    fn hidden_and_template_content_do_not_enter_visible_or_spoken_text() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html xmlns="http://www.w3.org/1999/xhtml"><body><p>Visible <b>ordinary</b> text <span hidden="hidden">concealed <b>nested</b><img src="images/red.png" alt="nested hidden"/></span> remains. <span aria-hidden="true">Still visible.</span> <span style="color:red">Styled visible.</span> <span style="display:none">CSS unresolved.</span><img hidden="hidden" src="images/red.png" alt="hidden image"/><img src="images/red.png" alt="visible image"/></p><template><p>Inactive template.</p></template><p>Last sentence.</p></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "book.xhtml", "c", "book.xhtml", content.into(), 0).unwrap();
            assert!(chapter.plain_text.contains("Visible ordinary text remains."));
            assert!(chapter.plain_text.contains("Still visible."));
            assert!(chapter.plain_text.contains("Styled visible."));
            // CSS cascade is not interpreted here; do not guess its effect.
            assert!(chapter.plain_text.contains("CSS unresolved."));
            assert!(chapter.plain_text.contains("Last sentence."));
            assert_eq!(chapter.images.len(), 1);
            assert_eq!(chapter.images[0].alt, "visible image");
            for unwanted in ["concealed", "nested", "Inactive template"] {
                assert!(!chapter.plain_text.contains(unwanted));
                assert!(chapter.sentences.iter().all(|sentence| !sentence.text.contains(unwanted)));
            }
        }
    }
    #[test]
    fn explicit_pagebreak_labels_do_not_interrupt_prose_or_narration() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r#"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><p>She read <a href="years/1984.xhtml">1984</a> and <span epub:type="pagebreak" id="page42">42</span> continued. Then <span role="doc-pagebreak">43</span> finished.</p></body></html>"#;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "book.xhtml", "c", "book.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "She read 1984 and continued. Then finished.");
            let spoken = chapter.sentences.iter().map(|s| s.text.as_str()).collect::<Vec<_>>().join(" ");
            assert!(spoken.contains("1984"));
            assert!(!spoken.contains("42"));
            assert!(!spoken.contains("43"));
        }
    }
    #[test]
    fn imports_utf16_container_package_navigation_and_chapter() {
        use std::io::{Cursor, Read, Write};
        let fixture = include_bytes!("../../../../e2e/fixtures/sample-image.epub");
        let baseline = parse_epub(fixture).unwrap();
        for (little_endian, omit_chapter_bom) in [(true, false), (false, false), (true, true), (false, true)] {
            let mut source = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
            let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for i in 0..source.len() {
                let mut file = source.by_index(i).unwrap();
                let name = file.name().unwrap().to_string();
                let mut bytes = Vec::new();
                file.read_to_end(&mut bytes).unwrap();
                if ["META-INF/container.xml", "content.opf", "nav.xhtml", "chapter1.xhtml"].contains(&name.as_str()) {
                    let text = String::from_utf8(bytes).unwrap().replace("UTF-8", "UTF-16").replace("utf-8", "utf-16");
                    bytes = if little_endian { vec![0xff, 0xfe] } else { vec![0xfe, 0xff] };
                    for unit in text.encode_utf16() {
                        bytes.extend_from_slice(&if little_endian { unit.to_le_bytes() } else { unit.to_be_bytes() });
                    }
                    if name == "chapter1.xhtml" && omit_chapter_bom { bytes.drain(..2); }
                }
                output.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                output.write_all(&bytes).unwrap();
            }
            let result = parse_epub(&output.finish().unwrap().into_inner());
            if omit_chapter_bom {
                assert!(result.unwrap_err().contains("unsupported BOM-less 16-bit XML encoding in chapter1.xhtml"));
                continue;
            }
            let book = result.unwrap();
            assert_eq!(book.title, baseline.title);
            assert_eq!(book.author, baseline.author);
            assert_eq!(book.toc.len(), baseline.toc.len());
            assert_eq!(book.chapters.len(), baseline.chapters.len());
            assert_eq!(book.chapters[0].plain_text, baseline.chapters[0].plain_text);
            assert_eq!(book.chapters[0].images.len(), baseline.chapters[0].images.len());
        }
    }
    #[test]
    fn numeric_links_and_math_survive_while_note_references_are_skipped() {
        let archive = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = r##"<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><p>In <a href="years/1984.xhtml">1984</a>, <a href="#chapter-2">2</a> means 3<sup>2</sup> and m<sup>2</sup>. Note 3<sup><a href="#fn1">1</a></sup>, other<a href="#source">[2]</a>, typed<a epub:type="noteref" href="#n3">3</a> and role<a role="doc-noteref" href="#n4">4</a>.</p></body></html>"##;
        for doc in [Document::parse(content).unwrap(), Document::parse_html(content).unwrap()] {
            let chapter = extract_chapter(&archive, &doc, "book.xhtml", "c", "book.xhtml", content.into(), 0).unwrap();
            assert_eq!(chapter.plain_text, "In 1984, 2 means 3² and m². Note 3¹, other², typed³ and role⁴.");
            assert_eq!(chapter.sentences[2].spoken(), "Note 3  , other  , typed   and role   .");
            let spoken = format!("{}{}", title_prefix(&chapter.title), chapter.plain_text);
            for sentence in &chapter.sentences {
                assert_eq!(&spoken[sentence.start_index..sentence.end_index], sentence.text);
            }
        }
    }
    #[test]
    fn title_prefix_preserves_existing_terminators_and_closing_quotes() {
        for (title, expected) in [
            ("The lighthouse.", "The lighthouse.\n\n"),
            ("Where?", "Where?\n\n"),
            ("Run!", "Run!\n\n"),
            ("“Wait!”", "“Wait!”\n\n"),
            ("終わり。", "終わり。\n\n"),
            ("A title", "A title.\n\n"),
        ] {
            assert_eq!(title_prefix(title), expected);
        }
    }

    #[test]
    fn real_heading_is_narrated_once_and_keeps_formatting_offsets() {
        let archive =
            Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap();
        let content = "<html><body><h1>The <i>bright</i> lighthouse shines.</h1><p>A café awaits.</p></body></html>";
        let doc = Document::parse(content).unwrap();
        let chapter = extract_chapter(
            &archive,
            &doc,
            "book.xhtml",
            "c",
            "book.xhtml",
            content.into(),
            0,
        )
        .unwrap();
        let spoken = format!("{}{}", title_prefix(&chapter.title), chapter.plain_text);
        for sentence in &chapter.sentences {
            assert_eq!(
                &spoken[sentence.start_index..sentence.end_index],
                sentence.text
            );
        }
        assert_eq!(chapter.sentences[0].text, "The bright lighthouse shines.");
        let heading = &chapter.sentences[1];
        let italic = heading
            .formatting
            .iter()
            .find(|f| f.kind == "italic")
            .unwrap();
        assert_eq!(
            &heading.text[italic.start_index..italic.end_index],
            "bright"
        );
        let book = Book {
            id: "b".into(),
            title: "b".into(),
            author: "a".into(),
            cover: None,
            chapters: vec![chapter],
            toc: vec![],
            navigation: Default::default(),
            unreadable_chapters: 0,
        };
        let narrated: Vec<_> = speech_cursor::SpeechCursor::new(&book, 0, 0).collect();
        assert_eq!(
            narrated.iter().map(|s| s.text).collect::<Vec<_>>(),
            ["The bright lighthouse shines.", "A café awaits."]
        );
        assert_eq!(narrated[0].sentence, 1);
        assert_eq!(
            narrated[0].source_offset,
            book.chapters[0].sentences[0].text.len() + 1
        );
        assert_eq!(
            speech_cursor::SpeechCursor::new(&book, 0, 1)
                .next()
                .unwrap()
                .text,
            "The bright lighthouse shines."
        );
    }
    #[test]
    fn imports_real_fixture_with_images_and_valid_offsets() {
        let data = include_bytes!("../../../../e2e/fixtures/sample-image.epub");
        let book = parse_epub(data).unwrap();
        assert!(!book.chapters.is_empty());
        let c = &book.chapters[0];
        assert!(!c.sentences.is_empty());
        assert!(!c.images.is_empty());
        assert!(c.images[0].src.starts_with("data:image/png;base64,"));
        let spoken = format!("{}{}", title_prefix(&c.title), c.plain_text);
        for s in &c.sentences {
            assert_eq!(&spoken[s.start_index..s.end_index], s.text);
            for f in &s.formatting {
                assert!(s.text.is_char_boundary(f.start_index));
                assert!(s.text.is_char_boundary(f.end_index));
                assert!(f.end_index <= s.text.len());
            }
        }
    }
    #[test]
    fn unicode_and_abbreviations_keep_utf8_offsets() {
        let s = "Dr. Lee sees 🐈. Café! 次です。";
        let r = sentence_ranges(s);
        let texts: Vec<_> = r.iter().map(|&(a, b)| &s[a..b]).collect();
        assert_eq!(texts, vec!["Dr. Lee sees 🐈.", "Café!", "次です。"]);
    }
    #[test]
    fn embedded_example_abbreviations_stay_in_narration_sentences() {
        let text = "Use e.g. apples. Next sentence. Use i.e. oranges. Done.";
        let sentences: Vec<_> = sentence_ranges(text)
            .into_iter()
            .map(|(start, end)| &text[start..end])
            .collect();
        assert_eq!(sentences, ["Use e.g. apples.", "Next sentence.", "Use i.e. oranges.", "Done."]);
    }
    #[test]
    fn long_sentence_breaks_never_split_grapheme_clusters() {
        use unicode_segmentation::UnicodeSegmentation;
        for text in [
            format!("{}e\u{301}end", "x".repeat(199)),
            format!("{}👩\u{200d}👩\u{200d}👧end", "x".repeat(199)),
            format!("{}a\u{301}end", "\u{301}".repeat(210)),
            "\u{301}".repeat(210),
            format!("{},\u{301}{}", "x".repeat(150), "y".repeat(60)),
            format!("{} \u{301}{}", "x".repeat(199), "y".repeat(8)),
        ] {
            let ranges = split_long(&text, 0, text.len());
            let boundaries: std::collections::HashSet<_> = text.grapheme_indices(true)
                .map(|(offset, _)| offset).chain(std::iter::once(text.len())).collect();
            assert_eq!(ranges.iter().map(|&(a, b)| &text[a..b]).collect::<String>(), text);
            assert!(ranges.iter().all(|&(a, b)| boundaries.contains(&a) && boundaries.contains(&b)));
        }
    }
    #[test]
    fn long_paragraph_split_preserves_content_and_cluster_boundaries() {
        use unicode_segmentation::UnicodeSegmentation;
        for text in ["word ".repeat(10_000), format!("{}e\u{301} {}", "a".repeat(199), "word ".repeat(10_000))] {
            let ranges = split_long(&text, 0, text.len());
            let boundaries: std::collections::HashSet<_> = text.grapheme_indices(true)
                .map(|(offset, _)| offset).chain(std::iter::once(text.len())).collect();
            assert!(ranges.len() > 200);
            assert!(ranges.iter().all(|&(a, b)| a < b && boundaries.contains(&a) && boundaries.contains(&b)));
            // Split boundaries may trim spaces, but must not lose other text.
            let joined = ranges.iter().map(|&(a, b)| &text[a..b]).collect::<Vec<_>>().join(" ");
            assert_eq!(joined.chars().filter(|c| !c.is_whitespace()).collect::<String>(),
                       text.chars().filter(|c| !c.is_whitespace()).collect::<String>());
        }
    }
    #[test]
    fn sentence_edges_keep_combining_marks_attached_to_whitespace() {
        let text = "  \u{301}Hello.  \u{301}World.  ";
        let ranges = sentence_ranges(text);
        let sentences: Vec<_> = ranges.iter().map(|&(a, b)| &text[a..b]).collect();
        assert_eq!(sentences, [" \u{301}Hello.", " \u{301}World."]);
    }
    #[test]
    fn long_ascii_split_keeps_crlf_together() {
        let text = format!("{}\r\n{}", "x".repeat(199), "y".repeat(3));
        let ranges = split_long(&text, 0, text.len());
        assert_eq!(ranges, vec![(0, 199), (201, 204)]);
    }
    #[test]
    fn terminators_keep_attached_combining_marks_and_variation_selectors() {
        let text = "前。\u{fe0f}次！\u{301}終。 English.\u{301} Next.";
        let sentences: Vec<_> = sentence_ranges(text).into_iter().map(|(a, b)| &text[a..b]).collect();
        assert_eq!(sentences, ["前。\u{fe0f}", "次！\u{301}", "終。", "English.\u{301}", "Next."]);
    }
    #[test]
    fn cjk_terminators_split_without_spaces_and_keep_closing_quotes() {
        let text = "「本当？！」次です。『はい！』終わり。";
        let ranges = sentence_ranges(text);
        let sentences: Vec<_> = ranges.iter().map(|&(a, b)| &text[a..b]).collect();
        assert_eq!(sentences, ["「本当？！」", "次です。", "『はい！』", "終わり。"]);
        assert!(ranges.iter().all(|&(a, b)| text.is_char_boundary(a) && text.is_char_boundary(b)));
    }
    #[test]
    fn numbered_references_stay_whole() {
        let split = |text: &str| sentence_ranges(text).into_iter().map(|(start, end)| text[start..end].trim().to_owned()).collect::<Vec<_>>();
        for whole in ["See Fig. 2 and pp. 12–15.", "It is in vol. IV, ch. 3 of the work.", "Opus No. 5 came first.", "As Smith et al. (2019) found, it rose.",
            "Compare cf. Smith and Gov. Lee.", "By ca. 1850 it was gone."] {
            assert_eq!(split(whole), [whole]);
        }
        assert_eq!(split("He said no. Nobody moved."), ["He said no.", "Nobody moved."]);
        assert_eq!(split("She studied art. I did not."), ["She studied art.", "I did not."]);
        assert_eq!(split("It was a work of art. Later it burned."), ["It was a work of art.", "Later it burned."]);
    }

    #[test]
    fn title_and_date_abbreviations_do_not_interrupt_narration() {
        let s = "On Jan. 5, Col. Rivera met the U.S. ambassador. She left.";
        let texts: Vec<_> = sentence_ranges(s)
            .into_iter()
            .map(|(a, b)| &s[a..b])
            .collect();
        assert_eq!(
            texts,
            vec![
                "On Jan. 5, Col. Rivera met the U.S. ambassador.",
                "She left."
            ]
        );
    }
    #[test]
    fn opening_quotes_and_brackets_do_not_split_abbreviations() {
        let text = "“Dr. Lee is here.” (Prof. Ray agrees.) Then they left.";
        let sentences: Vec<_> = sentence_ranges(text).into_iter().map(|(a, b)| &text[a..b]).collect();
        assert_eq!(sentences, ["“Dr. Lee is here.”", "(Prof. Ray agrees.)", "Then they left."]);
    }
    #[test]
    fn ambiguous_initialism_before_uppercase_keeps_a_boundary() {
        let s = "She left the U.S. They followed.";
        let texts: Vec<_> = sentence_ranges(s)
            .into_iter()
            .map(|(a, b)| &s[a..b])
            .collect();
        assert_eq!(texts, vec!["She left the U.S.", "They followed."]);
    }
    #[test]
    fn etc_at_a_sentence_end_does_not_merge_the_next_sentence() {
        let s = "They packed tea, fruit, etc. Then they left. They ate etc. with friends.";
        let texts: Vec<_> = sentence_ranges(s)
            .into_iter()
            .map(|(a, b)| &s[a..b])
            .collect();
        assert_eq!(
            texts,
            vec![
                "They packed tea, fruit, etc.",
                "Then they left.",
                "They ate etc. with friends."
            ]
        );
    }
    #[test]
    fn reject_bad_zip() {
        assert!(parse_epub(b"not an epub").is_err());
    }
    #[test]
    fn imports_percent_encoded_colons_in_chapter_and_image_names() {
        use std::io::{Cursor, Write};
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let container = r#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#;
        let package = r#"<package><metadata><title>Colon paths</title><creator>Author</creator></metadata><manifest><item id="chapter" href="chapter%3A1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="chapter"/></spine></package>"#;
        let chapter = r#"<html><body><h1>First</h1><p>Visible words.</p><img src="images/red%3A1.png" alt="Red"/></body></html>"#;
        let image = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap().read("images/red.png").unwrap();
        for (name, data) in [("META-INF/container.xml", container.as_bytes()), ("book.opf", package.as_bytes()), ("chapter:1.xhtml", chapter.as_bytes()), ("images/red:1.png", image.as_slice())] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        let bytes = zip.finish().unwrap().into_inner();
        let book = parse_epub(&bytes).unwrap();
        assert_eq!(book.chapters.len(), 1);
        assert!(book.chapters[0].plain_text.contains("Visible words."));
        assert_eq!(book.chapters[0].images.len(), 1);
        assert_eq!(book.chapters[0].images[0].alt, "Red");
        assert_eq!(book.chapters[0].images[0].src, format!("data:image/png;base64,{}", STANDARD.encode(image)));
    }
    #[test]
    fn imports_literal_colons_after_the_first_path_segment() {
        use std::io::{Cursor, Write};
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let container = r#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#;
        let package = r#"<package><metadata><title>Colon paths</title><creator>Author</creator></metadata><manifest><item id="chapter" href="parts/chapter:1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="chapter"/></spine></package>"#;
        let chapter = r#"<html><body><h1>First</h1><p>Visible words.</p><img src="images/red:1.png" alt="Red"/></body></html>"#;
        let image = Archive::open(include_bytes!("../../../../e2e/fixtures/sample-image.epub")).unwrap().read("images/red.png").unwrap();
        for (name, data) in [("META-INF/container.xml", container.as_bytes()), ("book.opf", package.as_bytes()), ("parts/chapter:1.xhtml", chapter.as_bytes()), ("parts/images/red:1.png", image.as_slice())] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(data).unwrap();
        }
        let book = parse_epub(&zip.finish().unwrap().into_inner()).unwrap();
        assert_eq!(book.chapters.len(), 1);
        assert!(book.chapters[0].plain_text.contains("Visible words."));
        assert_eq!(book.chapters[0].images.len(), 1);
        assert_eq!(book.chapters[0].images[0].src, format!("data:image/png;base64,{}", STANDARD.encode(image)));
    }
    #[test]
    fn reject_traversal() {
        assert!(normalize_path("books/", "../../private").is_err());
        for path in ["https://example.com/book.xhtml", "http:relative", "file:relative.xhtml", ":invalid", "1:invalid", "file:///etc/passwd", "//example.com/a", "%2Fetc/passwd", "%5Cprivate", "..%2F..%2Fprivate", "%2e%2e/%2e%2e/private", "%2e%2e%2f%2e%2e%2fprivate", "https%3A%2F%2Fexample.com/a", "file%3A%2Fetc/passwd"] {
            assert!(normalize_path("books/", path).is_err(), "accepted {path}");
        }
        assert_eq!(normalize_path("books/", "chapter%3A1.xhtml?mode=read#section").unwrap(), "books/chapter:1.xhtml");
        assert_eq!(normalize_path("books/", "images%2Fred.png").unwrap(), "books/images/red.png");
        assert_eq!(normalize_path("books/", "images/red:1.png").unwrap(), "books/images/red:1.png");
        assert_eq!(normalize_path("books/", "./red:1.png").unwrap(), "books/red:1.png");
        assert!(normalize_path("books/", "file:relative.xhtml").is_err());
    }
}
