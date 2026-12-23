//! Show what narration leaves out of a book, and how its notes were matched.
//! Pass --spoken to print every spoken sentence instead.
fn main() {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let spoken = args.iter().any(|arg| arg == "--spoken");
    args.retain(|arg| arg != "--spoken");
    let started = std::time::Instant::now();
    let book = match reader_epub::parse_epub(&std::fs::read(args.first().expect("usage: narration [--spoken] BOOK.epub")).unwrap()) {
        Ok(book) => book,
        Err(error) => { println!("cannot open: {error}"); return; }
    };
    let elapsed = started.elapsed();
    let limit: usize = args.get(1).and_then(|limit| limit.parse().ok()).unwrap_or(usize::MAX);
    let (mut markers, mut silent, mut partial) = (0, 0, 0);
    for (index, chapter) in book.chapters.iter().enumerate() {
        if !chapter.linear { println!("chapter {index} skipped: {}", book.place_name(index, 0)); }
        for (at, sentence) in chapter.sentences.iter().enumerate() {
            markers += sentence.formatting.iter().filter(|span| span.kind == reader_epub::notes::MARKER).count();
            if spoken { if !sentence.is_silent() { println!("{index}:{at} {}", sentence.spoken()); } continue; }
            if sentence.is_silent() {
                silent += 1;
                if silent <= limit { println!("{index}:{at} silent  {}", sentence.text.chars().take(110).collect::<String>()); }
            } else if let Some(text) = &sentence.spoken {
                partial += 1;
                if partial <= limit { println!("{index}:{at} partial {}\n     spoken  {text}", sentence.text); }
            }
        }
    }
    let back = book.navigation.notes.iter().filter(|note| note.back).count();
    println!("{} chapters, {} sentences, {markers} markers, {partial} shortened and {silent} silent sentences, {} notes linked, {back} return links, {elapsed:?}",
        book.chapters.len(), book.chapters.iter().map(|chapter| chapter.sentences.len()).sum::<usize>(), book.navigation.notes.len() - back);
    for note in book.navigation.notes.iter().filter(|note| !note.back).take(if spoken { 0 } else { limit }) {
        println!("  {}:{} {:?} -> {:?}..{} {}", note.chapter, note.sentence, &book.chapters[note.chapter].sentences[note.sentence].text[note.start..note.end],
            note.target, note.last, book.note_text(note).chars().take(90).collect::<String>().replace('\n', " / "));
    }
}
