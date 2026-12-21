use reader_tts::leokani::Leokani;
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let model = args
        .next()
        .ok_or("usage: leokani-benchmark MODEL.onnx CONFIG.json PHONEMES [OUTPUT.wav]")?;
    let config = args.next().ok_or("missing config")?;
    let phonemes = args.next().ok_or("missing phonemes")?;
    let wav_path = args.next();
    let repeats = std::env::var("BENCH_REPEATS")
        .unwrap_or_else(|_| "1".into())
        .parse::<usize>()?;
    if repeats == 0 {
        return Err("BENCH_REPEATS must be positive".into());
    }
    let start = Instant::now();
    let mut tts = Leokani::load(model, config)?;
    let load_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut runs = Vec::with_capacity(repeats);
    for run in 0..repeats {
        let start = Instant::now();
        let result = tts.synthesize_phonemes(&phonemes, 1.)?;
        let synth_ms = start.elapsed().as_secs_f64() * 1000.;
        if run == 0
            && let Some(path) = &wav_path
        {
            ptts::wav::write_wav_file(path, &result.pcm, tts.sample_rate())?;
        }
        let timing_count = result
            .token_timings
            .as_ref()
            .map_or("null".to_owned(), |t| t.len().to_string());
        runs.push(format!("{{\"first_audio_ms\":{synth_ms},\"synthesis_ms\":{synth_ms},\"audio_seconds\":{},\"samples\":{},\"model_token_timings\":{timing_count}}}", result.pcm.len() as f64 / f64::from(tts.sample_rate()), result.pcm.len()));
    }
    println!(
        "{{\"model\":\"leokani-tts-7m-int8\",\"input\":\"phonemes\",\"load_ms\":{load_ms},\"sample_rate\":{},\"word_timings\":null,\"runs\":[{}]}}",
        tts.sample_rate(),
        runs.join(",")
    );
    Ok(())
}
