//! mesm-speak MESM_DIR PARADEE_DIR VOICE TEXT OUTPUT.wav
//! Writes 16-bit mono WAV and prints load and synthesis timing as JSON.
use reader_tts::mesm::{Mesm, SAMPLE_RATE, Speaker};
use std::{io::Write, path::Path, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 6 { return Err("usage: mesm-speak MESM_DIR PARADEE_DIR VOICE TEXT OUTPUT.wav".into()); }
    let speaker = Speaker::from_id(&args[3]).ok_or("unknown voice")?;
    let started = Instant::now();
    let mut tts = Mesm::load(Path::new(&args[1]), speaker, Path::new(&args[2]))?;
    let loaded = started.elapsed();
    let started = Instant::now();
    let speech = tts.synthesize(&args[4], 1.)?;
    let synth = started.elapsed();
    let mut out = std::io::BufWriter::new(std::fs::File::create(&args[5])?);
    let data = (speech.pcm.len() * 2) as u32;
    out.write_all(b"RIFF")?; out.write_all(&(36 + data).to_le_bytes())?; out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?; out.write_all(&1u16.to_le_bytes())?; out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&SAMPLE_RATE.to_le_bytes())?; out.write_all(&(SAMPLE_RATE * 2).to_le_bytes())?;
    out.write_all(&2u16.to_le_bytes())?; out.write_all(&16u16.to_le_bytes())?; out.write_all(b"data")?;
    out.write_all(&data.to_le_bytes())?;
    for sample in &speech.pcm { out.write_all(&((sample.clamp(-1., 1.) * 32767.) as i16).to_le_bytes())?; }
    let audio = speech.pcm.len() as f64 / f64::from(SAMPLE_RATE);
    println!("{{\"load_ms\":{},\"synth_ms\":{:.1},\"audio_s\":{audio:.3},\"times_real_time\":{:.0},\"words\":{}}}",
        loaded.as_millis(), synth.as_secs_f64() * 1000., audio / synth.as_secs_f64(), speech.words.len());
    Ok(())
}
