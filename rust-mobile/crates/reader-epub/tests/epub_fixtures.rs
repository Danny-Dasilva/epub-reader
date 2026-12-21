use reader_epub::parse_epub;

#[test]
fn parses_epub2_ncx_and_epub3_nav_with_nested_entries_and_short_image_chapters() {
    for bytes in [
        include_bytes!("fixtures/epub2-nested.epub").as_slice(),
        include_bytes!("fixtures/epub3-nested.epub").as_slice(),
    ] {
        let book = parse_epub(bytes).unwrap();
        let serialized = serde_json::to_string(&book).unwrap();
        let book: reader_epub::Book = serde_json::from_str(&serialized).unwrap();
        assert_eq!(book.chapters.len(), 2);
        assert_eq!(book.toc.len(), 2);
        assert_eq!(book.toc[0].label, "Part one");
        assert_eq!(book.toc[0].subitems[0].label, "Nested chapter");
        assert_eq!(book.chapters[0].images.len(), 1);
        assert_eq!(book.chapters[1].images.len(), 1);
        assert!(book.chapters[1].sentences.is_empty());
        let chapter = &book.chapters[0];
        let sentence = chapter
            .sentences
            .iter()
            .find(|s| s.text.contains("café"))
            .unwrap();
        let italic = sentence
            .formatting
            .iter()
            .find(|f| f.kind == "italic")
            .unwrap();
        assert_eq!(&sentence.text[italic.start_index..italic.end_index], "café");
    }
}
