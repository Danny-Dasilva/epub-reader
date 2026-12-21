//! Compare separate-sentence and contextual generation with the same loaded model.
use reader_tts::{Phonon, espeak::Espeak, leokani::Leokani};
use serde_json::{Value, json};
use std::{
    error::Error,
    fs,
    ops::Range,
    path::{Path, PathBuf},
    time::Instant,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        return Err("usage: seam-benchmark phonon MODEL_DIR PASSAGE.txt OUTPUT_DIR | leokani MODEL.onnx CONFIG.json ESPEAK_LIB PASSAGE.txt OUTPUT_DIR".into());
    }
    match args[0].as_str() {
        "phonon" if args.len() == 4 => run_phonon(&args[1], &args[2], &args[3]),
        "leokani" if args.len() == 6 => {
            run_leokani(&args[1], &args[2], &args[3], &args[4], &args[5])
        }
        _ => Err("invalid arguments".into()),
    }
}
fn passage(path: &str) -> Result<Vec<String>> {
    let content = fs::read_to_string(path)?;
    let lines: Vec<_> = content
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    if lines.len() < 3 {
        return Err("passage must contain at least 3 nonempty lines, one sentence per line".into());
    }
    Ok(lines)
}
fn save(dir: &Path, label: &str, pcm: &[f32], rate: u32) -> Result<PathBuf> {
    let path = dir.join(format!("{label}.wav"));
    ptts::wav::write_wav_file(&path, pcm, rate)?;
    Ok(path)
}
fn run_phonon(model: &str, path: &str, out: &str) -> Result<()> {
    let sentences = passage(path)?;
    let out = Path::new(out);
    fs::create_dir_all(out)?;
    let start = Instant::now();
    let tts = Phonon::load(model)?;
    let load_ms = ms(start);
    let mut chunks: Vec<(Vec<f32>, Vec<Range<usize>>)> = Vec::new();
    let mut run = |text: &str, label: &str| -> Result<Value> {
        let start = Instant::now();
        let mut first = None;
        let mut pcm = Vec::new();
        tts.stream(text, |chunk| {
            if first.is_none() && !chunk.is_empty() {
                first = Some(ms(start));
            }
            pcm.extend_from_slice(chunk);
            true
        })?;
        let elapsed = ms(start);
        let duration = pcm.len() as f64 / f64::from(tts.sample_rate());
        let wav = save(out, label, &pcm, tts.sample_rate())?;
        if label.starts_with("sentence-") {
            // Phonon has no model-derived alignment: protect the full segment.
            let len = pcm.len();
            chunks.push((pcm, vec![0..len]));
        }
        Ok(
            json!({"label":label,"text":text,"first_pcm_ms":first,"synthesis_ms":elapsed,"audio_seconds":duration,"real_time_factor":elapsed/1000./duration,"wav":wav}),
        )
    };
    let mut separate = Vec::new();
    for (i, text) in sentences.iter().enumerate() {
        separate.push(run(text, &format!("sentence-{:02}", i + 1))?);
    }
    let context = run(&sentences.join(" "), "context")?;
    drop(run);
    let assembly = compare_assembly(out, tts.sample_rate(), &chunks)?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"model":"phonon-31m-q8","mode_order":"separate then context","load_ms":load_ms,"sample_rate":tts.sample_rate(),"separate":separate,"context":context,"assembly":assembly})
        )?
    );
    Ok(())
}
fn run_leokani(model: &str, config: &str, lib: &str, path: &str, out: &str) -> Result<()> {
    let sentences = passage(path)?;
    let speed: f32 = std::env::var("SEAM_LEOKANI_SPEED").unwrap_or_else(|_| "1".into()).parse()?;
    if !speed.is_finite() || speed <= 0. {
        return Err("SEAM_LEOKANI_SPEED must be a finite positive number".into());
    }
    let out = Path::new(out);
    fs::create_dir_all(out)?;
    let start = Instant::now();
    let g2p = Espeak::load(lib, None)?;
    let mut tts = Leokani::load(model, config)?;
    let load_ms = ms(start);
    let rate = tts.sample_rate();
    let mut chunks: Vec<(Vec<f32>, Vec<Range<usize>>)> = Vec::new();
    let mut run = |text: &str, label: &str| -> Result<Value> {
        let start = Instant::now();
        let p = g2p.phonemize(text)?;
        let g2p_ms = ms(start);
        let start = Instant::now();
        let result = tts.synthesize_phonemes(&p, speed)?;
        let synthesis_ms = ms(start);
        let duration = result.pcm.len() as f64 / f64::from(rate);
        let wav = save(out, label, &result.pcm, rate)?;
        if label.starts_with("sentence-") {
            // Without model timings, protect everything; never infer silence.
            let ranges = result
                .token_timings
                .as_ref()
                .map(|tokens| tokens.iter().map(|t| t.samples.clone()).collect())
                .unwrap_or_else(|| vec![0..result.pcm.len()]);
            chunks.push((result.pcm, ranges));
        }
        Ok(
            json!({"label":label,"text":text,"phonemes":p,"g2p_ms":g2p_ms,"first_pcm_ms":g2p_ms+synthesis_ms,"synthesis_ms":synthesis_ms,"audio_seconds":duration,"real_time_factor":(g2p_ms+synthesis_ms)/1000./duration,"wav":wav}),
        )
    };
    let mut separate = Vec::new();
    for (i, text) in sentences.iter().enumerate() {
        separate.push(run(text, &format!("sentence-{:02}", i + 1))?);
    }
    let context = run(&sentences.join(" "), "context")?;
    drop(run);
    let assembly = compare_assembly(out, rate, &chunks)?;
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"model":"leokani-7m-int8","generation_speed":speed,"mode_order":"separate then context","load_ms":load_ms,"sample_rate":rate,"separate":separate,"context":context,"assembly":assembly})
        )?
    );
    Ok(())
}
fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.
}

fn compare_assembly(
    out: &Path,
    rate: u32,
    chunks: &[(Vec<f32>, Vec<Range<usize>>)],
) -> Result<Value> {
    use reader_tts::seams::{SeamPolicy, Segment, assemble};
    let segments: Vec<_> = chunks
        .iter()
        .map(|(pcm, ranges)| Segment {
            pcm,
            protected: ranges,
        })
        .collect();
    let raw = assemble(&segments, SeamPolicy::disabled())?;
    let filtered = assemble(
        &segments,
        SeamPolicy {
            max_trim_frames: rate as usize / 4,
            min_gap_frames: rate as usize * 180 / 1000,
            min_silence_frames: rate as usize / 100,
        },
    )?;
    let raw_path = save(out, "separate-raw", &raw.pcm, rate)?;
    let filtered_path = save(out, "separate-conservative", &filtered.pcm, rate)?;
    let seams: Vec<_> = filtered
        .seams
        .iter()
        .map(|s| json!({"left_trim_frames":s.left_trim,"right_trim_frames":s.right_trim}))
        .collect();
    Ok(
        json!({"mode":"exact zero only; protected model-token intervals retained", "min_gap_ms":180,"min_silence_ms":10,"max_trim_per_seam_ms":250,"raw_wav":raw_path,"conservative_wav":filtered_path,"raw_frames":raw.pcm.len(),"conservative_frames":filtered.pcm.len(),"seams":seams}),
    )
}
