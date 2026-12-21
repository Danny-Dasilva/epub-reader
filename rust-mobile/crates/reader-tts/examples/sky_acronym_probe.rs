//! Inspect frontend readings before admitting a transcript expansion.
use reader_tts::espeak::Espeak;
use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let library = PathBuf::from(args.next().ok_or("expected eSpeak library")?);
    let data = PathBuf::from(args.next().ok_or("expected eSpeak data directory")?);
    let frontend = Espeak::load(library, Some(&data))?;
    for text in ["JPEG", "jay peg", "jay", "peg", "The JPEG arrived.", "JPEG image.", "FBI", "NASA"] {
        println!("{text:?}: {:?}", frontend.phonemize_sky(text)?);
    }
    Ok(())
}
