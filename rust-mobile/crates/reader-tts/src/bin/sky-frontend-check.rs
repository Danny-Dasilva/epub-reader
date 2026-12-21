//! Fixed-text validation of the shared Sky eSpeak path; no audio is played.
use reader_tts::espeak::Espeak;
use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let library = PathBuf::from(args.next().ok_or("usage: sky-frontend-check ESPEAK_LIBRARY DATA_PARENT")?);
    let data = PathBuf::from(args.next().ok_or("missing eSpeak data")?);
    if args.next().is_some() { return Err("unexpected argument".into()); }
    let frontend = Espeak::load(library, Some(&data))?;
    for (text, expected) in [
        ("The bright lighthouse shines.", "ðə bɹˈaɪt lˈaɪthaʊs ʃˈaɪnz."),
        ("Hello, world!", "həlˈoʊ, wˈɜːld!"),
        ("Dr. Smith paid $12.50, then left!", "dˈɑːktɚ. smˈɪθ pˈeɪd dˈɑːlɚ twˈɛlv pɔɪnt fˈaɪv zˈiəɹoʊ, ðˈɛn lˈɛft!"),
    ] {
        let actual = frontend.phonemize_sky(text)?;
        if actual != expected { return Err(format!("frontend mismatch for {text:?}: {actual:?}").into()); }
        println!("matched {text:?}: {actual:?}");
    }
    let text = "She measured 12.50 meters.";
    let words = reader_tts::sky_transcript::candidate_words(text, |part| frontend.phonemize_sky(part))?;
    let decimal: Vec<_> = words.iter().filter(|word| &text[word.source.clone()] == "12.50")
        .map(|word| word.spoken.as_str()).collect();
    if decimal != ["twelve", "point", "five", "zero"] {
        return Err(format!("unexpected decimal transcript: {decimal:?}").into());
    }
    println!("matched decimal transcript and original source range: {decimal:?}");
    let text = "Hello, world!";
    let expected_sky = frontend.phonemize_sky(text)?;
    let expected_existing = frontend.phonemize(text)?;
    std::thread::scope(|scope| -> Result<(), Box<dyn Error>> {
        let mut workers = Vec::new();
        for _ in 0..4 {
            let frontend = &frontend;
            let sky = &expected_sky;
            let existing = &expected_existing;
            workers.push(scope.spawn(move || {
                for _ in 0..6 {
                    if frontend.phonemize_sky(text).ok().as_ref() != Some(sky)
                        || frontend.phonemize(text).ok().as_ref() != Some(existing) { return false; }
                }
                true
            }));
        }
        if workers.into_iter().any(|worker| !matches!(worker.join(), Ok(true))) {
            return Err("concurrent frontend conversion changed output".into());
        }
        Ok(())
    })?;
    println!("matched concurrent Sky and existing frontend conversions");
    Ok(())
}
