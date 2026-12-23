//! Print what the narrator says for each line of standard input, and its
//! phonemes when given the folder of the English pronunciation frontend.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut frontend = std::env::args().nth(1).map(|dir| reader_tts::Paradee::load_english_frontend(dir.as_ref())).transpose()?;
    for line in std::io::stdin().lines() {
        let line = line?;
        match reader_tts::paradee::spoken_words(&line) {
            Ok(words) => println!("{line}\n    {}", words.iter().map(|word| word.spoken.as_str()).collect::<Vec<_>>().join(" ")),
            Err(error) => println!("{line}\n    ERROR {error}"),
        }
        if let Some(frontend) = &mut frontend {
            println!("    {}", frontend.phoneme_pieces(&line)?.iter().map(|piece| piece.phonemes.as_str()).collect::<Vec<_>>().join(" "));
        }
    }
    Ok(())
}
