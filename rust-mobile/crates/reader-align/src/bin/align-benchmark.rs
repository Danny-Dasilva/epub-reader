//! Diagnostic utility: raw mono little-endian f32 at 24 kHz and literal spoken
//! English text. The model and vocabulary are explicit offline inputs.
use reader_align::{SpokenWord, Wav2VecAligner};
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 5 {
        return Err("usage: align-benchmark MODEL VOCAB PCM_F32LE TEXT".into());
    }
    let data = std::fs::read(&args[3])?;
    if data.len() % 4 != 0 {
        return Err("PCM file length must be divisible by four".into());
    }
    let samples: Vec<f32> = data
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let text = &args[4];
    let words: Vec<_> = text
        .split_whitespace()
        .scan(0usize, |offset, word| {
            let start = *offset + text[*offset..].find(word)?;
            *offset = start + word.len();
            Some(SpokenWord {
                spoken: word.into(),
                source: start..*offset,
            })
        })
        .collect();
    let now = Instant::now();
    let mut aligner = Wav2VecAligner::load(&args[1], &args[2])?;
    let load_ms = now.elapsed().as_secs_f64() * 1000.;
    let now = Instant::now();
    let alignment = aligner.align_24khz(&samples, &words)?;
    let align_ms = now.elapsed().as_secs_f64() * 1000.;
    let result: Vec<_> = alignment.iter().map(|w| serde_json::json!({
        "source": [w.source.start, w.source.end], "text": &text[w.source.clone()],
        "start": w.start_seconds, "end": w.end_seconds, "mean_token_probability": w.mean_token_probability,
    })).collect();
    println!(
        "{}",
        serde_json::json!({ "load_ms":load_ms, "align_ms":align_ms,
        "audio_seconds":samples.len() as f64/24_000., "words":result })
    );
    Ok(())
}
