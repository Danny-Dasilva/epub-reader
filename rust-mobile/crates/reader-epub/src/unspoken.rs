//! Things a page shows that make no sense read aloud: figures laid out in
//! columns, program listings, equations, controls and the like. They stay on
//! the page. Anything that might be prose is left in the narration.
use crate::{attr, clean, notes::has_any, Document};
use std::ops::Range;

fn descendants<'a>(d: &'a Document, i: usize) -> impl Iterator<Item = usize> + 'a {
    let mut pending = vec![i];
    std::iter::from_fn(move || {
        let node = pending.pop()?;
        pending.extend(d.nodes[node].children.iter().rev().copied());
        Some(node)
    })
}

/// Media that this reader cannot play shows its fallback, "Your device does not
/// support audio", which is not part of the book. Form values are not either.
pub(crate) fn is_fallback(name: &str) -> bool {
    matches!(name, "audio" | "video" | "canvas" | "iframe" | "select" | "datalist" | "textarea")
}

/// A table of figures or short entries. Many books use tables to lay out
/// letters, plays and verse; those have long cells and are read.
pub(crate) fn is_data_table(d: &Document, table: usize) -> bool {
    if has_any(d, table, "role", &["presentation", "none"]) || attr(d, table, "aria-hidden") == Some("true") { return false; }
    let (mut rows, mut columns, mut headed) = (0, 0, false);
    let (mut cells, mut numeric, mut letters) = (0usize, 0usize, 0usize);
    for node in descendants(d, table).skip(1) {
        match d.local(node) {
            "table" => return false,
            "thead" => headed = true,
            "tr" => {
                rows += 1;
                columns = columns.max(d.nodes[node].children.iter().filter(|&&cell| matches!(d.local(cell), "td" | "th")).count());
            }
            name @ ("td" | "th") => {
                let text = clean(&d.text(node));
                let length = text.chars().count();
                if length > 160 { return false; }
                if name == "th" { headed = true; }
                if length == 0 { continue; }
                cells += 1;
                letters += length;
                let digits = text.chars().filter(char::is_ascii_digit).count();
                numeric += usize::from(digits > 0 && digits * 2 >= text.chars().filter(|c| c.is_alphanumeric()).count());
            }
            _ => {}
        }
    }
    let average = letters / cells.max(1);
    columns >= 2 && rows >= 2 && cells >= 4 && (numeric * 3 >= cells || (headed && average <= 60) || (columns >= 3 && average <= 25))
}

/// Program code or a drawing made of characters. Older books also use
/// preformatted text for verse and letters, which reads as ordinary words.
pub(crate) fn is_listing(d: &Document, i: usize, text: &str) -> bool {
    let named = |node| attr(d, node, "class").is_some_and(|class| class.split_whitespace().any(|name| {
        let name = name.to_ascii_lowercase();
        ["code", "listing", "source", "screen", "highlight", "language-", "lang-", "terminal", "console", "syntax"].iter().any(|part| name.contains(part))
    }));
    if descendants(d, i).take(8).any(|node| named(node) || matches!(d.local(node), "code" | "samp" | "kbd")) { return true; }
    let (mut words, mut marks) = (0usize, 0usize);
    for c in text.chars().filter(|c| !c.is_whitespace()) {
        if c.is_alphabetic() { words += 1; }
        else if !matches!(c, '.' | ',' | '\'' | '’' | '“' | '”' | '"' | '‘' | '!' | '?' | '-' | '—' | '–') && !c.is_ascii_digit() { marks += 1; }
    }
    // Statements end their lines the same way, over and over.
    let lines = text.lines().filter(|line| !line.trim().is_empty()).count();
    let closed = text.lines().filter(|line| line.trim_end().ends_with(['{', '}', ';', ')', '>'])).count();
    marks * 4 > words || (lines >= 3 && closed * 2 > lines && marks * 10 > words)
}

/// What to say for a picture that stands for letters in a line of text, such as
/// a decorated initial or a character the fonts of the day lacked.
pub(crate) fn pictured_letters(d: &Document, i: usize) -> Option<String> {
    let alt = clean(attr(d, i, "alt")?);
    let count = alt.chars().count();
    let declared = attr(d, i, "class").is_some_and(|class| class.split_whitespace().any(|name| {
        let name = name.to_ascii_lowercase();
        ["gaiji", "glyph", "dropcap", "drop-cap", "drop_cap", "initial"].iter().any(|part| name.contains(part))
    }));
    let letters = count > 0 && alt.chars().all(|c| c.is_alphabetic() || matches!(c, '“' | '"' | '‘' | '\'' | '’'));
    ((letters && (count == 1 || (count == 2 && !alt.starts_with(char::is_alphabetic)))) || (declared && (1..=12).contains(&count))).then_some(alt)
}

/// The words of a heading that is a picture of its text.
pub(crate) fn pictured_heading(d: &Document, i: usize) -> Option<String> {
    let alt = clean(attr(d, i, "alt")?);
    let lower = alt.to_lowercase();
    let file = lower.contains(['/', '\\', '_', '=']) || [".jpg", ".jpeg", ".png", ".gif", ".svg"].iter().any(|kind| lower.ends_with(kind));
    let generic = matches!(lower.trim_matches(|c: char| !c.is_alphabetic()), "" | "image" | "img" | "picture" | "illustration" | "decoration"
        | "ornament" | "logo" | "cover" | "graphic" | "figure" | "photo" | "chapter opener" | "divider" | "missing");
    (!file && !generic && (3..=120).contains(&alt.chars().count())).then_some(alt)
}

