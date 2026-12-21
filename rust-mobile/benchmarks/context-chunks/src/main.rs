use reader_tts::{
    chunking::{Limits, Measurement, Sentence, plan, plan_primed, sentence_playback_ranges},
    g2p_context::ContextG2p,
    leokani::{Leokani, WordMapping, map_words},
};
use serde_json::json;
use std::{error::Error, fs, path::Path, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().collect();
    if !(args.len() == 6 || args.len() == 7) {
        return Err("usage MODEL_DIR G2P_DIR FIXTURE OUTPUT MAX_SENTENCES [primed]".into());
    }
    let primed = match args.get(6).map(String::as_str) {
        None => false,
        Some("primed") => true,
        Some(_) => return Err("optional mode must be primed".into()),
    };
    let model = Path::new(&args[1]);
    let text = fs::read_to_string(&args[3])?;
    let mut offset = 0;
    let mut inputs = Vec::new();
    // Retain the exact byte length of every line ending, including blank
    // lines. This keeps original source offsets correct for all test fixtures.
    for line in text.split_inclusive('\n') {
        let content = line.strip_suffix('\n').unwrap_or(line);
        let content = content.strip_suffix('\r').unwrap_or(content);
        if !content.trim().is_empty() {
            inputs.push(Sentence { text: content, source_start: offset });
        }
        offset += line.len();
    }
    if inputs.is_empty() {
        return Err("fixture must contain at least one sentence".into());
    }
    fs::create_dir_all(&args[4])?;
    let clock = Instant::now();
    let mut g = ContextG2p::load(&args[2])?;
    let mut t = Leokani::load(model.join("leokani-aligned.onnx"), model.join("config.json"))?;
    let load = clock.elapsed().as_secs_f64() * 1000.;
    let clock = Instant::now();
    let limits = Limits { max_sentences: args[5].parse()?, max_tokens: 400 };
    let mut measure = |text: &str| {
        let p = g.phrase_words(text)?;
        Ok(Measurement {
            phonemes: p.phonemes,
            words: Some(p.words.into_iter().map(|w| WordMapping {
                source_bytes: w.source,
                phoneme_bytes: w.phonemes,
            }).collect()),
        })
    };
    let count_tokens = |phonemes: &str| t.token_count(phonemes);
    let chunks = if primed {
        plan_primed(&inputs, limits, &mut measure, count_tokens)?
    } else {
        plan(&inputs, limits, &mut measure, count_tokens)?
    };
    let plan_ms = clock.elapsed().as_secs_f64() * 1000.;
    let mut rows = Vec::new();
    let mut all = Vec::new();
    for (idx, c) in chunks.iter().enumerate() {
        let clock = Instant::now();
        let audio = t.synthesize_phonemes(&c.phonemes, 1.)?;
        let synthesis_ms = clock.elapsed().as_secs_f64() * 1000.;
        let words = map_words(audio.token_timings.as_ref().ok_or("no durations")?, c.words.as_ref().ok_or("no mapping")?)?;
        if words.iter().any(|w| w.samples.end > audio.pcm.len() || w.source_bytes.end > text.len()) {
            return Err("invalid sample/source mapping".into());
        }
        let sentence_ranges = sentence_playback_ranges(c, &words, audio.pcm.len())?;
        let file = format!("{}/chunk-{:02}.wav", args[4], idx + 1);
        ptts::wav::write_wav_file(&file, &audio.pcm, t.sample_rate())?;
        let global_start = all.len();
        all.extend_from_slice(&audio.pcm);
        rows.push(json!({
            "text": c.text,
            "tokens": c.token_count,
            "sentence_count": c.sentences.len(),
            "synthesis_ms": synthesis_ms,
            "first_pcm_ms_including_full_planning": if idx == 0 { Some(plan_ms + synthesis_ms) } else { None },
            "audio_seconds": audio.pcm.len() as f64 / t.sample_rate() as f64,
            "source_words": words.iter().map(|w| &text[w.source_bytes.clone()]).collect::<Vec<_>>(),
            "word_ranges": words.iter().map(|w| json!({"source_bytes": [w.source_bytes.start, w.source_bytes.end], "chunk_samples": [w.samples.start, w.samples.end]})).collect::<Vec<_>>(),
            "sentence_progress": sentence_ranges.iter().map(|r| json!({
                "source_bytes": [r.source_bytes.start, r.source_bytes.end],
                "chunk_samples": [r.samples.start, r.samples.end],
                "full_samples": [global_start + r.samples.start, global_start + r.samples.end],
            })).collect::<Vec<_>>(),
            "wav": file,
        }));
    }
    ptts::wav::write_wav_file(format!("{}/complete.wav", args[4]), &all, t.sample_rate())?;
    println!("{}", serde_json::to_string_pretty(&json!({
        "policy": if primed { "primed" } else { "independent_or_grouped" },
        "load_ms": load, "plan_ms": plan_ms, "max_sentences": args[5],
        "max_tokens": 400, "sample_rate": t.sample_rate(), "chunks": rows
    }))?);
    Ok(())
}
