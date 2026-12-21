//! Native reference for browser model-duration interval comparisons.
use reader_tts::{espeak::Espeak, leokani::{Leokani, map_words_partial}};
use serde_json::json;
use std::{error::Error, fs, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 6 { return Err("usage: MODEL_DIR ESPEAK_LIB ESPEAK_DATA INPUT_JSON OUTPUT_JSON".into()); }
    let input: Vec<String> = serde_json::from_slice(&fs::read(&args[4])?)?;
    let espeak = Espeak::load(&args[2], Some(Path::new(&args[3])))?;
    let mut model = Leokani::load(Path::new(&args[1]).join("leokani-aligned.onnx"), Path::new(&args[1]).join("config.json"))?;
    let mut rows = Vec::new();
    for text in input {
        let frontend = espeak.phonemize_with_provenance(&text)?;
        let audio = model.synthesize_phonemes(&frontend.phonemes, 1.)?;
        let (ranges, omitted) = match (&frontend.provenance, &audio.token_timings) {
            (Some(words), Some(tokens)) => {
                let timed = map_words_partial(&text, &frontend.phonemes, audio.pcm.len(), tokens, words)?;
                (Some(timed.words.into_iter().map(|word| json!({"sourceStart":word.source_bytes.start,"sourceEnd":word.source_bytes.end,"startFrame":word.samples.start,"endFrame":word.samples.end})).collect::<Vec<_>>()), timed.omitted_source_ranges)
            }
            _ => (None, 0),
        };
        rows.push(json!({"text":text,"phonemes":frontend.phonemes,"complete":frontend.provenance_complete,"samples":audio.pcm.len(),"ranges":ranges,"omitted":omitted}));
    }
    fs::write(&args[5], serde_json::to_vec_pretty(&rows)?)?;
    Ok(())
}
