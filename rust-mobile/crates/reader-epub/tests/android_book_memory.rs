#[path = "../../../apps/android/src/book_memory.rs"]
mod book_memory;

#[test]
fn releasing_markup_keeps_structured_content_and_images() {
    let mut book = reader_epub::parse_epub(include_bytes!("../../../../e2e/fixtures/sample.epub")).unwrap();
    let before: Vec<_> = book.chapters.iter().map(|chapter| (
        chapter.plain_text.clone(),
        chapter.sentences.iter().map(|sentence| (sentence.text.clone(), sentence.start_index, sentence.end_index)).collect::<Vec<_>>(),
        serde_json::to_value(&chapter.sentences).unwrap(),
        chapter.images.iter().map(|image| (image.src.clone(), image.sentence_index)).collect::<Vec<_>>(),
    )).collect();
    assert!(book.chapters.iter().any(|chapter| !chapter.content.is_empty()));
    book_memory::release_chapter_markup(&mut book);
    for (chapter, (plain, sentences, structured, images)) in book.chapters.iter().zip(before) {
        assert!(chapter.content.is_empty());
        assert_eq!(chapter.plain_text, plain);
        assert_eq!(chapter.sentences.iter().map(|sentence| (sentence.text.clone(), sentence.start_index, sentence.end_index)).collect::<Vec<_>>(), sentences);
        assert_eq!(serde_json::to_value(&chapter.sentences).unwrap(), structured);
        assert_eq!(chapter.images.iter().map(|image| (image.src.clone(), image.sentence_index)).collect::<Vec<_>>(), images);
    }
}
