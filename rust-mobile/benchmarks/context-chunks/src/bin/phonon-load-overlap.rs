//! Host experiment: overlap CTC session loading with the unmodified first
//! Phonon synthesis. Does not submit audio or change the production pipeline.
use reader_align::{SpokenWord, Wav2VecAligner};
use reader_tts::{Phonon, transcript::normalize_with_source_ranges};
use serde_json::json;
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 5 || !["serial", "overlap"].contains(&args[0].as_str()) {
        return Err("usage: phonon-load-overlap serial|overlap PHONON_DIR CTC_MODEL VOCAB TEXT".into());
    }
    let text = &args[4];
    let words: Vec<_> = normalize_with_source_ranges(text)?.into_iter()
        .map(|word| SpokenWord { spoken: word.spoken, source: word.source }).collect();
    if words.is_empty() { return Err("empty normalized transcript".into()); }
    let started = Instant::now();
    let now_ms = || started.elapsed().as_secs_f64() * 1000.;
    let mut load_thread = None;
    if args[0] == "overlap" {
        let (model, vocab) = (args[2].clone(), args[3].clone());
        load_thread = Some(std::thread::spawn(move || {
            let start = Instant::now();
            let value = Wav2VecAligner::load(model, vocab).map_err(|e| e.to_string());
            (start.elapsed().as_secs_f64() * 1000., value)
        }));
    }
    let phonon = Phonon::load(&args[1])?;
    if phonon.sample_rate() != 24_000 { return Err("expected 24 kHz".into()); }
    let voice_ready_ms = now_ms();
    let mut aligner;
    let mut aligner_load_ms;
    if args[0] == "serial" {
        let load = Instant::now();
        aligner = Some(Wav2VecAligner::load(&args[2], &args[3])?);
        aligner_load_ms = load.elapsed().as_secs_f64() * 1000.;
    } else {
        aligner = None;
        aligner_load_ms = 0.;
    }
    let synth_start_ms = now_ms();
    let mut first_ms = None;
    let mut pcm = Vec::new();
    phonon.stream(text, |chunk| {
        if !chunk.is_empty() && first_ms.is_none() { first_ms = Some(now_ms()); }
        pcm.extend_from_slice(chunk);
        true
    })?;
    let synth_done_ms = now_ms();
    if pcm.is_empty() { return Err("no audio generated".into()); }
    if let Some(worker) = load_thread {
        let (ms, loaded) = worker.join().map_err(|_| "aligner load thread panicked")?;
        aligner_load_ms = ms;
        aligner = Some(loaded.map_err(|e| format!("aligner load: {e}"))?);
    }
    let align_start_ms = now_ms();
    let spans = aligner.as_mut().ok_or("aligner unavailable")?.align_24khz(&pcm, &words)?;
    let ready_ms = now_ms();
    let mut pcm_bytes = Vec::with_capacity(pcm.len() * 4);
    for sample in &pcm { pcm_bytes.extend_from_slice(&sample.to_le_bytes()); }
    let out = std::env::var("PHONON_OVERLAP_PCM_PATH").ok();
    if let Some(path) = &out { std::fs::write(path, &pcm_bytes)?; }
    println!("{}", serde_json::to_string_pretty(&json!({
        "mode": args[0], "text": text, "sample_rate": 24000, "frames": pcm.len(),
        "voice_ready_ms":voice_ready_ms,"aligner_load_ms":aligner_load_ms,
        "synth_start_ms":synth_start_ms,"first_pcm_ms":first_ms,"synth_done_ms":synth_done_ms,
        "align_start_ms":align_start_ms,"aligned_ready_ms":ready_ms,
        "ranges":spans.iter().map(|w| json!({"source":[w.source.start,w.source.end],
            "samples":[(w.start_seconds*24000.).round() as u64,(w.end_seconds*24000.).round() as u64]})).collect::<Vec<_>>(),
        "pcm_file":out,
        "limitations":"session load timing only; no AudioTrack or acoustic ground truth"
    }))?);
    Ok(())
}
