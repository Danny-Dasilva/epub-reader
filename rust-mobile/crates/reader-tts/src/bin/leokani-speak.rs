use reader_tts::{espeak::Espeak, leokani::Leokani};
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let model = args
        .next()
        .ok_or("usage: leokani-speak MODEL.onnx CONFIG.json ESPEAK_LIB TEXT [OUTPUT.wav]")?;
    let config = args.next().ok_or("missing config")?;
    let espeak_lib = args.next().ok_or("missing espeak shared library")?;
    let text = args.next().ok_or("missing text")?;
    let wav = args.next();
    let repeats = std::env::var("BENCH_REPEATS")
        .unwrap_or_else(|_| "1".into())
        .parse::<usize>()?;
    if repeats == 0 {
        return Err("BENCH_REPEATS must be positive".into());
    }
    let start = Instant::now();
    let espeak = Espeak::load(espeak_lib, None)?;
    let mut tts = Leokani::load(model, config)?;
    let load_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut runs = Vec::with_capacity(repeats);
    for run in 0..repeats {
        let start = Instant::now();
        let phonemized = espeak.phonemize_with_provenance(&text)?;
        let g2p_ms = start.elapsed().as_secs_f64() * 1000.;
        let start = Instant::now();
        let audio = tts.synthesize_phonemes(&phonemized.phonemes, 1.)?;
        let synthesis_ms = start.elapsed().as_secs_f64() * 1000.;
        let word_timings = match (&audio.token_timings, &phonemized.provenance) {
            (Some(tokens), Some(words)) => reader_tts::leokani::map_words(tokens, words).ok(),
            _ => None,
        };
        if run == 0
            && let Some(path) = &wav
        {
            ptts::wav::write_wav_file(path, &audio.pcm, tts.sample_rate())?;
        }
        runs.push(serde_json::json!({"g2p_ms":g2p_ms,"synthesis_ms":synthesis_ms,"first_audio_ms":g2p_ms+synthesis_ms,"audio_seconds":audio.pcm.len() as f64 / f64::from(tts.sample_rate()), "model_token_timings":audio.token_timings.as_ref().map(|t|t.len()),"word_timings":word_timings.as_ref().map(|t|t.len())}));
    }
    println!(
        "{}",
        serde_json::json!({"model":"leokani-tts-7m-int8","frontend":"espeak-ng","load_ms":load_ms,"sample_rate":tts.sample_rate(),"runs":runs})
    );
    Ok(())
}
