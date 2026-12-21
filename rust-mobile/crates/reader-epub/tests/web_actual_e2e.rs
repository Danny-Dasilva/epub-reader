#[test]
#[ignore = "requires backup produced by tools/test-real-web-import.mjs"]
fn converts_real_web_parser_output() {
    let file = std::env::var("NARRATOR_EXPORT_TEST").unwrap();
    let payload: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let books = payload["books"].as_array().unwrap();
    assert_eq!(books.len(), 1);
    let original = &books[0];
    let book = reader_epub::import_web_book_json(&original.to_string()).unwrap();
    assert_eq!(book.id, original["id"]);
    assert_eq!(
        book.chapters.len(),
        original["chapters"].as_array().unwrap().len()
    );
    assert!(book.chapters.iter().any(|c| !c.images.is_empty()));
    for (ch, old) in book
        .chapters
        .iter()
        .zip(original["chapters"].as_array().unwrap())
    {
        assert_eq!(
            ch.sentences.len(),
            old["sentences"].as_array().unwrap().len()
        );
        let spoken = format!("{}.\n\n{}", ch.title, ch.plain_text);
        for (sentence, old_sentence) in ch
            .sentences
            .iter()
            .zip(old["sentences"].as_array().unwrap())
        {
            assert_eq!(sentence.id, old_sentence["id"]);
            assert_eq!(
                &spoken[sentence.start_index..sentence.end_index],
                sentence.text
            );
        }
    }
}
