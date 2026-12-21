//! Fixed-fixture check of the reader's preferred G2P path and eSpeak fallback.
//! The output describes structural mappings, not acoustic accuracy.
use reader_tts::{espeak::Espeak, g2p_context::ContextG2p,
    leokani::{Leokani, WordMapping, map_words_partial}};
use std::{error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let usage = "usage: context-leokani-check G2P_DIR ESPEAK_LIB ESPEAK_DATA_PARENT MODEL CONFIG";
    let g2p = PathBuf::from(args.next().ok_or(usage)?);
    let library = PathBuf::from(args.next().ok_or(usage)?);
    let data = PathBuf::from(args.next().ok_or(usage)?);
    let model = PathBuf::from(args.next().ok_or(usage)?);
    let config = PathBuf::from(args.next().ok_or(usage)?);
    if args.next().is_some() { return Err("unexpected argument".into()); }
    let mut context = ContextG2p::load(g2p)?;
    let fallback = Espeak::load(library, Some(&data))?;
    let mut tts = Leokani::load(model, config)?;
    for text in ["Hello world.", "The lantern glows.", "A quiet room.",
        "The ship sailed at dawn.", "She can't go.", "The date is 2025.",
        "At 12:45, she left.", "Dr. Miller waited.", "She paid $12.50.",
        "Café lights glow.", "I read it yesterday."] {
        let (path, phonemes, provenance, complete) = match context.phrase_words(text) {
            Ok(piece) => ("context", piece.phonemes, Some(piece.words.into_iter().map(|word| WordMapping {
                source_bytes: word.source, phoneme_bytes: word.phonemes,
            }).collect::<Vec<_>>()), true),
            Err(_) => {
                let piece = fallback.phonemize_with_provenance(text)?;
                ("espeak", piece.phonemes, piece.provenance, piece.provenance_complete)
            }
        };
        let unsupported = tts.has_unsupported_phonemes(&phonemes);
        let audio = tts.synthesize_phonemes(&phonemes, 1.)?;
        if audio.pcm.is_empty() || audio.pcm.iter().any(|sample| !sample.is_finite()) {
            return Err("empty or invalid PCM".into());
        }
        let mut mapped = 0;
        let mut omitted = None;
        if let (Some(tokens), Some(provenance)) = (&audio.token_timings, &provenance) {
            let result = map_words_partial(text, &phonemes, audio.pcm.len(), tokens, provenance)?;
            let mut previous_source: Option<std::ops::Range<usize>> = None;
            let mut sample_end = 0;
            for word in &result.words {
                let source_out_of_order = previous_source.as_ref().is_some_and(|previous|
                    *previous != word.source_bytes && word.source_bytes.start < previous.end);
                if source_out_of_order || word.source_bytes.start >= word.source_bytes.end
                    || word.source_bytes.end > text.len() || !text.is_char_boundary(word.source_bytes.start)
                    || !text.is_char_boundary(word.source_bytes.end) || word.samples.start < sample_end
                    || word.samples.start >= word.samples.end || word.samples.end > audio.pcm.len() {
                    return Err("invalid mapped word interval".into());
                }
                previous_source = Some(word.source_bytes.clone());
                sample_end = word.samples.end;
            }
            mapped = result.words.len();
            omitted = Some(result.omitted_source_ranges);
        }
        println!("fixture={text:?} path={path} samples={} unsupported_phonemes={unsupported} provenance_complete={complete} mapped={mapped} omitted={omitted:?}", audio.pcm.len());
    }
    Ok(())
}
