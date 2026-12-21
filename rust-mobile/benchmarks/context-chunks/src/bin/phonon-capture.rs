//! Capture one Phonon waveform and the exact input PCM's CTC predictions.
use reader_align::{SpokenWord, Wav2VecAligner};
use reader_tts::{Phonon, transcript::normalize_with_source_ranges};
use serde_json::json;
use std::error::Error;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 5 {
        return Err("usage: phonon-capture MODEL_DIR ALIGNER_ONNX VOCAB_JSON TEXT OUTPUT.wav".into());
    }
    let [model, aligner_model, vocab, text, output] = &args[..] else { unreachable!() };
    if text.trim().is_empty() { return Err("text must not be empty".into()); }
    let phonon = Phonon::load(model)?;
    if phonon.sample_rate() != 24_000 { return Err("aligner requires 24 kHz".into()); }
    let mut pcm = Vec::new();
    phonon.stream(text, |chunk| { pcm.extend_from_slice(chunk); true })?;
    if pcm.is_empty() { return Err("synthesis produced no audio".into()); }
    ptts::wav::write_wav_file(output, &pcm, phonon.sample_rate())?;
    let normalized = normalize_with_source_ranges(text);
    let aligned = normalized.and_then(|words| {
        let words: Vec<_> = words.into_iter().map(|word| SpokenWord {
            spoken: word.spoken, source: word.source,
        }).collect();
        if words.is_empty() { return Err("no supported spoken words".into()); }
        let mut aligner = Wav2VecAligner::load(aligner_model, vocab).map_err(|e| e.to_string())?;
        aligner.align_24khz(&pcm, &words).map_err(|e| e.to_string())
    });
    let (words, alignment_error) = match aligned {
        Ok(words) => (words.into_iter().map(|word| {
            let start = (word.start_seconds * 24_000.).round() as usize;
            let end = (word.end_seconds * 24_000.).round() as usize;
            json!({"text": &text[word.source.clone()], "source": [word.source.start, word.source.end],
                "samples": [start, end], "mean_token_probability": word.mean_token_probability})
        }).collect::<Vec<_>>(), None),
        Err(error) => (Vec::new(), Some(error)),
    };
    println!("{}", serde_json::to_string(&json!({"sample_rate": 24_000, "frames": pcm.len(),
        "runs": [{"words": words, "alignment_error": alignment_error}]}))?);
    Ok(())
}
