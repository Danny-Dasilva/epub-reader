//! Fixed-fixture integration check; does not establish acoustic accuracy.
use reader_tts::{espeak::Espeak, leokani::{Leokani, map_words_partial}};
use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let usage = "usage: espeak-leokani-check ESPEAK_LIB ESPEAK_DATA_PARENT MODEL CONFIG";
    let library = PathBuf::from(args.next().ok_or(usage)?);
    let data = PathBuf::from(args.next().ok_or(usage)?);
    let model = PathBuf::from(args.next().ok_or(usage)?);
    let config = PathBuf::from(args.next().ok_or(usage)?);
    if args.next().is_some() { return Err("unexpected argument".into()); }
    let frontend = Espeak::load(library, Some(&data))?;
    let mut tts = Leokani::load(model, config)?;
    for text in ["Hello world.", "The lantern glows.", "A quiet room."] {
        let input = frontend.phonemize_with_provenance(text)?;
        let unsupported = tts.has_unsupported_phonemes(&input.phonemes);
        let audio = tts.synthesize_phonemes(&input.phonemes, 1.)?;
        if audio.pcm.is_empty() || audio.pcm.iter().any(|sample| !sample.is_finite()) {
            return Err("empty or invalid PCM".into());
        }
        let mut mapped = 0;
        let mut omitted = None;
        if let (Some(tokens), Some(provenance)) = (&audio.token_timings, &input.provenance) {
            let result = map_words_partial(text, &input.phonemes, audio.pcm.len(), tokens, provenance)?;
            let mut source_end = 0;
            let mut sample_end = 0;
            for word in &result.words {
                if word.source_bytes.start < source_end || word.source_bytes.start >= word.source_bytes.end
                    || word.source_bytes.end > text.len() || !text.is_char_boundary(word.source_bytes.start)
                    || !text.is_char_boundary(word.source_bytes.end) || word.samples.start < sample_end
                    || word.samples.start >= word.samples.end || word.samples.end > audio.pcm.len() {
                    return Err("invalid mapped word interval".into());
                }
                source_end = word.source_bytes.end;
                sample_end = word.samples.end;
            }
            mapped = result.words.len();
            omitted = Some(result.omitted_source_ranges);
        }
        println!("fixture={text:?} samples={} unsupported_phonemes={unsupported} provenance_complete={} mapped={mapped} omitted={omitted:?}",
            audio.pcm.len(), input.provenance_complete);
    }
    Ok(())
}
