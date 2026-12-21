//! Inspect exact eSpeak pronunciations and conservative provenance on host.
use reader_tts::espeak::Espeak;
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let library = args.next().ok_or("usage: espeak_mapping_probe LIB TEXT...")?;
    let espeak = Espeak::load(library, None)?;
    for text in args {
        let result = espeak.phonemize_with_provenance(&text)?;
        let words = result.provenance.as_ref().map(|words| words.iter().map(|w| serde_json::json!({
            "source": &text[w.source_bytes.clone()], "source_range": [w.source_bytes.start,w.source_bytes.end],
            "phonemes": &result.phonemes[w.phoneme_bytes.clone()],
        })).collect::<Vec<_>>());
        println!("{}", serde_json::json!({"text":text,"phonemes":result.phonemes,"complete":result.provenance_complete,"words":words}));
    }
    Ok(())
}