/// A raised or lowered number that is not a note, such as "10⁶" or "H₂O".
pub(crate) fn shifted_digits(text: &str, raised: bool) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.len() > 8 || !text.contains(|c: char| c.is_ascii_digit()) { return None; }
    text.chars().map(|c| Some(match (c, raised) {
        ('0'..='9', true) => ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][c as usize - '0' as usize],
        ('0'..='9', false) => ['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'][c as usize - '0' as usize],
        ('-' | '−' | '–', true) => '⁻',
        ('+', true) => '⁺',
        _ => return None,
    })).collect()
}

/// A short formula reads well enough inside a sentence. A longer one does not.
pub(crate) fn is_long_formula(d: &Document, math: usize, text: &str) -> bool {
    attr(d, math, "display") == Some("block") || attr(d, math, "mode") == Some("display") || text.chars().filter(|c| !c.is_whitespace()).count() > 12
}

/// The page about the edition: rights, printings and catalogue numbers.
pub(crate) fn is_copyright_page(title: &str, text: &str) -> bool {
    if text.len() > 9000 { return false; }
    if matches!(title.trim().to_lowercase().as_str(), "copyright" | "copyright page" | "copyright notice" | "copyright information") { return true; }
    let lower = text.to_lowercase();
    let says = |parts: &[&str]| parts.iter().any(|part| lower.contains(part));
    says(&["all rights reserved", "no part of this"]) && says(&["©", "copyright", "(c)"])
        && says(&["isbn", "library of congress", "first published", "first edition", "printed in", "published by", "cataloging", "cataloguing"])
}

/// TeX source, citations and long codes in finished text.
pub(crate) fn spans(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    // "(Jung, 1921)" is a citation in a chapter that cites; "(London, 1921)" is
    // a place in one that does not.
    let (mut likely, mut cites) = (Vec::new(), false);
    let mut resume = 0;
    for (at, c) in text.char_indices() {
        if at < resume { continue; }
        let rest = &text[at..];
        match c {
            '\\' | '$' => {
                let Some((open, close)) = [("\\(", "\\)"), ("\\[", "\\]"), ("$$", "$$")].into_iter().find(|(open, _)| rest.starts_with(open)) else { continue; };
                let Some(end) = rest[open.len()..].find(close).filter(|end| (1..=2000).contains(end)) else { continue; };
                let end = open.len() + end + close.len();
                found.push(at..at + end);
                resume = at + end;
            }
            '(' | '[' => {
                let close = if c == '(' { ')' } else { ']' };
                let Some(end) = rest.char_indices().take(240).find(|&(_, c)| c == close).map(|(end, _)| end) else { continue; };
                if let Some(certain) = author_year(&rest[1..end]) {
                    if certain { cites = true; found.push(at..at + end + 1); } else { likely.push(at..at + end + 1); }
                    resume = at + end + 1;
                }
            }
            c if c.is_ascii_alphanumeric() && !text[..at].ends_with(|c: char| c.is_alphanumeric()) => {
                let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '/' | '='))).unwrap_or(rest.len());
                resume = at + end;
                let token = &rest[..end];
                let digits = token.bytes().filter(u8::is_ascii_digit).count();
                // Hashes, keys and serial numbers.
                if token.len() >= 24 && digits >= 4 && token.split(['-', '_', '/', '+', '=']).any(|part| part.len() >= 8
                    && part.bytes().any(|c| c.is_ascii_digit()) && part.bytes().any(|c| c.is_ascii_alphabetic())) { found.push(at..at + end); }
            }
            _ => {}
        }
    }
    if cites || likely.len() >= 4 { found.extend(likely); }
    found
}

/// "Smith, 2004; Jones & Lee, 2010, p. 4": every part must name an author and
/// a year. Returns whether nothing but a citation is written this way.
fn author_year(text: &str) -> Option<bool> {
    let mut certain = text.contains(['&', ';']) || text.contains(" et al") || text.contains(" and ");
    for part in text.split(';') {
        let part = part.trim();
        let part = ["see also ", "see ", "e.g., ", "e.g. ", "cf. ", "See also ", "See "].iter().find_map(|start| part.strip_prefix(start)).unwrap_or(part);
        let Some(comma) = part.char_indices().find_map(|(at, c)| (c == ',' && part[at + 1..].trim_start().starts_with(|c: char| c.is_ascii_digit())).then_some(at)) else { return None; };
        let (names, rest) = (&part[..comma], part[comma + 1..].trim());
        let year = rest.get(..4).is_some_and(|year| year.bytes().all(|c| c.is_ascii_digit()) && matches!(&year[..2], "17" | "18" | "19" | "20"));
        if !year { return None; }
        // Further years, a letter that tells works apart, and pages.
        let tail = &rest[4..];
        if tail.split(|c: char| !c.is_alphabetic()).any(|word| word.len() > 1 && !matches!(word, "pp" | "ch" | "chap" | "para" | "paras")) { return None; }
        let names = names.replace(" et al.", "").replace(" et al", "").replace(" and ", " ").replace([',', '&'], " ");
        let mut count = 0;
        for name in names.split_whitespace() {
            let family = matches!(name, "de" | "la" | "van" | "von" | "der" | "den" | "di" | "du" | "le");
            if !family && !name.starts_with(char::is_uppercase) { return None; }
            if name.chars().any(|c| c.is_ascii_digit()) || MONTHS.contains(&name) { return None; }
            count += 1;
        }
        if count == 0 || count > 8 { return None; }
        certain |= !tail.trim().is_empty();
    }
    Some(certain)
}

const MONTHS: [&str; 14] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December", "Spring", "Summer"];
