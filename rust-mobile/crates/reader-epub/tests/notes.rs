use reader_epub::{notes::MARKER, parse_epub, speech_cursor::{self, SpeechCursor}, Book, Sentence};
use std::io::Write;

const SUPER: &str = "/* print */ span.up, .ref > .up { font-size: 70%; vertical-align: super } .gone { display: none }
    @media amzn-kf8 { p { display: none } } .shown { display: none } .shown { display: block }";

fn book(files: &[(&str, &str)]) -> Book {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let mut add = |path: &str, text: String| {
        zip.start_file(path, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    add("META-INF/container.xml", r#"<container><rootfiles><rootfile full-path="OPS/book.opf"/></rootfiles></container>"#.into());
    let items = files.iter().enumerate().map(|(n, (path, _))| format!(r#"<item id="c{n}" href="{path}" media-type="application/xhtml+xml"/>"#)).collect::<String>();
    let spine = (0..files.len()).map(|n| format!(r#"<itemref idref="c{n}"/>"#)).collect::<String>();
    add("OPS/book.opf", format!(r#"<package><metadata><title>Book</title></metadata><manifest>{items}</manifest><spine>{spine}</spine></package>"#));
    add("OPS/css/book.css", SUPER.into());
    for (path, body) in files {
        let title = path.trim_end_matches(".xhtml").replace('_', " ");
        add(&format!("OPS/{path}"), format!(r#"<html xmlns:epub="http://www.idpf.org/2007/ops"><head><title>{title}</title><link rel="stylesheet" href="css/book.css"/></head><body>{body}</body></html>"#));
    }
    let book = parse_epub(&zip.finish().unwrap().into_inner()).unwrap();
    assert!(book.is_consistent());
    book
}

/// Everything continuous playback says, with gaps closed.
fn heard(book: &Book) -> Vec<String> {
    SpeechCursor::new(book, 0, 0).map(|item| item.text.split_whitespace().collect::<Vec<_>>().join(" ")).collect()
}

fn body(html: &str) -> (Book, String) {
    let book = book(&[("Chapter.xhtml", html)]);
    let heard = heard(&book)[1..].join(" ");
    (book, heard)
}

fn find<'a>(book: &'a Book, text: &str) -> (usize, usize, &'a Sentence) {
    book.chapters.iter().enumerate().find_map(|(chapter, item)| item.sentences.iter().enumerate()
        .find(|(_, sentence)| sentence.text.contains(text)).map(|(index, sentence)| (chapter, index, sentence))).expect(text)
}

#[test]
fn markers_are_shown_and_never_spoken_whatever_their_markup() {
    for (html, shown) in [
        (r##"<p>Some words<a epub:type="noteref" href="#n1">1</a> follow.</p>"##, "Some words¹ follow."),
        (r##"<p>Some words<a role="doc-noteref" href="#n1">[12]</a> follow.</p>"##, "Some words¹² follow."),
        (r##"<p>Some words<sup><a href="#x">3</a></sup> follow.</p>"##, "Some words³ follow."),
        (r##"<p>Some words<a href="#x"><sup>3a</sup></a> follow.</p>"##, "Some words³a follow."),
        (r##"<p>Some words<a href="#fn4">4</a> follow.</p>"##, "Some words⁴ follow."),
        (r##"<p>Some words<a href="#x"><sup>b</sup></a> follow.</p>"##, "Some wordsb follow."),
        (r##"<p>Some words<a href="#x">*</a> follow.</p>"##, "Some words* follow."),
        (r#"<p>Some words<sup>17</sup> follow.</p>"#, "Some words¹⁷ follow."),
        (r#"<p>Some words<sup>†</sup> follow.</p>"#, "Some words† follow."),
        (r#"<p>Some words<span class="up">9</span> follow.</p>"#, "Some words⁹ follow."),
        (r#"<p>Some words<span style="vertical-align: super">9</span> follow.</p>"#, "Some words⁹ follow."),
        (r##"<p>Some words<sup><a href="#a">4</a>, <a href="#b">5</a></sup> follow.</p>"##, "Some words⁴, ⁵ follow."),
        ("<p>Some words[12] follow.</p>", "Some words[12] follow."),
        ("<p>Some words¹² follow.</p>", "Some words¹² follow."),
        ("<p>Some words* follow.</p>", "Some words* follow."),
        (r##"<p>Some words<a class="noteref" href="#n"><img src="note.png" alt=""/></a> follow.</p>"##, "Some words* follow."),
    ] {
        let (book, heard) = body(html);
        let (_, _, sentence) = find(&book, "Some words");
        assert_eq!(sentence.text, shown, "{html}");
        assert_eq!(heard, "Some words follow.", "{html}");
        // Word timings are offsets into the displayed text.
        assert_eq!(sentence.spoken().len(), sentence.text.len());
        assert_eq!(sentence.spoken().find("follow"), sentence.text.find("follow"));
        let marker = sentence.formatting.iter().find(|span| span.kind == MARKER).expect(html);
        assert!(!sentence.text[marker.start_index..marker.end_index].contains("follow"));
        assert!(book.chapters[0].images.is_empty(), "a marker picture is not an illustration");
    }
}

#[test]
fn numbers_that_carry_meaning_are_still_spoken() {
    for (html, expected) in [
        ("<p>An area of 5 m<sup>2</sup> here.</p>", "An area of 5 m² here."),
        ("<p>About 12 cm<sup>3</sup> here.</p>", "About 12 cm³ here."),
        ("<p>So x<sup>2</sup> grows.</p>", "So x² grows."),
        ("<p>Then 10<sup>6</sup> cells.</p>", "Then 10⁶ cells."),
        ("<p>With (a + b)<sup>2</sup> known.</p>", "With (a + b)² known."),
        ("<p>The 1<sup>st</sup> of May.</p>", "The 1st of May."),
        ("<p>Dating by <sup>14</sup>C works.</p>", "Dating by ¹⁴C works."),
        ("<p>Add <sup>1</sup>/<sub>2</sub> cup.</p>", "Add ¹/₂ cup."),
        (r##"<p>Turn to <a href="#c2">2</a> or <a href="#c3">chapter 3</a>.</p>"##, "Turn to 2 or chapter 3."),
        (r##"<p>The <a epub:type="noteref" href="#n">Emperor</a> spoke.</p>"##, "The Emperor spoke."),
        ("<p>He quoted “nine”, then array[3](x) and $1,000.</p>", "He quoted “nine”, then array[3](x) and $1,000."),
        ("<p>See vol.12 The rest is lost.</p>", "See vol.12 The rest is lost."),
        ("<p>Issue 31[2], page 4.</p>", "Issue 31[2], page 4."),
    ] {
        assert_eq!(body(html).1, expected, "{html}");
    }
    // The same raised number is a note after a word, a quotation or a year.
    for html in ["<p>It ended in 1959<sup>2</sup> here.</p>", "<p>It ended (see below)<sup>2</sup> here.</p>", "<p>It “ended”<sup>2</sup> here.</p>"] {
        assert!(!body(html).1.contains("2 ") && !body(html).1.contains("2h"), "{html}");
    }
}

#[test]
fn a_marker_does_not_join_sentences_or_start_the_next_one() {
    let (book, _) = body("<p>One ends.”<sup>1</sup> Two ends.<sup>2</sup>Three ends. <sup>3</sup> Four ends<sup>4</sup>. Mr.<sup>5</sup> Smith left.</p>");
    let texts: Vec<_> = book.chapters[0].sentences[1..].iter().map(|sentence| sentence.text.as_str()).collect();
    assert_eq!(texts, ["One ends.”¹", "Two ends.²", "Three ends. ³", "Four ends⁴.", "Mr.⁵ Smith left."]);
}

#[test]
fn linked_notes_open_from_their_marker_and_stay_out_of_the_narration() {
    // Project Gutenberg sets each note between the paragraphs.
    let (book, heard) = body(r##"<p>First <a id="r1" href="#linknote-1">1</a> words.</p><p><a id="linknote-1"></a></p>
        <p class="foot">1 (<a href="#r1">return</a>)<br/>[ The note itself. It is long.]</p><p>Next words.</p>"##);
    assert_eq!(heard, "First words. Next words.");
    let [note, back] = &book.navigation.notes[..] else { panic!("{:?}", book.navigation.notes) };
    assert_eq!(&book.chapters[0].sentences[note.sentence].text[note.start..note.end], "¹");
    assert_eq!(book.note_text(note), "The note itself. It is long.");
    assert!(back.back && back.target.1 == note.sentence);

    // EPUB 3 marks up both ends, and may hide the note until it is opened.
    let (book, heard) = body(r##"<p>First<a epub:type="noteref" href="#n">*</a> words.</p><aside epub:type="footnote" id="n" hidden="hidden"><p>The note.</p><p>More of it.</p></aside><p>Next words.</p>"##);
    assert_eq!(heard, "First words. Next words.");
    assert_eq!(book.note_text(&book.navigation.notes[0]), "The note.\n\nMore of it.");

    // Notes in a list, each with an arrow back to the text.
    let (book, heard) = body(r##"<p>First<sup id="r1"><a href="#e1">1</a></sup> words<sup id="r2"><a href="#e2">2</a></sup>.</p><hr/>
        <ol><li id="e1"><p>One. <a href="#r1">↩</a></p></li><li id="e2"><p>Two. <a href="#r2">↩</a></p></li></ol>"##);
    assert_eq!(heard, "First words .");
    let notes: Vec<_> = book.navigation.notes.iter().filter(|note| !note.back).map(|note| book.note_text(note)).collect();
    assert_eq!(notes, ["One.", "Two."]);
    // Stepping by sentence passes over them as well.
    assert_eq!(speech_cursor::adjacent_reading_sentence(&book, 0, 1, true), None);
    assert_eq!(speech_cursor::speech_counts(&book, 0, 0).unwrap().chapter_total, 2);
}

#[test]
fn a_note_that_only_points_to_another_shows_that_one_too() {
    let page = |chapter: &str, last: &str| format!(r##"<p>A{chapter}<sup><a href="notes.xhtml#{chapter}1">1</a></sup> b<sup><a href="notes.xhtml#{chapter}2">2</a></sup>
        c<sup><a href="notes.xhtml#{chapter}3">3</a></sup>.</p>{last}"##);
    let book = book(&[("one.xhtml", &page("x", "")), ("two.xhtml", &page("y", "")), ("notes.xhtml", r#"
        <p id="x1">1. Smith, <i>Trees</i>.</p><p id="x2">2. See Note 1.</p><p id="x3">3. See chapter 2, note 1.</p>
        <p id="y1">1. Jones, <i>Rivers</i>.</p><p id="y2">2. Ibid., 40.</p><p id="y3">3. Cf. note 2 above.</p>"#)]);
    let notes: Vec<_> = book.navigation.notes.iter().filter(|note| !note.back).map(|note| book.note_text(note)).collect();
    assert_eq!(notes, ["Smith, Trees.", "See Note 1.\n\nNote 1: Smith, Trees.", "See chapter 2, note 1.", "Jones, Rivers.",
        "Ibid., 40.\n\nNote 1: Jones, Rivers.", "Cf. note 2 above.\n\nNote 2: Ibid., 40.\n\nNote 1: Jones, Rivers."]);
}

#[test]
fn unlinked_endnotes_are_matched_by_number() {
    let first = r#"<h1>One</h1><p>Listening<span class="up">1</span> matters. It helps.<span class="up">2</span></p>"#;
    let second = r#"<h1>Two</h1><p>Practice<span class="up">3</span> too.</p>"#;
    let notes = r#"<h1>Endnotes</h1><p><b>1</b>. Rogers (1959). A theory.</p><p>2. Truax.</p><p>Also Carkhuff.</p><p>3. Gladwell.</p>"#;
    let book = book(&[("One.xhtml", first), ("Two.xhtml", second), ("Notes.xhtml", notes), ("After.xhtml", "<p>About the author.</p>")]);
    let texts: Vec<_> = book.navigation.notes.iter().map(|note| book.note_text(note)).collect();
    assert_eq!(texts, ["Rogers (1959). A theory.", "Truax.\n\nAlso Carkhuff.", "Gladwell."]);
    // Playback goes past the endnotes, which can still be opened and heard.
    assert_eq!(heard(&book), ["One", "Listening matters.", "It helps.", "Two", "Practice too.", "After.", "About the author."]);
    assert!(!book.chapters[2].linear);
    assert!(SpeechCursor::new(&book, 2, 0).take(3).all(|item| item.chapter == 2));
}

#[test]
fn numbering_that_restarts_is_matched_only_when_both_sides_agree() {
    let chapter = |name: &str| format!(r#"<h1>{name}</h1><p>Words<sup>1</sup> and more<sup>2</sup>.</p>"#);
    let (one, two) = (chapter("One"), chapter("Two"));
    let both = book(&[("One.xhtml", &one), ("Two.xhtml", &two),
        ("Notes.xhtml", "<h1>Notes</h1><h2>One</h2><p>1. Alpha.</p><p>2. Beta.</p><h2>Two</h2><p>1. Gamma.</p><p>2. Delta.</p>")]);
    assert_eq!(both.navigation.notes.iter().map(|note| both.note_text(note)).collect::<Vec<_>>(), ["Alpha.", "Beta.", "Gamma.", "Delta."]);
    let unclear = book(&[("One.xhtml", &one), ("Two.xhtml", &two), ("Notes.xhtml", "<h1>Notes</h1><p>1. Alpha.</p><p>2. Beta.</p>")]);
    assert!(unclear.navigation.notes.is_empty(), "a wrong note is worse than none");
}

#[test]
fn starred_notes_in_plain_text_books_are_found() {
    let (book, heard) = body("<p>The procession.*</p><p>*See later chapters. They say more.</p><p>It went on.</p><p>* * *</p><p>Later.</p>");
    assert_eq!(heard, "The procession. It went on. * * * Later.");
    assert_eq!(book.note_text(&book.navigation.notes[0]), "See later chapters. They say more.");
}

#[test]
fn other_matter_that_interrupts_listening_is_silent() {
    for (html, expected) in [
        ("<p>See https://www.example.com/a/b?c=1, please.</p>", "See example.com , please."),
        ("<p>Visit www.example.org today.</p>", "Visit example.org today."),
        ("<p>[Illustration]</p><p>After.</p>", "After."),
        (r#"<p>A long<span class="pagenum">[Pg 12]</span> road.</p>"#, "A long road."),
        (r#"<p>A line,<span class="lnum">20</span></p><p>and more.</p>"#, "A line, and more."),
        (r#"<header class="pg-boilerplate"><p>This eBook is for anyone.</p></header><p>Begin.</p>"#, "Begin."),
        (r#"<p>Kept.</p><p class="gone">Hidden.</p><p class="shown">Also kept.</p>"#, "Kept. Also kept."),
        ("<p>Hy\u{ad}phen\u{200b}ated words.</p>", "Hyphenated words."),
        (r##"<h2>Part <a href="#top">¶</a></h2><p>Text.</p>"##, "Part Text."),
        (r##"<p>As shown <a class="biblioref" href="#s">[Smith 2004]</a> before.</p>"##, "As shown before."),
    ] {
        assert_eq!(body(html).1, expected, "{html}");
    }
}

#[test]
fn contents_and_indexes_are_passed_over_but_a_title_page_is_not() {
    let list = (1..=6).map(|n| format!(r#"<p><a href="One.xhtml#s{n}">Chapter {n}</a></p>"#)).collect::<String>();
    let one = (1..=6).map(|n| format!(r#"<p id="s{n}">Text {n}.</p>"#)).collect::<String>();
    let title_page = format!("<h1>The Great Book</h1><h2>Contents</h2>{list}");
    let contents = format!("<h1>Contents</h1>{list}");
    let index = "<h1>Index</h1><p>apples, 12, 45–47</p><p>pears, 9</p>";
    let book = book(&[("Title.xhtml", &title_page), ("Contents.xhtml", &contents), ("One.xhtml", &one), ("Index.xhtml", index)]);
    let heard = heard(&book).join(" ");
    assert_eq!(heard, "Title. The Great Book One. Text 1. Text 2. Text 3. Text 4. Text 5. Text 6.");
    assert_eq!(book.navigation.link(0, find(&book, "Chapter 3").1), Some((2, 3)), "the list can still be tapped");
}

#[test]
fn a_note_on_a_heading_is_not_part_of_the_chapter_name() {
    let book = book(&[("Chapter.xhtml", r##"<h1>Chapter<a href="#fn1"><sup>1</sup></a></h1><p>Text.</p><p id="fn1">1. A note.</p>"##)]);
    assert_eq!(book.chapters[0].title, "Chapter");
    assert_eq!(heard(&book), ["Chapter", "Text."], "the title is read once");
}

/// The page's text, and what is read of it.
fn page(html: &str) -> (String, String) {
    let (book, heard) = body(html);
    let shown = book.chapters[0].sentences[1..].iter().map(|sentence| sentence.text.as_str()).collect::<Vec<_>>().join(" ");
    (shown, heard)
}

#[test]
fn tables_listings_and_equations_are_shown_but_not_read() {
    for (html, shown, expected) in [
        ("<p>Sales rose.</p><table><caption>Table 1. Sales by year.</caption><tr><th>Year</th><th>Units</th></tr><tr><td>1990</td><td>45</td></tr><tr><td>1991</td><td>62</td></tr></table><p>They fell later.</p>",
            "Sales rose. Table 1. Sales by year. Year · Units 1990 · 45 1991 · 62 They fell later.", "Sales rose. Table 1. Sales by year. They fell later."),
        ("<p>Run this:</p><pre><code>let x = 1;\nprint(x);</code></pre><p>It prints one.</p>",
            "Run this: let x = 1; print(x); It prints one.", "Run this: It prints one."),
        (r#"<p>So</p><math display="block"><mi>a</mi><mo>=</mo><mfrac><mi>b</mi><mi>c</mi></mfrac></math><p>holds when <math><msup><mi>x</mi><mn>2</mn></msup></math> is small.</p>"#,
            "So a=b/c holds when x² is small.", "So holds when x² is small."),
        (r"<p>Here \(x^2 + y^2\) is the sum.</p>", r"Here \(x^2 + y^2\) is the sum.", "Here is the sum."),
        ("<p>Watch this. <video src=\"a.mp4\">Your reader cannot play video.</video></p><p>Then go on.</p>", "Watch this. Then go on.", "Watch this. Then go on."),
        ("<p>A drawing shows the parts in order.</p><svg><text>A</text><text>B</text></svg><p>Then go on.</p>", "A drawing shows the parts in order. AB Then go on.", "A drawing shows the parts in order. Then go on."),
        ("<p>It costs <del>ten</del> nine pounds.</p>", "It costs ten nine pounds.", "It costs nine pounds."),
        ("<p>It is known (Smith &amp; Lee, 2004; Jones et al., 2010a, p. 4) that (Brown, 1999) agreed (in May, 1999).</p>",
            "It is known (Smith & Lee, 2004; Jones et al., 2010a, p. 4) that (Brown, 1999) agreed (in May, 1999).", "It is known that agreed (in May, 1999)."),
        ("<p>The key 9f86d081884c7d659a2feaa0c55ad015 matched.</p>", "The key 9f86d081884c7d659a2feaa0c55ad015 matched.", "The key matched."),
    ] {
        assert_eq!(page(html), (shown.to_string(), expected.to_string()), "{html}");
    }
}

#[test]
fn listings_keep_their_indentation() {
    let (book, _) = body("<p>Before.</p><pre>fn main() {\n    let x = 1;\n\tif x {\n\n  \tstop. Now.\n}</pre><p>\n   After.<br/>  Then.</p>");
    let chapter = &book.chapters[0];
    let indents: Vec<_> = chapter.sentences.iter().skip(1).map(|sentence| (sentence.text.as_str(), chapter.indent(sentence))).collect();
    assert_eq!(indents, [("Before.", 0), ("fn main() {", 0), ("let x = 1;", 4), ("if x {", 4), ("stop.", 4), ("Now.", 0), ("}", 0), ("After.", 0), ("Then.", 0)]);
    let joined: Vec<_> = chapter.sentences.iter().filter(|sentence| chapter.continues_lines(sentence)).map(|sentence| sentence.text.as_str()).collect();
    assert_eq!(joined, ["let x = 1;", "if x {", "}"]); // a blank line stays before "stop."
}

#[test]
fn prose_in_unusual_markup_is_still_read() {
    for html in [
        // Plays, letters and verse are often laid out with tables or as preformatted text.
        "<table><tr><td>HAMLET.</td><td>To be, or not to be, that is the question, and it is a long one.</td></tr><tr><td>GHOST.</td><td>Mark me, for my hour is almost come when I must render up myself.</td></tr></table>",
        "<table><tr><td>Dear Sir,</td></tr><tr><td>Thank you for your letter.</td></tr></table>",
        "<pre>Shall I compare thee to a summer’s day?\nThou art more lovely and more temperate:</pre>",
        "<p>He met her (in London, 1999) and again (Paris, 1920).</p>",
        "<p>Use the <code>print</code> function.</p>",
        "<p>It cost $5 and then $6.</p>",
        "<svg><text>One little page of words.</text></svg>",
    ] {
        let (shown, heard) = page(html);
        assert_eq!(heard, shown, "{html}");
    }
}

#[test]
fn pictures_that_stand_for_letters_are_read() {
    let picture = "data:image/png;base64,YQ==";
    let (shown, _) = page(&format!(r#"<p><img src="{picture}" alt="O"/>nce upon a time.</p>"#));
    assert_eq!(shown, "Once upon a time.");
    let (shown, _) = page(&format!(r#"<p>The sign <img class="gaiji" src="{picture}" alt="yogh"/> is old.</p>"#));
    assert_eq!(shown, "The sign yogh is old.");
    // Other pictures keep their place, and their descriptions are not read.
    let (book, heard_text) = body(&format!(r#"<p>Look here.</p><figure><img src="{picture}" alt="A dog on a hill"/><figcaption>Figure 1. Rex.</figcaption></figure>"#));
    assert_eq!((book.chapters[0].images.len(), heard_text.as_str()), (1, "Look here. Figure 1. Rex."));
    // A heading drawn as a picture still names its chapter.
    let book = self::book(&[("c1.xhtml", &format!(r#"<h1><img src="{picture}" alt="The Long Road"/></h1><p>Text.</p>"#))]);
    assert_eq!(book.chapters[0].images.len(), 1);
    assert_eq!(heard(&book), ["c1.", "The Long Road", "Text."]);
}

#[test]
fn the_copyright_page_is_passed_over() {
    let rights = "<p>Copyright © 2020 by A. Writer.</p><p>All rights reserved.</p><p>ISBN 978-0-00-000000-0</p>";
    let book = book(&[("Title.xhtml", "<h1>Title</h1>"), ("Edition.xhtml", rights), ("One.xhtml", "<h1>One</h1><p>Text.</p>")]);
    assert!(!book.chapters[1].linear);
    assert_eq!(heard(&book), ["Title", "One", "Text."]);
}
