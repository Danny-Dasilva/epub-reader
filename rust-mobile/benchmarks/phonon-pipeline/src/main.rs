use phonon_pipeline_study::overlap;
use reader_align::{SpokenWord, Wav2VecAligner};
use reader_tts::{Phonon, transcript::normalize_with_source_ranges};
use serde_json::{Value, json};
use std::{env, fs, sync::atomic::{AtomicBool, Ordering}, time::Instant};

const MAX_FRAMES: usize = 24_000 * 20;
struct Sentence { text: String, pcm: Vec<f32>, started: f64, generated: f64 }
fn ms(start: Instant) -> f64 { start.elapsed().as_secs_f64() * 1_000. }

fn generate(model: &Phonon, text: &str, start: Instant, cancel: &AtomicBool) -> Result<Sentence, String> {
    let started = ms(start);
    let mut pcm = Vec::new();
    let mut exceeded = false;
    model.stream(text, |chunk| {
        if cancel.load(Ordering::Acquire) { return false; }
        if chunk.len() > MAX_FRAMES.saturating_sub(pcm.len()) { exceeded = true; return false; }
        pcm.extend_from_slice(chunk);
        true
    }).map_err(|e| e.to_string())?;
    if exceeded { return Err("sentence exceeds 20-second experiment cap".into()); }
    if cancel.load(Ordering::Acquire) { return Err("cancelled".into()); }
    if pcm.is_empty() { return Err("empty PCM".into()); }
    Ok(Sentence { text: text.into(), pcm, started, generated: ms(start) })
}

fn align(aligner: &mut Wav2VecAligner, i: usize, sentence: Sentence, start: Instant) -> Result<(Value, Vec<f32>), String> {
    let words = normalize_with_source_ranges(&sentence.text)?.into_iter()
        .map(|w| SpokenWord { spoken: w.spoken, source: w.source }).collect::<Vec<_>>();
    let align_start = ms(start);
    let aligned = aligner.align_24khz(&sentence.pcm, &words).map_err(|e| e.to_string())?;
    let mut previous_end = 0.;
    for word in &aligned {
        if word.source.start >= word.source.end || word.source.end > sentence.text.len()
            || !sentence.text.is_char_boundary(word.source.start) || !sentence.text.is_char_boundary(word.source.end)
            || word.start_seconds < previous_end || word.start_seconds >= word.end_seconds
            || word.end_seconds > sentence.pcm.len() as f64 / 24_000. {
            return Err("alignment returned invalid ranges".into());
        }
        previous_end = word.end_seconds;
    }
    let done = ms(start);
    let metadata = json!({"index":i, "text":sentence.text, "frames":sentence.pcm.len(),
        "word_count":aligned.len(), "synthesis_start_ms":sentence.started,
        "synthesis_complete_ms":sentence.generated, "alignment_start_ms":align_start,
        "alignment_complete_ms":done,
        "words":aligned.iter().map(|w| json!({"source":[w.source.start,w.source.end],
            "samples":[(w.start_seconds*24000.).round() as usize,(w.end_seconds*24000.).round() as usize]})).collect::<Vec<_>>() });
    Ok((metadata, sentence.pcm))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.len() != 5 || !["serial", "overlap"].contains(&args[0].as_str()) {
        return Err("usage: phonon-pipeline-study serial|overlap MODEL_DIR ALIGNER_ONNX VOCAB_JSON SENTENCES.txt".into());
    }
    let sentences: Vec<String> = fs::read_to_string(&args[4])?.lines().filter(|s| !s.trim().is_empty()).map(str::to_string).collect();
    if sentences.is_empty() { return Err("empty input".into()); }
    let phonon = Phonon::load(&args[1])?;
    if phonon.sample_rate() != 24_000 { return Err("sample rate mismatch".into()); }
    let mut aligner = Wav2VecAligner::load(&args[2], &args[3])?;
    // Identical warm-up for both process modes, excluded from measured time.
    let warm = generate(&phonon, "The lighthouse shines brightly.", Instant::now(), &AtomicBool::new(false))?;
    align(&mut aligner, 0, warm, Instant::now())?;
    let start = Instant::now();
    let mut rows = Vec::new();
    if args[0] == "overlap" {
        overlap(sentences.len(), |i, cancel| generate(&phonon, &sentences[i], start, cancel),
            |i, pcm| align(&mut aligner, i, pcm, start),
            |_, (row, pcm)| { assert_eq!(row["frames"].as_u64(), Some(pcm.len() as u64)); rows.push(row); true })?;
    } else {
        let cancel = AtomicBool::new(false);
        for (i, text) in sentences.iter().enumerate() {
            let pcm = generate(&phonon, text, start, &cancel)?;
            let (row, pcm) = align(&mut aligner, i, pcm, start)?;
            assert_eq!(row["frames"].as_u64(), Some(pcm.len() as u64));
            rows.push(row);
        }
    }
    println!("{}", serde_json::to_string_pretty(&json!({"mode":args[0], "total_ms":ms(start), "rows":rows,
        "limitations":"time until fully aligned sentence available, not actual AudioTrack submission or audible output"}))?);
    Ok(())
}
