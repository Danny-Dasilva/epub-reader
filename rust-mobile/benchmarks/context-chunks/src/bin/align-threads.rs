//! Compare CPU thread settings on the same 24 kHz PCM and transcript.
use reader_align::{SpokenWord, Wav2VecAligner};
use reader_tts::transcript::normalize_with_source_ranges;
use serde_json::json;
use std::{error::Error, fs, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 4 { return Err("usage: align-threads ALIGNER VOCAB PCM_F32_LE TEXT".into()); }
    let bytes = fs::read(&args[2])?;
    if bytes.len() % 4 != 0 { return Err("PCM must contain complete little-endian f32 values".into()); }
    let pcm: Vec<_> = bytes.chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    let words: Vec<_> = normalize_with_source_ranges(&args[3])?.into_iter()
        .map(|word| SpokenWord { spoken: word.spoken, source: word.source }).collect();
    if words.is_empty() { return Err("empty transcript".into()); }
    let mut sessions = Vec::new();
    for threads in 1..=4 {
        let started = Instant::now();
        let aligner = Wav2VecAligner::load_with_threads(&args[0], &args[1], threads)?;
        sessions.push((threads, started.elapsed().as_secs_f64() * 1000., aligner));
    }
    let mut rows = Vec::new();
    // Rotate first position across rounds. The first round includes warmup;
    // retain all data instead of silently discarding it.
    for round in 0..4 {
        for step in 0..sessions.len() {
            let idx = (round + step) % sessions.len();
            let (threads, _, aligner) = &mut sessions[idx];
            let started = Instant::now();
            let aligned = aligner.align_24khz(&pcm, &words)?;
            let ms = started.elapsed().as_secs_f64() * 1000.;
            let ranges: Vec<_> = aligned.iter().map(|word| json!({
                "source": [word.source.start, word.source.end],
                "samples": [(word.start_seconds * 24000.).round() as u64,
                            (word.end_seconds * 24000.).round() as u64],
            })).collect();
            rows.push(json!({"round": round, "threads": threads, "elapsed_ms": ms, "ranges": ranges}));
        }
    }
    println!("{}", serde_json::to_string_pretty(&json!({"sample_rate":24000,
        "samples":pcm.len(), "text":args[3], "loads":sessions.iter().map(|(threads, ms, _)|
            json!({"threads":threads, "load_ms":ms})).collect::<Vec<_>>(), "runs":rows}))?);
    Ok(())
}
