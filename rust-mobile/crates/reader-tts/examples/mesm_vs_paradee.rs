//! cargo run --release -p reader-tts --example mesm_vs_paradee MESM_DIR PARADEE_DIR SENTENCES.txt [OUT_DIR]
//! Prints speed, loudness and pauses for each mesm-tts voice and Paradee, and
//! writes VOICE-N.f32 (raw little-endian f32, 24 kHz) when given a folder.
use std::{path::Path, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let (mesm, paradee, text) = (Path::new(&args[1]), Path::new(&args[2]), std::fs::read_to_string(&args[3])?);
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    let mut baseline = reader_tts::Paradee::load(paradee)?;
    report("paradee", &lines, args.get(4), |line| baseline.synthesize(line, 1.))?;
    for speaker in reader_tts::mesm::SPEAKERS {
        let started = Instant::now();
        let mut tts = reader_tts::mesm::Mesm::load(mesm, speaker, paradee)?;
        print!("load {:>3} ms  ", started.elapsed().as_millis());
        report(speaker.id, &lines, args.get(4), |line| tts.synthesize(line, 1.))?;
    }
    Ok(())
}

type Speech = Result<reader_tts::model_timing::SpokenAudio, Box<dyn std::error::Error>>;
fn report(name: &str, lines: &[&str], out: Option<&String>, mut speak: impl FnMut(&str) -> Speech) -> Result<(), Box<dyn std::error::Error>> {
    speak(lines[0])?;
    let (mut seconds, mut audio, mut words, mut silent, mut tail) = (0., 0., 0, 0, 0.);
    let (mut energy, mut active, mut peak) = (0f64, 0usize, 0f32);
    for (index, line) in lines.iter().enumerate() {
        let started = Instant::now();
        let speech = speak(line)?;
        seconds += started.elapsed().as_secs_f64();
        audio += speech.pcm.len() as f64 / 24_000.;
        words += speech.words.len();
        silent += usize::from(speech.words.is_empty());
        // Loudness of speech only: 10 ms frames above -40 dBFS.
        let mut last = 0;
        for (at, frame) in speech.pcm.chunks(240).enumerate() {
            let power = frame.iter().map(|x| f64::from(x * x)).sum::<f64>() / frame.len() as f64;
            if power > 1e-4 { energy += power; active += 1; last = at + 1; }
        }
        tail += speech.pcm.len() as f64 / 24_000. - last as f64 / 100.;
        peak = speech.pcm.iter().fold(peak, |peak, x| peak.max(x.abs()));
        if let Some(out) = out {
            std::fs::create_dir_all(out)?;
            std::fs::write(Path::new(out).join(format!("{name}-{index}.f32")), speech.pcm.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>())?;
        }
    }
    println!("{name:>8}: {:>4.0}x real time, {audio:>5.1} s, speech RMS {:.4}, peak {peak:.2}, end pause {:.2} s, {words} words, {silent} untimed",
        audio / seconds, (energy / active.max(1) as f64).sqrt(), tail / lines.len() as f64);
    Ok(())
}
