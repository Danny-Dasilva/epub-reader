use reader_tts::Phonon;
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let model = args
        .next()
        .ok_or("usage: phonon-benchmark MODEL_DIR TEXT [OUTPUT.wav]")?;
    let text = args
        .next()
        .ok_or("usage: phonon-benchmark MODEL_DIR TEXT [OUTPUT.wav]")?;
    let wav_path = args.next();
    let repeats = std::env::var("BENCH_REPEATS")
        .unwrap_or_else(|_| "1".into())
        .parse::<usize>()?;
    if repeats == 0 {
        return Err("BENCH_REPEATS must be positive".into());
    }
    let started = Instant::now();
    let phonon = Phonon::load(model)?;
    let load_ms = started.elapsed().as_secs_f64() * 1000.;
    let mut runs = Vec::with_capacity(repeats);
    for run in 0..repeats {
        let started = Instant::now();
        let mut first_ms = None;
        let mut pcm = Vec::new();
        phonon.stream(&text, |chunk| {
            if first_ms.is_none() && !chunk.is_empty() {
                first_ms = Some(started.elapsed().as_secs_f64() * 1000.);
            }
            pcm.extend_from_slice(chunk);
            true
        })?;
        let synth_ms = started.elapsed().as_secs_f64() * 1000.;
        if pcm.is_empty() || pcm.iter().any(|sample| !sample.is_finite()) {
            return Err("synthesis produced empty or non-finite audio".into());
        }
        if run == 0
            && let Some(path) = &wav_path
        {
            ptts::wav::write_wav_file(path, &pcm, phonon.sample_rate())?;
        }
        runs.push(serde_json::json!({"first_audio_ms":first_ms,"synthesis_ms":synth_ms,
            "audio_seconds":pcm.len() as f64 / f64::from(phonon.sample_rate()),"samples":pcm.len()}));
    }
    println!(
        "{}", serde_json::json!({"model":"phonon-31m-en-q8", "input_text":text,
            "load_ms":load_ms, "sample_rate":phonon.sample_rate(), "word_timings":null, "runs":runs})
    );
    Ok(())
}
