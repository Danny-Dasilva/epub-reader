//! Isolated Sky v3 graph probe. Not connected to the reader.
#[path = "../../crates/reader-tts/src/sky_math.rs"]
mod sky_math;
#[path = "../../crates/reader-tts/src/sky_frontend.rs"]
mod sky_frontend;
#[path = "../../crates/reader-tts/src/sky_stream.rs"]
mod sky_stream;
#[path = "../../crates/reader-tts/src/sky_transcript.rs"]
mod sky_transcript;
#[path = "../../crates/reader-tts/src/sky_v3.rs"]
mod sky_v3;
mod frontend;
use sha2::{Digest, Sha256};
use std::{error::Error, path::PathBuf, time::Instant};

fn probe_threads() -> Result<usize, Box<dyn Error>> {
    let value: usize = std::env::var("SKY_PROBE_THREADS").unwrap_or_else(|_| "2".into()).parse()?;
    if !(1..=8).contains(&value) { return Err("probe threads outside 1..=8".into()); }
    Ok(value)
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("usage: sky-probe MODEL_DIR PHONEMES [PCM_OUTPUT], MODEL_DIR --text TEXT ESPEAK_LIBRARY DATA_PARENT [PCM_OUTPUT], or MODEL_DIR --repeat-phonemes PHONEMES COUNT")?);
    let input = args.next().ok_or("missing input")?.into_string().map_err(|_| "invalid input")?;
    if input == "--repeat-phonemes" {
        let phonemes = args.next().ok_or("missing phonemes")?.into_string().map_err(|_| "invalid phonemes")?;
        let repeats: usize = args.next().ok_or("missing repeat count")?.into_string().map_err(|_| "invalid repeat count")?.parse()?;
        if !(1..=100).contains(&repeats) || args.next().is_some() { return Err("invalid repeat count or extra arguments".into()); }
        let threads = probe_threads()?;
        let mut model = sky_v3::SkyV3::load(&root, threads)?;
        for iteration in 0..repeats {
            let start = Instant::now();
            let audio = model.synthesize_phonemes(&phonemes, 1., 0)?;
            let elapsed_ms = start.elapsed().as_secs_f64() * 1000.;
            let mut hash = Sha256::new();
            for sample in &audio.pcm { hash.update(sample.to_le_bytes()); }
            println!("iteration={iteration} threads={threads} elapsed_ms={elapsed_ms:.3} samples={} pcm_sha256={:x}", audio.pcm.len(), hash.finalize());
        }
        return Ok(());
    }
    if input == "--chunks-only" {
        let text = args.next().ok_or("missing text")?.into_string().map_err(|_| "invalid text")?;
        if args.next().is_some() { return Err("unexpected argument".into()); }
        println!("{}", serde_json::to_string(&frontend::split_text(&text, 280)?)?);
        return Ok(());
    }
    if input == "--phonemes" {
        let text = args.next().ok_or("missing text")?.into_string().map_err(|_| "invalid text")?;
        let library = PathBuf::from(args.next().ok_or("missing eSpeak library")?);
        let data = PathBuf::from(args.next().ok_or("missing eSpeak data")?);
        if args.next().is_some() { return Err("unexpected argument".into()); }
        let frontend = frontend::Frontend::load(library, data)?;
        println!("whole={:?}", frontend.phonemize(&text)?);
        for word in text.split_whitespace() { println!("{word:?}={:?}", frontend.phonemize(word)?); }
        return Ok(());
    }
    if input == "--transcript" {
        let text = args.next().ok_or("missing text")?.into_string().map_err(|_| "invalid text")?;
        let library = PathBuf::from(args.next().ok_or("missing eSpeak library")?);
        let data = PathBuf::from(args.next().ok_or("missing eSpeak data")?);
        if args.next().is_some() { return Err("unexpected argument".into()); }
        let frontend = frontend::Frontend::load(library, data)?;
        for word in sky_transcript::candidate_words(&text, |text| frontend.phonemize(text))? {
            println!("{} {}..{}", word.spoken, word.source.start, word.source.end);
        }
        return Ok(());
    }
    if input == "--align-text" {
        let text = args.next().ok_or("missing text")?.into_string().map_err(|_| "invalid text")?;
        let library = PathBuf::from(args.next().ok_or("missing eSpeak library")?);
        let data = PathBuf::from(args.next().ok_or("missing eSpeak data")?);
        let align_model = PathBuf::from(args.next().ok_or("missing alignment model")?);
        let vocab = PathBuf::from(args.next().ok_or("missing vocabulary")?);
        if args.next().is_some() { return Err("unexpected argument".into()); }
        let frontend = frontend::Frontend::load(library, data)?;
        let words = sky_transcript::candidate_words(&text, |text| frontend.phonemize(text))?
            .into_iter().map(|word| reader_align::SpokenWord { spoken: word.spoken, source: word.source }).collect::<Vec<_>>();
        let mut model = sky_v3::SkyV3::load(&root, probe_threads()?)?;
        if model.sample_rate() != 24_000 { return Err("alignment requires 24 kHz".into()); }
        let mut pcm = Vec::new();
        if !model.stream_text(&text, 1., |text| frontend.phonemize(text), || true,
            |chunk, _, _| { pcm.extend_from_slice(chunk); true })? { return Err("stream cancelled".into()); }
        let mut aligner = reader_align::Wav2VecAligner::load(align_model, vocab)?;
        let aligned = reader_align::merge_display_intervals(&aligner.align_24khz(&pcm, &words)?)?;
        for word in aligned {
            println!("{}..{} {:.3}..{:.3}", word.source.start, word.source.end, word.start_seconds, word.end_seconds);
        }
        println!("samples={}", pcm.len());
        return Ok(());
    }
    if input == "--stream-text" {
        let text = args.next().ok_or("missing text")?.into_string().map_err(|_| "invalid text")?;
        let library = PathBuf::from(args.next().ok_or("missing eSpeak library")?);
        let data = PathBuf::from(args.next().ok_or("missing eSpeak data")?);
        let output = PathBuf::from(args.next().ok_or("missing PCM output")?);
        if args.next().is_some() { return Err("unexpected argument".into()); }
        let speed: u32 = std::env::var("SKY_PROBE_SPEED_PERCENT").unwrap_or_else(|_| "100".into()).parse()?;
        let frontend = frontend::Frontend::load(library, data)?;
        let mut model = sky_v3::SkyV3::load(&root, probe_threads()?)?;
        let mut pcm = Vec::new();
        if !model.stream_text(&text, speed as f64 / 100., |text| frontend.phonemize(text), || true,
            |chunk, _, _| { pcm.extend_from_slice(chunk); true })? { return Err("stream cancelled".into()); }
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(output)?;
        for sample in &pcm { file.write_all(&sample.to_le_bytes())?; }
        println!("samples={} pcm_sha256={:x}", pcm.len(), Sha256::digest(pcm.iter().flat_map(|sample| sample.to_le_bytes()).collect::<Vec<_>>()));
        return Ok(());
    }
    let chunks = if input == "--text" || input == "--single-text" {
        let text = args.next().ok_or("missing text")?.into_string().map_err(|_| "invalid text")?;
        let library = PathBuf::from(args.next().ok_or("missing eSpeak library")?);
        let data = PathBuf::from(args.next().ok_or("missing eSpeak data")?);
        let frontend = frontend::Frontend::load(library, data)?;
        let parts = if input == "--text" { frontend::split_text(&text, 280)? } else { vec![frontend::normalize(&text)?] };
        parts.into_iter().map(|part| Ok((Some(part.clone()), frontend.phonemize(&part)?)))
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?
    } else { vec![(None, input)] };
    let output_path = args.next().map(PathBuf::from);
    if args.next().is_some() { return Err("unexpected argument".into()); }
    let speed_percent: u32 = std::env::var("SKY_PROBE_SPEED_PERCENT").unwrap_or_else(|_| "100".into()).parse()?;
    if !(50..=200).contains(&speed_percent) { return Err("probe speed outside 50..=200 percent".into()); }
    let mut model = sky_v3::SkyV3::load(&root, probe_threads()?)?;
    let rate = model.sample_rate();
    let mut pcm = Vec::new();
    for (index, (_, phonemes)) in chunks.iter().enumerate() {
        if index > 0 {
            let pause_ms = frontend::boundary_pause_ms(chunks[index - 1].0.as_deref().unwrap_or(""));
            let pause = usize::try_from((rate as u64 * pause_ms as u64 + 500) / 1000)?;
            if pcm.len().checked_add(pause).is_none_or(|length| length > 2_000_000) { return Err("audio exceeds probe limit".into()); }
            pcm.resize(pcm.len() + pause, 0.);
        }
        let started = Instant::now();
        let chunk = model.synthesize_phonemes(phonemes, speed_percent as f64 / 100., u32::try_from(index)?)?;
        println!("chunk={index} phonemes={phonemes:?} tokens={} frames={} samples={} elapsed_ms={:.2}", chunk.tokens, chunk.frames, chunk.pcm.len(), started.elapsed().as_secs_f64() * 1000.);
        if pcm.len().checked_add(chunk.pcm.len()).is_none_or(|length| length > 2_000_000) { return Err("audio exceeds probe limit".into()); }
        pcm.extend(chunk.pcm);
    }
    let mut hash = Sha256::new();
    for sample in &pcm { hash.update(sample.to_le_bytes()); }
    if let Some(path) = output_path {
        use std::io::Write;
        let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
        for sample in &pcm { output.write_all(&sample.to_le_bytes())?; }
    }
    println!("chunks={} rate={rate} speed={speed_percent}% samples={} pcm_sha256={:x}", chunks.len(), pcm.len(), hash.finalize());
    Ok(())
}
