//! Compare averaged window logits with full-utterance CTC. Not an accuracy oracle.
use reader_align::{windowed_experiment, SpokenWord, Wav2VecAligner};
use reader_tts::transcript::normalize_with_source_ranges;
use serde_json::{json, Value};
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 3 { return Err("usage: phonon-window-ensemble CTC_ONNX VOCAB CASE_JSON...".into()); }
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
            let full = windowed_experiment::run_geometry(&mut aligner, &pcm, &words, None, || false)?;
            let mut candidates = Vec::new();
            for context in [100, 200, 450] {
                let start = Instant::now();
                let output = windowed_experiment::run_geometry(&mut aligner, &pcm, &words, Some((300, context)), || false)?;
                if output.frames != full.frames || output.vocab != full.vocab { return Err("emission shape mismatch".into()); }
                candidates.push((context, start.elapsed().as_secs_f64() * 1000., output));
            }
            let mut variants = Vec::new();
            for (label, left, right) in [("2s", 0, 0), ("4s", 1, 1), ("9s", 2, 2), ("2s+4s", 0, 1), ("2s+9s", 0, 2)] {
                let a = &candidates[left].2;
                let b = &candidates[right].2;
                let start = Instant::now();
                let combined: Vec<_> = a.scores.iter().zip(&b.scores).map(|(x,y)| (x+y)*0.5).collect();
                let aligned = windowed_experiment::align_emissions(&aligner, pcm.len(), &words, &combined, a.frames, a.vocab)?;
                let decode_ms = start.elapsed().as_secs_f64() * 1000.;
                let diffs: Vec<_> = full.words.iter().zip(&aligned).flat_map(|(f, w)| [((w.start_seconds-f.start_seconds)*1000.).abs(), ((w.end_seconds-f.end_seconds)*1000.).abs()]).collect();
                let detail: Vec<_> = words.iter().zip(&full.words).zip(&aligned).map(|((source, f), c)| json!({"word":source.spoken,"full_start":f.start_seconds,"full_end":f.end_seconds,"candidate_start":c.start_seconds,"candidate_end":c.end_seconds})).collect();
                variants.push(json!({"variant":label,"decode_ms":decode_ms,"inference_ms":candidates[left].1 + if left==right {0.} else {candidates[right].1},"boundaries":diffs.len(),"mean_abs_ms":diffs.iter().sum::<f64>()/diffs.len() as f64,"max_abs_ms":diffs.iter().copied().fold(0_f64,f64::max),"above_80_ms":diffs.iter().filter(|v| **v > 80.000001).count(),"words":detail}));
            }
            results.push(json!({"source":source,"text":text,"pcm_path":path,"samples":pcm.len(),"variants":variants}));
        }
    }
    println!("{}", json!({"sample_rate":24000,"comparison":"full CTC, not human labels","method":"unweighted arithmetic mean of raw logits","cases":results}));
    Ok(())
}
