//! cargo run --release -p reader-tts --example chotu_vs_paradee CHOTU_DIR PARADEE_DIR SENTENCES.txt OUT_DIR
//! Writes chotu-N.f32 / paradee-N.f32 (raw little-endian f32, 24 kHz) and prints timing JSON.
use std::{io::Write, path::Path, time::Instant};

fn save(path: &Path, pcm: &[f32]) -> std::io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    for sample in pcm { file.write_all(&sample.to_le_bytes())?; }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let out = Path::new(&args[4]);
    std::fs::create_dir_all(out)?;
    let mut chotu = reader_tts::chotu::Chotu::load(Path::new(&args[1]), reader_tts::chotu::DEFAULT_SPEAKER, Some(Path::new(&args[2])))?;
    let mut paradee = reader_tts::Paradee::load(Path::new(&args[2]))?;
    let (mut chotu_time, mut paradee_time, mut audio) = (0f64, 0f64, 0f64);
    for (index, line) in std::fs::read_to_string(&args[3])?.lines().filter(|l| !l.trim().is_empty()).enumerate() {
        let started = Instant::now();
        let a = match chotu.synthesize(line) { Ok(a) => a, Err(e) => { eprintln!("skip {index}: {e}"); continue; } };
        chotu_time += started.elapsed().as_secs_f64();
        audio += a.len() as f64 / 24_000.;
        let started = Instant::now();
        let b = match paradee.synthesize(line, 1.0) { Ok(b) => b, Err(e) => { eprintln!("paradee skip {index}: {e}"); continue; } };
        paradee_time += started.elapsed().as_secs_f64();
        save(&out.join(format!("chotu-{index}.f32")), &a)?;
        save(&out.join(format!("paradee-{index}.f32")), &b)?;
    }
    println!("{{\"chotu_rtf\":{:.4},\"paradee_rtf\":{:.4},\"audio_s\":{audio:.1}}}", chotu_time / audio, paradee_time / audio);
    Ok(())
}
