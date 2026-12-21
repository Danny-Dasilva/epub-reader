//! Offline CTC geometry comparison on retained PCM. Full CTC is not ground truth.
use reader_align::{SpokenWord, Wav2VecAligner, windowed_experiment};
use reader_tts::transcript::normalize_with_source_ranges;
use serde_json::{json, Value};
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 { return Err("usage: phonon-window-geometry CTC_ONNX VOCAB CASE_JSON...".into()); }
    let mut aligner = Wav2VecAligner::load(&args[0], &args[1])?;
    let mut results = Vec::new();
    for source in &args[2..] {
        let data: Value = serde_json::from_slice(&std::fs::read(source)?)?;
        for case in data["cases"].as_array().ok_or("missing cases")? {
            let text = case["text"].as_str().ok_or("missing text")?;
            let path = case["pcm_path"].as_str().ok_or("missing PCM")?;
            let bytes = std::fs::read(path)?;
            if bytes.len() % 4 != 0 { return Err("invalid PCM".into()); }
            let pcm: Vec<_> = bytes.chunks_exact(4).map(|x| f32::from_le_bytes(x.try_into().unwrap())).collect();
            let words: Vec<_> = normalize_with_source_ranges(text)?.into_iter().map(|w| SpokenWord { spoken: w.spoken, source: w.source }).collect();
            let timer = Instant::now();
            let full = windowed_experiment::run_geometry(&mut aligner, &pcm, &words, None, || false)?;
            let full_ms = timer.elapsed().as_secs_f64() * 1000.;
            let mut variants = Vec::new();
            for context in [100, 200, 300, 450, 600] {
                let start = Instant::now();
                let candidate = windowed_experiment::run_geometry(&mut aligner, &pcm, &words, Some((300, context)), || false)?;
                let elapsed_ms = start.elapsed().as_secs_f64() * 1000.;
                let diffs: Vec<_> = full.words.iter().zip(&candidate.words).flat_map(|(f, w)| [((w.start_seconds-f.start_seconds)*1000.).abs(), ((w.end_seconds-f.end_seconds)*1000.).abs()]).collect();
                let word_data: Vec<_> = words.iter().zip(&full.words).zip(&candidate.words).map(|((source, a), b)| json!({"word":source.spoken,"full_start":a.start_seconds,"full_end":a.end_seconds,"window_start":b.start_seconds,"window_end":b.end_seconds})).collect();
                // Avoid classifying floating-point representation of exactly
                // four 20 ms frames as strictly greater than 80 ms.
                variants.push(json!({"hop_frames":300,"context_frames":context,"elapsed_ms":elapsed_ms,"mean_abs_ms":diffs.iter().sum::<f64>() / diffs.len() as f64,"max_abs_ms":diffs.iter().copied().fold(0_f64,f64::max),"above_80_ms":diffs.iter().filter(|v| **v > 80.000001).count(),"boundaries":diffs.len(),"words":word_data}));
            }
            results.push(json!({"source":source,"text":text,"pcm_path":path,"samples":pcm.len(),"full_ms":full_ms,"variants":variants}));
        }
    }
    println!("{}", json!({"sample_rate":24000,"comparison":"full CTC, not human labels","cases":results}));
    Ok(())
}
