//! Independent fresh-process CPU-width probe; not application playback.
use reader_tts::Phonon;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{error::Error, fs, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(3..=4).contains(&args.len()) {
        return Err("usage: android-phonon-thread-study MODEL_DIR TEXT EXPECTED_THREADS [FIRST_PCM_F32LE]".into());
    }
    let expected: usize = args[2].parse()?;
    let configured: usize = std::env::var("RAYON_NUM_THREADS")?.parse()?;
    if expected == 0 || expected > 64 || configured != expected {
        return Err("RAYON_NUM_THREADS must equal the requested width (1..=64)".into());
    }
    // size() falls back to the Rayon width when this opt-out is set, which
    // would not establish that xn's own fixed pool was constructed.
    if std::env::var("XN_THREADPOOL").ok().as_deref() == Some("0") {
        return Err("XN_THREADPOOL=0 disables the xn pool and is unsupported by this study".into());
    }
    // In a fresh standalone process these calls construct both pools before
    // any model load. Record actual fixed widths, not just the environment.
    let start = Instant::now();
    let rayon_width = rayon::current_num_threads();
    let xn_width = xn::threadpool::size();
    let pool_init_ms = start.elapsed().as_secs_f64() * 1000.;
    if rayon_width != expected || xn_width != expected {
        return Err(format!("pool width mismatch: expected {expected}, rayon={rayon_width}, xn={xn_width}").into());
    }
    let start = Instant::now();
    let engine = Phonon::load(&args[0])?;
    let load_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut runs = Vec::new();
    for index in 0..3 {
        let start = Instant::now();
        let mut first_ms = None;
        let mut pcm = Vec::<f32>::new();
        engine.stream(&args[1], |chunk| {
            if first_ms.is_none() && !chunk.is_empty() { first_ms = Some(start.elapsed().as_secs_f64() * 1000.); }
            pcm.extend_from_slice(chunk);
            true
        })?;
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.;
        if pcm.is_empty() || pcm.iter().any(|x| !x.is_finite()) {
            return Err("model produced empty or nonfinite PCM".into());
        }
        let mut hash = Sha256::new();
        for x in &pcm { hash.update(x.to_le_bytes()); }
        let digest = format!("{:x}", hash.finalize());
        if index == 0 {
            if let Some(path) = args.get(3) {
                let bytes: Vec<u8> = pcm.iter().flat_map(|x| x.to_le_bytes()).collect();
                // Fail if a caller accidentally reuses an existing artifact.
                use std::io::Write;
                let mut out = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
                out.write_all(&bytes)?;
            }
        }
        runs.push(json!({"first_pcm_ms":first_ms,"complete_pcm_ms":elapsed_ms,
            "samples":pcm.len(),"pcm_f32le_sha256":digest}));
    }
    println!("{}", serde_json::to_string_pretty(&json!({
        "text":args[1], "sample_rate":engine.sample_rate(), "expected_threads":expected,
        "rayon_threads":rayon_width,"xn_threads":xn_width,"pool_init_ms":pool_init_ms,
        "xn_threadpool_env":std::env::var("XN_THREADPOOL").ok(),
        "xn_spin_budget_env":std::env::var("XN_SPIN_BUDGET").ok(),
        "model_load_ms":load_ms,"runs":runs
    }))?);
    Ok(())
}
