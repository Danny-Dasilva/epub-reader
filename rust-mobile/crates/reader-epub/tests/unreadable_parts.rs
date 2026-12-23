//! Books with missing, damaged, unusually encoded or protected parts.
use reader_epub::{parse_epub, problem::{explain, Problem}, Book};
use std::io::{Cursor, Write};

const CONTAINER: &str = r#"<container><rootfiles><rootfile full-path="OPS/book.opf"/></rootfiles></container>"#;

fn package(hrefs: &[&str]) -> String {
    let items = hrefs.iter().enumerate().map(|(n, href)| format!(r#"<item id="c{n}" href="{href}" media-type="application/xhtml+xml"/>"#)).collect::<String>();
    let spine = (0..hrefs.len()).map(|n| format!(r#"<itemref idref="c{n}"/>"#)).collect::<String>();
    format!(r#"<package><metadata><title>Book</title><creator>Writer</creator></metadata><manifest><item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>{items}</manifest><spine toc="ncx">{spine}</spine></package>"#)
}

fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// One chapter per href. A chapter without a body is missing from the ZIP.
fn epub(chapters: &[(&str, Option<&[u8]>)], more: &[(&str, &[u8])]) -> Vec<u8> {
    let package = package(&chapters.iter().map(|(href, _)| *href).collect::<Vec<_>>());
    let names: Vec<String> = chapters.iter().map(|(href, _)| format!("OPS/{href}")).collect();
    let mut files = vec![("META-INF/container.xml", CONTAINER.as_bytes()), ("OPS/book.opf", package.as_bytes())];
    files.extend(names.iter().zip(chapters).filter_map(|(name, (_, body))| Some((name.as_str(), (*body)?))));
    files.extend(more);
    archive(&files)
}

/// The start of an entry's record in the central directory.
fn record(zip: &[u8], name: &str) -> usize {
    (0..zip.len()).find(|&at| zip[at..].starts_with(b"PK\x01\x02") && zip[at + 46..].starts_with(name.as_bytes())).unwrap()
}

fn says(book: &Book, chapter: usize, text: &str) -> bool { book.chapters[chapter].plain_text.contains(text) }

const ONE: &[u8] = br##"<html><body><p>First words with a note<a href="notes.xhtml#n1"><sup>1</sup></a> in them. See <a href="gone.xhtml">that</a>.</p></body></html>"##;
const LAST: &[u8] = b"<html><body><h1>Last</h1><p>Final words.</p></body></html>";
const NOTES: &[u8] = br##"<html><body><p id="n1"><a href="one.xhtml">1</a> The text of the note.</p></body></html>"##;

#[test]
fn unreadable_chapters_are_left_out_and_links_still_lead_to_the_right_place() {
    let contents = br#"<ncx><navMap>
        <navPoint><navLabel><text>One</text></navLabel><content src="one.xhtml"/></navPoint>
        <navPoint><navLabel><text>Gone</text></navLabel><content src="gone.xhtml"/><navPoint><navLabel><text>Part</text></navLabel><content src="bad.xhtml#x"/></navPoint></navPoint>
        <navPoint><navLabel><text>Last</text></navLabel><content src="last.xhtml"/></navPoint>
        <navPoint><navLabel><text>Notes</text></navLabel><content src="notes.xhtml"/></navPoint></navMap></ncx>"#;
    let bytes = epub(&[("gone.xhtml", None), ("one.xhtml", Some(ONE)), ("bad.xhtml", Some(b"<html>\xff\xfe\xff</html>")), ("bad%FFname.xhtml", None),
        ("last.xhtml", Some(LAST)), ("notes.xhtml", Some(NOTES))], &[("OPS/toc.ncx", contents)]);
    let book = parse_epub(&bytes).unwrap();
    assert_eq!(book.unreadable_chapters, 3);
    assert_eq!(book.chapters.iter().map(|chapter| chapter.id.as_str()).collect::<Vec<_>>(), ["c1", "c4", "c5"]);
    let contents: Vec<_> = book.navigation.contents.iter().map(|entry| (entry.label.as_str(), entry.depth, entry.chapter)).collect();
    assert_eq!(contents, [("One", 0, 0), ("Last", 0, 1), ("Notes", 0, 2)]);
    let note = book.navigation.notes.iter().find(|note| !note.back).unwrap();
    assert_eq!((note.chapter, note.target.0), (0, 2));
    assert_eq!(book.note_text(note), "The text of the note.");
    assert!(book.is_consistent());
    // The count is stored only when there is something to report, so the
    // content hash of other converted books does not change.
    assert!(serde_json::to_string(&book).unwrap().contains("unreadableChapters"));
    assert!(!serde_json::to_string(&parse_epub(&epub(&[("one.xhtml", Some(ONE))], &[])).unwrap()).unwrap().contains("unreadableChapters"));
}

#[test]
fn damaged_or_unsupported_chapter_data_is_left_out() {
    let good = epub(&[("one.xhtml", Some(ONE)), ("last.xhtml", Some(LAST))], &[]);
    let at = record(&good, "OPS/one.xhtml");
    let mut method = good.clone();
    method[at + 10] = 12; // bzip2
    let mut checksum = good.clone();
    checksum[at + 16] ^= 1;
    let mut header = good.clone();
    let local = u32::from_le_bytes(good[at + 42..at + 46].try_into().unwrap()) as usize;
    header[local] = 0;
    for bytes in [method, checksum, header] {
        let book = parse_epub(&bytes).unwrap();
        assert_eq!((book.chapters.len(), book.unreadable_chapters), (1, 1));
        assert!(says(&book, 0, "Final words."));
    }
}

#[test]
fn a_book_without_any_readable_chapter_fails() {
    let error = parse_epub(&epub(&[("one.xhtml", None), ("bad.xhtml", Some(b"\xff"))], &[])).unwrap_err();
    assert_eq!(Problem::of(&error), Problem::NoReadableText);
    assert!(error.contains("OPS/one.xhtml"), "{error}");
}

#[test]
fn security_limits_still_fail_the_whole_import() {
    for href in ["../../outside.xhtml", "https://example.com/c.xhtml", "%2Fetc/passwd"] {
        assert!(parse_epub(&epub(&[("one.xhtml", Some(ONE)), (href, None)], &[])).is_err(), "{href}");
    }
    let good = epub(&[("one.xhtml", Some(ONE)), ("last.xhtml", Some(LAST))], &[]);
    let at = record(&good, "OPS/last.xhtml");
    // Expands past the size it declares.
    let mut hidden = good.clone();
    hidden[at + 24..at + 28].copy_from_slice(&10u32.to_le_bytes());
    assert!(parse_epub(&hidden).unwrap_err().contains("size mismatch"));
    let mut huge = good.clone();
    huge[at + 24..at + 28].copy_from_slice(&(65 * 1024 * 1024u32).to_le_bytes());
    assert_eq!(Problem::of(&parse_epub(&huge).unwrap_err()), Problem::TooLarge);
    let deep = format!("<html><body>{}Deep{}</body></html>", "<div>".repeat(300), "</div>".repeat(300));
    let error = parse_epub(&epub(&[("one.xhtml", Some(ONE)), ("deep.xhtml", Some(deep.as_bytes()))], &[])).unwrap_err();
    assert_eq!(Problem::of(&error), Problem::TooLarge);
}

#[test]
fn chapters_contents_and_package_use_their_declared_encoding() {
    let windows = |text: &str| text.chars().map(|c| match c { '’' => 0x92, '“' => 0x93, '”' => 0x94, c => u8::try_from(u32::from(c)).unwrap() }).collect::<Vec<u8>>();
    let utf16 = |text: &str, mark: bool| text.encode_utf16().flat_map(u16::to_be_bytes).fold(if mark { vec![0xfe, 0xff] } else { vec![] }, |mut all, byte| { all.push(byte); all });
    let package = windows(&format!(r#"<?xml version="1.0" encoding="ISO-8859-1"?>{}"#, package(&["a.xhtml", "b.xhtml", "c.xhtml", "d.xhtml"]).replace("Writer", "José")));
    let contents = windows(r#"<?xml version="1.0" encoding="windows-1252"?><ncx><navMap><navPoint><navLabel><text>L’été</text></navLabel><content src="a.xhtml"/></navPoint><navPoint><navLabel><text>B</text></navLabel><content src="b.xhtml"/></navPoint></navMap></ncx>"#);
    let body = "<body><p>“Déjà vu” isn’t new.</p></body></html>";
    let book = parse_epub(&archive(&[("META-INF/container.xml", CONTAINER.as_bytes()), ("OPS/book.opf", &package), ("OPS/toc.ncx", &contents),
        ("OPS/a.xhtml", &windows(&format!(r#"<?xml version="1.0" encoding="windows-1252"?><html>{body}"#))),
        ("OPS/b.xhtml", &windows(&format!(r#"<html><head><meta http-equiv="Content-Type" content="text/html; charset=windows-1252"/></head>{body}"#))),
        ("OPS/c.xhtml", &utf16(&format!(r#"<?xml version="1.0" encoding="UTF-16"?><html>{body}"#), true)),
        ("OPS/d.xhtml", &utf16(&format!(r#"<?xml version="1.0" encoding="UTF-16BE"?><html>{body}"#), false))])).unwrap();
    assert_eq!(book.author, "José");
    assert_eq!(book.navigation.contents[0].label, "L’été");
    assert_eq!(book.chapters.len(), 4);
    for chapter in 0..4 { assert!(says(&book, chapter, "“Déjà vu” isn’t new."), "{chapter}"); }
}

fn encryption(entries: &[(&str, &str)]) -> String {
    let data = entries.iter().map(|(algorithm, path)| format!(r#"<enc:EncryptedData xmlns:enc="http://www.w3.org/2001/04/xmlenc#"><enc:EncryptionMethod Algorithm="{algorithm}"/><enc:CipherData><enc:CipherReference URI="{path}"/></enc:CipherData></enc:EncryptedData>"#)).collect::<String>();
    format!(r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container">{data}</encryption>"#)
}

#[test]
fn encrypted_chapters_are_copy_protection_and_obfuscated_fonts_are_not() {
    let fonts = encryption(&[("http://www.idpf.org/2008/embedding", "OPS/fonts/a.otf"), ("http://ns.adobe.com/pdf/enc#RC", "OPS/fonts/b.otf")]);
    let book = parse_epub(&epub(&[("one.xhtml", Some(ONE))], &[("META-INF/encryption.xml", fonts.as_bytes()), ("OPS/fonts/a.otf", b"\xff\x00")])).unwrap();
    assert_eq!(book.chapters.len(), 1);
    for path in ["OPS/my%20last.xhtml", "/OPS/my last.xhtml"] {
        let protected = encryption(&[("http://www.idpf.org/2008/embedding", "OPS/fonts/a.otf"), ("http://www.w3.org/2001/04/xmlenc#aes128-cbc", path)]);
        let error = parse_epub(&epub(&[("one.xhtml", Some(ONE)), ("my%20last.xhtml", None)], &[("META-INF/encryption.xml", protected.as_bytes()), ("OPS/my last.xhtml", b"\xf0\x81\xff")])).unwrap_err();
        assert_eq!(Problem::of(&error), Problem::CopyProtected);
    }
    // A damaged list says nothing about the chapters.
    assert!(parse_epub(&epub(&[("one.xhtml", Some(ONE))], &[("META-INF/encryption.xml", b"<encryption")])).is_ok());
}

#[test]
fn every_failure_has_a_plain_explanation() {
    let package = package(&["one.xhtml"]);
    for bytes in [b"plain text".to_vec(), archive(&[("photo.jpg", b"x")]), archive(&[("META-INF/container.xml", b"<container")]),
        archive(&[("META-INF/container.xml", b"<container><rootfile/></container>")]), archive(&[("META-INF/container.xml", CONTAINER.as_bytes())]),
        archive(&[("META-INF/container.xml", CONTAINER.as_bytes()), ("OPS/book.opf", &package.as_bytes()[..40])]),
        epub(&[("one.xhtml", Some(ONE))], &[]).split_at(300).0.to_vec()] {
        let error = parse_epub(&bytes).unwrap_err();
        assert_eq!(Problem::of(&error), Problem::Damaged, "{error}");
    }
    let full = std::io::Error::from_raw_os_error(28).to_string();
    assert_eq!(Problem::of(&format!("Could not add book: {full}")), Problem::StorageFull);
    assert_eq!(Problem::of("library lock poisoned"), Problem::Other);
    use Problem::*;
    for problem in [CopyProtected, Damaged, TooLarge, NoReadableText, StorageFull, BackupDamaged, BackupTooNew, Other] {
        let message = problem.message();
        assert!(message.ends_with('.') && message.matches(". ").count() == 0 && !message.contains("error"), "{message}");
    }
    assert_eq!(explain(&full), StorageFull.message());
}
