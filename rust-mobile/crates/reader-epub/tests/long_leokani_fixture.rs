use reader_epub::{parse_epub, speech_cursor::SpeechCursor};

#[test]
fn fixture_narrates_one_long_sentence_before_regular_paragraphs() {
    let book = parse_epub(include_bytes!("../../../benchmarks/fixtures/leokani-long-phrase.epub")).unwrap();
    let mut spoken = SpeechCursor::new(&book, 0, 0);
    assert_eq!(spoken.next().unwrap().text, "Chapter 1.");
    let long = spoken.next().unwrap();
    assert_eq!(long.text.split_whitespace().count(), 99, "{}", long.text);
    assert!(long.text.ends_with('.'));
    assert!(long.text.len() <= 200);
}
