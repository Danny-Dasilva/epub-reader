use std::io::Write;
use reader_epub::{navigation::ContentsEntry, parse_epub, speech_cursor, Book};

/// Files are (path, body). The navigation document sits in its own folder, as some publishers do.
fn book(contents: &str, files: &[(&str, &str)]) -> Book {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let mut add = |path: &str, text: String| {
        zip.start_file(path, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    add("META-INF/container.xml", r#"<container><rootfiles><rootfile full-path="OPS/book.opf"/></rootfiles></container>"#.into());
    let items = files.iter().enumerate().map(|(n, (path, _))| format!(r#"<item id="c{n}" href="{path}" media-type="application/xhtml+xml"/>"#)).collect::<String>();
    let spine = (0..files.len()).map(|n| format!(r#"<itemref idref="c{n}"/>"#)).collect::<String>();
    add("OPS/book.opf", format!(r#"<package><metadata><title>Book</title></metadata><manifest><item id="nav" href="nav/toc.xhtml" properties="nav" media-type="application/xhtml+xml"/>{items}</manifest><spine>{spine}</spine></package>"#));
    add("OPS/nav/toc.xhtml", format!(r#"<html xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol>{contents}</ol></nav></body></html>"#));
    for (path, body) in files { add(&format!("OPS/{path}"), format!("<html><head><title>{}</title></head><body>{body}</body></html>", path.rsplit('/').next().unwrap().trim_end_matches(".xhtml").replace('_', " "))); }
    let book = parse_epub(&zip.finish().unwrap().into_inner()).unwrap();
    assert!(book.is_consistent());
    book
}
fn places(entries: &[ContentsEntry]) -> Vec<(&str, usize, usize, usize)> {
    entries.iter().map(|entry| (entry.label.as_str(), entry.depth, entry.chapter, entry.sentence)).collect()
}

#[test]
fn contents_follow_the_publisher_and_leave_front_matter_out() {
    let book = book(r#"<li><a href="../01_one.xhtml#top">Chapter 1: One</a></li><li><a href="../02_two.xhtml">Chapter 2: Two</a><ol><li><a href="../02_two.xhtml#late">A closer look</a></li></ol></li><li><a href="missing.xhtml">Gone</a></li>"#, &[
        ("00.front_matter.xhtml", r#"<p>Praise for this wonderful and quite long-winded book, from many people.</p><p>More.</p>"#),
        ("00.list.xhtml", r#"<p><a href="01_one.xhtml">Chapter 1: One</a></p><p><a href="02_two.xhtml#late">Chapter 2: Two</a></p><p>Read <a href="01_one.xhtml">one</a> before you read any of the others.</p>"#),
        ("01_one.xhtml", r#"<div id="top"><h1>One</h1><p>First. Second.</p></div>"#),
        ("02_two.xhtml", r#"<h1>Two</h1><p>First. Second.</p><p id="late">Third. Fourth.</p>"#),
    ]);
    let navigation = &book.navigation;
    let late = book.chapters[3].sentences.iter().position(|sentence| sentence.text == "Third.").unwrap();
    assert_eq!(places(&navigation.contents), [("Chapter 1: One", 0, 2, 0), ("Chapter 2: Two", 0, 3, 0), ("A closer look", 1, 3, late)]);
    // The filename title is replaced by the page's opening words, and is not read out.
    assert_eq!(navigation.names[0], "Praise for this wonderful and quite…");
    assert!(speech_cursor::first_title_is_duplicate(&book.chapters[0]));
    assert_eq!(speech_cursor::SpeechCursor::new(&book, 0, 0).next().unwrap().sentence, 1);
    // Before the first entry, the page's own name is shown. Afterwards the entry's is.
    assert_eq!(book.place_name(0, 1), navigation.names[0]);
    assert_eq!(book.place_name(3, late - 1), "Chapter 2: Two");
    assert_eq!(book.place_name(3, late + 1), "A closer look");
    // A contents page links from whole lines. A reference inside prose does not.
    let line = |text: &str| book.chapters[1].sentences.iter().rposition(|sentence| sentence.text.starts_with(text)).unwrap();
    assert_eq!(navigation.link(1, line("Chapter 1: One")), Some((2, 0)));
    assert_eq!(navigation.link(1, line("Chapter 2: Two")), Some((3, late)));
    assert_eq!(navigation.link(1, line("Read one")), None);
    // Subsections are in the list, but Next chapter does not stop at them.
    assert_eq!(navigation.adjacent(4, 3, 0, true), None);
    assert_eq!(navigation.adjacent(4, 2, 1, true), Some((3, 0)));
    assert_eq!(navigation.adjacent(4, 3, late, false), Some((3, 0)));
    assert_eq!(navigation.adjacent(4, 0, 0, false), None);
    // Previous restarts a chapter that is under way, and leaves one that has just begun.
    assert_eq!(navigation.skip(4, 3, 3, false), Some((3, 0)));
    assert_eq!(navigation.skip(4, 3, 2, false), Some((2, 0)));
    assert_eq!(navigation.skip(4, 0, 1, false), Some((0, 0)));
    assert_eq!(navigation.skip(4, 0, 0, false), None);
    assert_eq!(navigation.skip(4, 2, 1, true), Some((3, 0)));
}

#[test]
fn chapters_inside_one_file_are_separate_places() {
    let book = book(r##"<li><a href="../all.xhtml">Whole Story</a><ol><li><a href="../all.xhtml#a">I</a></li><li><a href="../all.xhtml#b%20b">II</a></li></ol></li>"##,
        &[("all.xhtml", r#"<h1>Whole Story</h1><p>Opening words.</p><h2 id="a">I</h2><p>Alpha text.</p><h2 id="b b">II</h2><p>Beta text.</p>"#)]);
    let navigation = &book.navigation;
    let at = |text: &str| book.chapters[0].sentences.iter().position(|sentence| sentence.text == text).unwrap();
    assert_eq!(places(&navigation.contents), [("Whole Story", 0, 0, 0), ("I", 1, 0, at("I")), ("II", 1, 0, at("II"))]);
    assert_eq!(navigation.adjacent(1, 0, 0, true), Some((0, at("I"))));
    assert_eq!(navigation.adjacent(1, 0, at("Alpha text."), true), Some((0, at("II"))));
    assert_eq!(navigation.adjacent(1, 0, at("Beta text."), true), None);
    assert_eq!(navigation.adjacent(1, 0, at("Beta text."), false), Some((0, at("II"))));
    assert!(navigation.contents.iter().map(|entry| entry.bytes).sum::<usize>() <= book.chapters[0].plain_text.len());
}

#[test]
fn a_title_repeated_just_below_a_chapter_number_is_said_once() {
    let book = book(r#"<li><a href="../one.xhtml">Chapter 6: one</a></li><li><a href="../two.xhtml">two</a></li>"#, &[
        ("one.xhtml", "<p>Chapter 6</p><h1>one</h1><p>Body.</p>"),
        ("two.xhtml", "<p>A long opening paragraph that is clearly a part of the prose.</p><h1>two</h1><p>Body.</p>")]);
    let said = |chapter| speech_cursor::SpeechCursor::new(&book, chapter, 0).take_while(|item| item.chapter == chapter)
        .map(|item| book.chapters[chapter].sentences[item.sentence].text.as_str()).collect::<Vec<_>>();
    assert_eq!(said(0), ["Chapter 6", "one", "Body."]);
    assert_eq!(said(1)[0], "two.");
}

#[test]
fn a_book_without_contents_lists_every_chapter() {
    let book = book("", &[("cover.xhtml", "<p>A cover.</p>"), ("a.xhtml", "<p>Text.</p>"), ("03.x.xhtml", "<p>Short opening</p><p>Text.</p>")]);
    assert_eq!(places(&book.navigation.contents), [("Cover", 0, 0, 0), ("a", 0, 1, 0), ("Short opening", 0, 2, 0)]);
    assert_eq!(book.navigation.current(1, 0), Some(1));
}
