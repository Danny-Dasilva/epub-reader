//! cargo run --release -p reader-tts --example frontend_coverage PARADEE_DIR BOOK.epub...
//! Runs every sentence of local EPUBs through the shared English frontend and
//! reports what the voices could not read, and which sentences cannot
//! be mapped back to source words for highlighting. Prints no book text unless
//! --samples is given.
use std::{collections::BTreeMap, path::Path, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut flag = |name: &str| { let found = args.iter().any(|a| a == name); args.retain(|a| a != name); found };
    let samples = flag("--samples");
    let mut frontend = reader_tts::Paradee::load_english_frontend(Path::new(&args[0]))?;
    for path in &args[1..] {
        let bytes = std::fs::read(path)?;
        let started = Instant::now();
        let book = match reader_epub::parse_epub(&bytes) { Ok(book) => book, Err(e) => { println!("{path}: {e}"); continue; } };
        let parse_ms = started.elapsed().as_secs_f64() * 1000.;
        let (mut total, mut chapters) = (0usize, 0usize);
        let mut unread: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
        let (mut unmapped, mut generic_unmapped) = (0usize, 0usize);
        let mut slowest = 0f64;
        let started = Instant::now();
        for chapter in &book.chapters {
            chapters += 1;
            for sentence in &chapter.sentences {
                let text = sentence.spoken();
                total += 1;
                if reader_tts::paradee::is_nonverbal(text) { continue; }
                let one = Instant::now();
                if let Err(error) = frontend.phoneme_pieces(text) {
                    let entry = unread.entry(error.to_string()).or_default();
                    entry.0 += 1;
                    if samples && entry.1.len() < 3 { entry.1.push(text.chars().take(160).collect()); }
                }
                slowest = slowest.max(one.elapsed().as_secs_f64() * 1000.);
                if reader_tts::paradee::spoken_words(text).is_err() { unmapped += 1; }
                if reader_tts::transcript::normalize_with_source_ranges(text).is_err() { generic_unmapped += 1; }
            }
        }
        let failed: usize = unread.values().map(|v| v.0).sum();
        println!("{}: {} KiB, parse {parse_ms:.0} ms, {chapters} chapters, {total} sentences, unread {failed}, unmapped {unmapped}, generic-unmapped {generic_unmapped}, frontend {:.0} ms (slowest {slowest:.1})",
            Path::new(path).file_name().unwrap_or_default().to_string_lossy(), bytes.len() / 1024, started.elapsed().as_secs_f64() * 1000.);
        let mut reasons: Vec<_> = unread.into_iter().collect();
        reasons.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
        for (reason, (count, text)) in reasons { println!("  {count:5} {reason}"); for t in text { println!("        {t}"); } }
    }
    Ok(())
}
