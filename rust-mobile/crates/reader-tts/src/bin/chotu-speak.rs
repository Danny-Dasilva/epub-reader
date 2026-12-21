//! chotu-speak CHOTU_DIR PARADEE_DIR SPEAKER TEXT OUTPUT.wav
//! Writes 16-bit mono WAV and prints load/synthesis timing as JSON.
use reader_tts::chotu::{Chotu, SPEAKERS, SAMPLE_RATE};
use std::{io::Write, path::Path, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 6 { return Err("usage: chotu-speak CHOTU_DIR PARADEE_DIR SPEAKER TEXT OUTPUT.wav".into()); }
    let speaker = SPEAKERS.iter().copied().find(|s| s.id == args[3]).ok_or("unknown speaker")?;
    let started = Instant::now();
    let mut tts = Chotu::load(Path::new(&args[1]), speaker, Some(Path::new(&args[2])))?;
    let loaded = started.elapsed();
    let started = Instant::now();
    let pcm = match args[4].strip_prefix("phonemes:") {
        Some(phonemes) => tts.synthesize_phonemes(phonemes)?,
        None => tts.synthesize(&args[4])?,
    };
    let synth = started.elapsed();
    let mut out = std::fs::File::create(&args[5])?;
    let data = (pcm.len() * 2) as u32;
    out.write_all(b"RIFF")?; out.write_all(&(36 + data).to_le_bytes())?; out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?; out.write_all(&1u16.to_le_bytes())?; out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&SAMPLE_RATE.to_le_bytes())?; out.write_all(&(SAMPLE_RATE * 2).to_le_bytes())?;
    out.write_all(&2u16.to_le_bytes())?; out.write_all(&16u16.to_le_bytes())?; out.write_all(b"data")?;
    out.write_all(&data.to_le_bytes())?;
    for s in &pcm { out.write_all(&((s.clamp(-1., 1.) * 32767.) as i16).to_le_bytes())?; }
    let audio = pcm.len() as f64 / SAMPLE_RATE as f64;
    println!("{{\"load_ms\":{},\"synth_ms\":{},\"audio_s\":{audio:.3},\"rtf\":{:.4}}}",
        loaded.as_millis(), synth.as_millis(), synth.as_secs_f64() / audio);
    Ok(())
}
