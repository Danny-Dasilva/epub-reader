//! Inspect parsed narration sequences when comparing reader implementations.
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args().nth(1).ok_or("usage: epub-sequences FILE.epub")?;
    let book = reader_epub::parse_epub(&fs::read(path)?)?;
    let chapters: Vec<_> = book.chapters.iter().map(|chapter| {
        let spoken: Vec<_> = chapter.sentences.iter().enumerate()
            .filter(|(index, _)| reader_epub::speech_cursor::is_spoken_sentence(chapter, *index))
            .map(|(_, sentence)| &sentence.text).collect();
        serde_json::json!({"title": chapter.title, "spoken": spoken})
    }).collect();
    println!("{}", serde_json::to_string_pretty(&chapters)?);
    Ok(())
}
