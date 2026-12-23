#[path = "../../../apps/android/src/reading_layout.rs"]
mod reading_layout;
#[path = "../../../apps/android/src/sentence_reveal.rs"]
mod sentence_reveal;
#[path = "../../../apps/android/src/reading_follow.rs"]
mod reading_follow;

use reader_epub::{Chapter, ChapterImage, FormattingSpan, Sentence};
use reading_layout::{initial_row_at_start, rows, sentence_rows, target_offset, Row};

#[test]
fn parsed_preformatted_lines_use_separate_android_rows() {
    use std::io::{Cursor, Write};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in [
        ("META-INF/container.xml", r#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#),
        ("book.opf", r#"<package><metadata><title>Verse</title></metadata><manifest><item id="c" href="c.xhtml"/></manifest><spine><itemref idref="c"/></spine></package>"#),
        ("c.xhtml", "<html><body><pre>  First. Again!\n    Next.</pre></body></html>"),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    let book = reader_epub::parse_epub(&zip.finish().unwrap().into_inner()).unwrap();
    let chapter = &book.chapters[0];
    let rows = rows(chapter);
    let visible: Vec<_> = rows.iter().filter_map(|row| match row {
        Row::Text { text, .. } => Some(text.as_str()),
        Row::Image(_) => None,
    }).collect();
    assert_eq!(visible, ["Chapter 1.", "First. Again!", "Next."]);
}

#[test]
fn parsed_images_before_a_new_block_keep_their_order_after_whitespace_trim() {
    use std::io::{Cursor, Write};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in [
        ("META-INF/container.xml", r#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#),
        ("book.opf", r#"<package><metadata><title>Pictures</title></metadata><manifest><item id="c" href="c.xhtml"/></manifest><spine><itemref idref="c"/></spine></package>"#),
        ("c.xhtml", r#"<html><body><pre>Before.    <img src="data:image/png;base64,YQ==" alt="first"/><img src="data:image/png;base64,Yg==" alt="second"/></pre><p><b>After.</b></p></body></html>"#),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    let book = reader_epub::parse_epub(&zip.finish().unwrap().into_inner()).unwrap();
    let chapter = &book.chapters[0];
    let rows = rows(chapter);
    let display: Vec<_> = rows.iter().map(|row| match row {
        Row::Text { text, .. } => text.as_str(),
        Row::Image(image) => image.alt.as_str(),
    }).collect();
    assert_eq!(display, ["Chapter 1.", "Before.", "first", "second", "After."]);
    let after = chapter.sentences.iter().position(|s| s.text == "After.").unwrap();
    let lookup = sentence_rows(chapter, &rows);
    assert_eq!(lookup[after], Some(4));
    let Row::Text { text, formatting, .. } = &rows[4] else { panic!("expected final text row") };
    assert!(formatting.iter().any(|span| span.kind == "bold" && &text[span.range.clone()] == "After."));
}

#[test]
fn tap_ranges_preserve_utf8_sentence_boundaries_and_skip_spacing() {
    let mut c = chapter();
    c.title = "Different".into();
    c.images.clear();
    c.sentences = vec![
        sentence("Cafe\u{301} 👩‍👩‍👧.", Some("paragraph"), true, false),
        sentence("שלום world!", Some("paragraph"), false, true),
    ];
    let rows = rows(&c);
    let ranges = reading_layout::sentence_ranges(&c, &rows);
    let Row::Text { text, .. } = &rows[0] else { panic!("expected text") };
    assert_eq!(&text[ranges[0][0].0.clone()], c.sentences[0].text);
    assert_eq!(&text[ranges[0][1].0.clone()], c.sentences[1].text);
    assert_eq!(ranges[0][0].1, 0);
    assert_eq!(ranges[0][1].1, 1);
    assert_eq!(ranges[0][0].0.end + 1, ranges[0][1].0.start);
    assert!(ranges[0].iter().all(|(r, _)| !r.contains(&(ranges[0][0].0.end))));
}

#[test]
fn tap_ranges_skip_synthetic_heading_and_images() {
    let c = chapter();
    let rows = rows(&c);
    let ranges = reading_layout::sentence_ranges(&c, &rows);
    assert!(ranges[0].is_empty());
    assert!(ranges[1].is_empty());
    assert_eq!(ranges[2], vec![(0.."Café.".len(), 1)]);
    assert_eq!(ranges[3], vec![(0.."Body.".len(), 2)]);
    assert!(ranges[4].is_empty());
}

#[test]
fn sentence_reveal_uses_row_offsets_with_hidden_title_images_and_unicode() {
    let mut chapter = chapter();
    chapter.sentences[2] = sentence("First part.", Some("paragraph"), true, false);
    let mut next = sentence("שלום café 👩‍👩‍👧.", Some("paragraph"), false, true);
    next.formatting.push(FormattingSpan { start_index: 0, end_index: "שלום".len(), kind: "bold".into() });
    chapter.sentences.push(next);
    chapter.images.last_mut().unwrap().sentence_index = chapter.sentences.len();
    let rows = rows(&chapter);
    let row_indices = sentence_rows(&chapter, &rows);
    assert_eq!(row_indices[2], row_indices[3], "two sentences must share a paragraph row");
    for index in 0..chapter.sentences.len() {
        let offset = target_offset(&chapter, index).unwrap();
        let request = sentence_reveal::Request { revision: 1, chapter: 0, sentence: index, offset };
        let row_index = row_indices[index].expect("sentence must have a visible row");
        let Row::Text { text, global_start, .. } = &rows[row_index] else { panic!("expected text") };
        let local = sentence_reveal::local_offset(request, *global_start, text).expect("valid UTF-8 row offset");
        let shown = if index == 0 { &chapter.sentences[1].text } else { &chapter.sentences[index].text };
        assert!(text[local..].starts_with(shown));
    }
    assert!(matches!(rows.first(), Some(Row::Image(_))), "leading image remains the opening row");
}

#[test]
fn explicit_first_sentence_reveal_keeps_leading_image_on_chapter_open() {
    use sentence_reveal::{local_offset, should_reveal, Request, RevealIntent};
    let mut chapter = chapter();
    chapter.title = "Unrelated title".into();
    chapter.sentences = vec![
        sentence("First sentence.", Some("paragraph"), true, false),
        sentence("Later sentence.", Some("paragraph"), false, true),
    ];
    chapter.images.truncate(1);
    chapter.images[0].sentence_index = 0;
    let planned = rows(&chapter);
    assert!(matches!(planned.first(), Some(Row::Image(_))));
    assert_eq!(initial_row_at_start(0, planned.len()), Some(0));
    assert!(!should_reveal(0, RevealIntent::OpenChapter));
    assert!(should_reveal(0, RevealIntent::Explicit));
    let row = sentence_rows(&chapter, &planned)[0].expect("first sentence row");
    assert!(row > 0, "the text follows the leading image");
    let Row::Text { text, global_start, .. } = &planned[row] else { panic!("text row") };
    let request = Request { revision: 1, chapter: 0, sentence: 0,
        offset: target_offset(&chapter, 0).unwrap() };
    let local = local_offset(request, *global_start, text).unwrap();
    assert!(text[local..].starts_with("First sentence."));
    // A tall row can be visible at its bottom while this line is above the
    // viewport. The measured correction reveals the actual first line.
    assert_eq!(reading_follow::reveal_delta(-600., 20., 0., 100.), Some(-600.));
}

fn sentence(text: &str, block: Option<&str>, start: bool, end: bool) -> Sentence {
    Sentence {
        id: String::new(),
        chapter_id: String::new(),
        text: text.into(),
        start_index: 0,
        end_index: 0,
        formatting: vec![],
        block_type: block.map(str::to_owned),
        block_level: None,
        is_block_start: start,
        is_block_end: end, spoken: None,
    }
}

fn chapter() -> Chapter {
    let mut heading = sentence("Café.", Some("heading"), true, true);
    heading.formatting.push(FormattingSpan {
        start_index: 0,
        end_index: 5,
        kind: "italic".into(),
    });
    Chapter {
        id: String::new(),
        href: String::new(),
        title: "Café.".into(),
        content: String::new(),
        plain_text: "Café. Body.".into(),
        sentences: vec![
            sentence("Café.", None, false, false),
            heading,
            sentence("Body.", Some("paragraph"), true, true),
        ],
        linear: true,
        images: vec![
            ChapterImage {
                id: "before".into(),
                src: "before".into(),
                alt: String::new(),
                sentence_index: 0,
            },
            ChapterImage {
                id: "between".into(),
                src: "between".into(),
                alt: String::new(),
                sentence_index: 1,
            },
            ChapterImage {
                id: "after".into(),
                src: "after".into(),
                alt: String::new(),
                sentence_index: 3,
            },
        ],
    }
}

#[test]
fn chapter_title_reuses_only_an_unambiguous_first_heading() {
    let mut chapter = chapter();
    chapter.images.clear();
    let visible = rows(&chapter);
    assert!(reading_layout::merge_chapter_heading(&chapter, &visible));
    assert_eq!(sentence_rows(&chapter, &visible), vec![Some(0), Some(0), Some(1)]);
    assert_eq!(reading_layout::sentence_ranges(&chapter, &visible)[0], vec![(0.."Café.".len(), 1)]);
    assert_eq!(target_offset(&chapter, 0), Some("Café.".len() + 1));

    chapter.images.push(ChapterImage { id: "leading".into(), src: String::new(), alt: String::new(), sentence_index: 1 });
    assert!(!reading_layout::merge_chapter_heading(&chapter, &rows(&chapter)));
    chapter.images.clear();
    chapter.sentences[1].is_block_end = false;
    chapter.sentences[2].is_block_start = false;
    chapter.sentences[2].block_type = Some("heading".into());
    assert!(!reading_layout::merge_chapter_heading(&chapter, &rows(&chapter)));
    chapter.sentences[0].text = "Another title".into();
    assert!(!reading_layout::merge_chapter_heading(&chapter, &rows(&chapter)));
}

#[test]
fn hides_only_confirmed_synthetic_heading_and_keeps_images_offsets_and_formatting() {
    let chapter = chapter();
    let rows = rows(&chapter);
    assert_eq!(rows.len(), 5);
    assert!(matches!(&rows[0], Row::Image(image) if image.id == "before"));
    assert!(matches!(&rows[1], Row::Image(image) if image.id == "between"));
    match &rows[2] {
        Row::Text {
            text,
            global_start,
            formatting,
            kind,
            ..
        } => {
            assert_eq!(text, "Café.");
            assert_eq!(*global_start, "Café. ".len());
            assert_eq!(kind.as_deref(), Some("heading"));
            assert_eq!(formatting[0].range, 0..5);
            assert_eq!(formatting[0].kind, "italic");
        }
        _ => panic!("expected visible real heading"),
    }
    assert!(matches!(&rows[4], Row::Image(image) if image.id == "after"));
    let joined = chapter
        .sentences
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    for row in &rows {
        if let Row::Text {
            text, global_start, ..
        } = row
        {
            assert_eq!(&joined[*global_start..*global_start + text.len()], text);
        }
    }
    assert_eq!(target_offset(&chapter, 0), Some("Café. ".len()));
    assert_eq!(target_offset(&chapter, 1), target_offset(&chapter, 0));
    assert_eq!(target_offset(&chapter, 2), Some("Café. Café. ".len()));
    assert_eq!(target_offset(&chapter, 3), None);
    assert_eq!(initial_row_at_start(0, rows.len()), Some(0)); // leading image
    assert_eq!(initial_row_at_start(1, rows.len()), None); // resume uses heading
    assert_eq!(initial_row_at_start(0, 0), None); // empty chapter
}

#[test]
fn ambiguous_repeated_prose_is_not_hidden() {
    let mut chapter = chapter();
    chapter.sentences[1].block_type = Some("paragraph".into());
    let rows = rows(&chapter);
    assert!(matches!(&rows[1], Row::Text { text, global_start: 0, .. } if text == "Café."));
    assert_eq!(target_offset(&chapter, 0), Some(0));
}

#[test]
fn unordered_images_keep_original_order_at_each_position_and_after_text() {
    let mut chapter = chapter();
    let image = |id: &str, sentence_index| ChapterImage {
        id: id.into(), src: id.into(), alt: String::new(), sentence_index,
    };
    chapter.images = vec![
        image("end-first", 8), image("middle-first", 1), image("start", 0),
        image("middle-second", 1), image("end-second", 3),
    ];
    let visible: Vec<_> = rows(&chapter).into_iter().filter_map(|row| match row {
        Row::Image(image) => Some(image.id.as_str()),
        _ => None,
    }).collect();
    assert_eq!(visible, ["start", "middle-first", "middle-second", "end-first", "end-second"]);
}

#[test]
fn precomputed_sentence_rows_match_original_lookup_with_images_and_empty_text() {
    let mut inputs = vec![chapter()];
    let mut varied = chapter();
    varied.title = "Different title".into();
    varied.sentences = (0..400).map(|i| {
        let text = if i % 17 == 0 { "".to_string() } else { format!("Sentence {i}.") };
        sentence(&text, Some("paragraph"), i % 3 == 0, i % 3 == 2)
    }).collect();
    varied.images = (0..100).map(|i| ChapterImage {
        id: i.to_string(), src: String::new(), alt: String::new(), sentence_index: (i * 137) % 410,
    }).collect();
    inputs.push(varied);
    for chapter in inputs {
        let rows = rows(&chapter);
        let actual = sentence_rows(&chapter, &rows);
        let expected: Vec<_> = (0..chapter.sentences.len()).map(|index| {
            let target = target_offset(&chapter, index).unwrap();
            rows.iter().position(|row| match row {
                Row::Text { text, global_start, .. } =>
                    target >= *global_start && target < *global_start + text.len(),
                Row::Image(_) => false,
            })
        }).collect();
        assert_eq!(actual, expected);
    }
}

#[test]
fn parsed_mixed_direction_epub_shows_one_heading_with_original_offsets() {
    let bytes = include_bytes!(
        "../../../benchmarks/results/android-bidi-clock-joint/mixed-bidi-fixture.epub"
    );
    let book = reader_epub::parse_epub(bytes).unwrap();
    let chapter = &book.chapters[0];
    assert!(reader_epub::speech_cursor::first_title_is_duplicate(
        chapter
    ));
    let rows = rows(chapter);
    let joined = chapter
        .sentences
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let headings: Vec<_> = rows
        .iter()
        .filter_map(|row| match row {
            Row::Text {
                text, global_start, ..
            } => {
                assert_eq!(&joined[*global_start..*global_start + text.len()], text);
                (text == &chapter.title).then_some(text)
            }
            _ => None,
        })
        .collect();
    assert_eq!(headings.len(), 1);
    assert_eq!(target_offset(chapter, 0), target_offset(chapter, 1));
}
