//! Exercise the Android contextual-first/eSpeak-fallback Leokani pipeline.
use reader_tts::{
    espeak::Espeak,
    g2p_context::ContextG2p,
    leokani::{Leokani, WordMapping, map_words},
};
use std::{error::Error, io::{BufWriter, Write}, path::Path, time::Instant};
fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let model = args
        .next()
        .ok_or("usage: context-speak MODEL.onnx CONFIG.json G2P_DIR ESPEAK_LIB TEXT [OUT.wav|OUT.f32le]")?;
    let config = args.next().ok_or("missing config")?;
    let g2p_dir = args.next().ok_or("missing G2P model directory")?;
    let espeak_lib = args.next().ok_or("missing eSpeak library")?;
    let text = args.next().ok_or("missing text")?;
    let output = args.next();
    let repeats = std::env::var("BENCH_REPEATS")
        .unwrap_or_else(|_| "1".into())
        .parse::<usize>()?;
    if repeats == 0 {
        return Err("BENCH_REPEATS must be positive".into());
    }
    let speed = std::env::var("BENCH_SPEED")
        .unwrap_or_else(|_| "1".into())
        .parse::<f32>()?;
    if !speed.is_finite() || speed <= 0. {
        return Err("BENCH_SPEED must be finite and positive".into());
    }
    let start = Instant::now();
    let mut context = ContextG2p::load(g2p_dir)?;
    let fallback = Espeak::load(espeak_lib, None)?;
    let mut tts = Leokani::load(model, config)?;
    let load_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut runs = Vec::new();
    for iteration in 0..repeats {
        let start = Instant::now();
        let (backend, phonemes, mappings, fallback_reason) = match context.phrase_words(&text) {
            Ok(piece) => (
                "context",
                piece.phonemes,
                Some(
                    piece
                        .words
                        .iter()
                        .map(|w| WordMapping {
                            source_bytes: w.source.clone(),
                            phoneme_bytes: w.phonemes.clone(),
                        })
                        .collect::<Vec<_>>(),
                ),
                None,
            ),
            Err(error) => {
                let p = fallback.phonemize_with_provenance(&text)?;
                ("espeak", p.phonemes, p.provenance, Some(error.to_string()))
            }
        };
        let g2p_ms = start.elapsed().as_secs_f64() * 1000.;
        let start = Instant::now();
        let audio = tts.synthesize_phonemes(&phonemes, speed)?;
        let synthesis_ms = start.elapsed().as_secs_f64() * 1000.;
        if audio.pcm.is_empty() || audio.pcm.iter().any(|sample| !sample.is_finite()) {
            return Err("synthesis produced empty or non-finite audio".into());
        }
        let words = match (&audio.token_timings, &mappings) {
            (Some(tokens), Some(mappings)) => map_words(tokens, mappings).ok(),
            _ => None,
        };
        if iteration == 0
            && let Some(path) = &output
        {
            if Path::new(path).extension().is_some_and(|ext| ext == "f32le") {
                let mut file = BufWriter::new(std::fs::File::create(path)?);
                for sample in &audio.pcm { file.write_all(&sample.to_le_bytes())?; }
                file.flush()?;
            } else {
                ptts::wav::write_wav_file(path, &audio.pcm, tts.sample_rate())?;
            }
        }
        runs.push(serde_json::json!({"backend":backend,"fallback_reason":fallback_reason,"phonemes":phonemes,"g2p_ms":g2p_ms,"synthesis_ms":synthesis_ms,"first_audio_ms":g2p_ms+synthesis_ms,"audio_seconds":audio.pcm.len() as f64 / f64::from(tts.sample_rate()),"samples":audio.pcm.len(),"word_timings":words.as_ref().map(|w|w.len()),"words":words.as_ref().map(|ws| ws.iter().map(|w|serde_json::json!({"text":&text[w.source_bytes.clone()],"source":[w.source_bytes.start,w.source_bytes.end],"samples":[w.samples.start,w.samples.end]})).collect::<Vec<_>>())}));
    }
    println!(
        "{}",
        serde_json::json!({"model":"leokani-tts-7m-int8","frontend":"context-first-espeak-fallback","input_text":text,"speed":speed,"load_ms":load_ms,"sample_rate":tts.sample_rate(),"runs":runs})
    );
    Ok(())
}
