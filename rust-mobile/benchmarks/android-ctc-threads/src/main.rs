//! Independent-process fixed-PCM CTC thread study, not application playback.
use reader_align::{SpokenWord, Wav2VecAligner};
use serde_json::json;
use std::{error::Error, fs, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 4 { return Err("usage: android-ctc-thread-study MODEL VOCAB PCM_F32_LE THREADS".into()); }
    let bytes = fs::read(&args[2])?;
    if bytes.len() % 4 != 0 { return Err("partial f32 sample".into()); }
    let pcm: Vec<_> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0],b[1],b[2],b[3]])).collect();
    let words = [("the",0..3), ("lighthouse",4..14), ("shines",15..21), ("brightly",22..30)]
        .into_iter().map(|(spoken, source)| SpokenWord { spoken: spoken.into(), source }).collect::<Vec<_>>();
    let threads: usize = args[3].parse()?;
    let start = Instant::now();
    let mut aligner = Wav2VecAligner::load_with_threads(&args[0], &args[1], threads)?;
    let load_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut runs = Vec::new();
    for _ in 0..3 {
        let start = Instant::now();
        let words = aligner.align_24khz(&pcm, &words)?;
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.;
        let ranges: Vec<_> = words.iter().map(|w| json!({"source":[w.source.start,w.source.end],"samples": [(w.start_seconds*24000.).round() as u64, (w.end_seconds*24000.).round() as u64]})).collect();
        runs.push(json!({"elapsed_ms": elapsed_ms, "ranges": ranges}));
    }
    println!("{}", serde_json::to_string_pretty(&json!({"threads":threads,"load_ms":load_ms,"pcm_samples":pcm.len(),"runs":runs}))?);
    Ok(())
}
