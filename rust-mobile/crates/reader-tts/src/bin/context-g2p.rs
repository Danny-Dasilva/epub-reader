use reader_tts::g2p_context::ContextG2p;
use serde_json::json;
use std::error::Error;
fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .ok_or("usage: context-g2p MODEL_DIR 'normalized alphabetic clause'")?;
    let text = args.next().ok_or("missing clause")?;
    let mut engine = ContextG2p::load(path)?;
    let piece = engine.piece_words(&text)?;
    let words: Vec<_> = piece.words.iter().map(|w| json!({"source":&text[w.source.clone()],"phonemes":&piece.phonemes[w.phonemes.clone()],"join":w.joined_to_next,"source_range":[w.source.start,w.source.end],"phoneme_range":[w.phonemes.start,w.phonemes.end]})).collect();
    println!(
        "{}",
        json!({"text":text,"phonemes":piece.phonemes,"words":words})
    );
    Ok(())
}
