//! Offline 40-second CTC comparison; neither output is human ground truth.
//! Run under an explicit OS process memory limit; never use for playback.
use reader_align::{windowed_experiment, SpokenWord, Wav2VecAligner};
use reader_tts::transcript::normalize_with_source_ranges;
use serde_json::{json, Value};
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 3 { return Err("usage: phonon-long-full-compare CTC_ONNX VOCAB CASE_JSON".into()); }
    let input: Value = serde_json::from_slice(&std::fs::read(&args[2])?)?;
    let case = input["cases"].as_array().and_then(|x| x.first()).ok_or("missing case")?;
    let text = case["text"].as_str().ok_or("missing text")?;
    let path = case["pcm_path"].as_str().ok_or("missing PCM path")?;
    let len = std::fs::metadata(path)?.len();
    if len % 4 != 0 || len > 24_000 * 40 * 4 { return Err("invalid or over-limit PCM".into()); }
    let bytes = std::fs::read(path)?;
    let pcm: Vec<_> = bytes.chunks_exact(4).map(|x| f32::from_le_bytes(x.try_into().unwrap())).collect();
    let words: Vec<_> = normalize_with_source_ranges(text)?.into_iter()
        .map(|w| SpokenWord { spoken: w.spoken, source: w.source }).collect();
    let mut aligner = Wav2VecAligner::load(&args[0], &args[1])?;
    let started = Instant::now();
    let full = windowed_experiment::run_full_up_to_40_seconds(&mut aligner, &pcm, &words, || false)?;
    let full_ms = started.elapsed().as_secs_f64() * 1000.;
    let started = Instant::now();
    let windowed = windowed_experiment::run(&mut aligner, &pcm, &words, true, || false)?;
    let windowed_ms = started.elapsed().as_secs_f64() * 1000.;
    if full.frames != windowed.frames || full.vocab != windowed.vocab || full.words.len() != words.len() || windowed.words.len() != words.len() {
        return Err("alignment shape mismatch".into());
    }
    let mut diff = Vec::with_capacity(words.len() * 2);
    let detailed: Vec<_> = words.iter().zip(&full.words).zip(&windowed.words).map(|((source, a), b)| {
        let begin = (b.start_seconds - a.start_seconds) * 1000.;
        let end = (b.end_seconds - a.end_seconds) * 1000.;
        diff.extend([begin.abs(), end.abs()]);
        json!({"word":source.spoken,"source":[source.source.start, source.source.end],"full":[a.start_seconds,a.end_seconds],"windowed":[b.start_seconds,b.end_seconds],"delta_ms":[begin,end]})
    }).collect();
    let maximum = diff.iter().copied().fold(0_f64, f64::max);
    println!("{}", json!({"text":text,"pcm_path":path,"samples":pcm.len(),"frames":full.frames,"vocab":full.vocab,"full_ms":full_ms,"windowed_ms":windowed_ms,"mean_abs_ms":diff.iter().sum::<f64>()/diff.len() as f64,"max_abs_ms":maximum,"above_80_ms":diff.iter().filter(|x| **x > 80.000001).count(),"boundaries":diff.len(),"words":detailed}));
    Ok(())
}
