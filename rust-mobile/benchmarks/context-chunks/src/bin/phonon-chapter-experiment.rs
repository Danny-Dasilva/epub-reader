//! Opt-in experiment: synthesize a spelled-out chapter heading and align the
//! exact synthesis input, while preserving source byte ranges for highlighting.
use reader_align::{SpokenWord, Wav2VecAligner};
use reader_tts::{chapter_heading::rewrite_chapter_heading, Phonon};
use serde_json::json;
use std::error::Error;


fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(5..=6).contains(&args.len()) {
        return Err("usage: phonon-chapter-experiment MODEL_DIR ALIGNER_ONNX VOCAB_JSON 'Chapter 12.' REWRITTEN.wav [ORIGINAL.wav]".into());
    }
    let (model, aligner, vocab, text, output) = (&args[0], &args[1], &args[2], &args[3], &args[4]);
    let (tts_text, words) = rewrite_chapter_heading(text)?;
    let phonon = Phonon::load(model)?;
    if phonon.sample_rate() != 24_000 {
        return Err("aligner requires 24 kHz".into());
    }
    let original_frames = if let Some(original_path) = args.get(5) {
        if original_path == output { return Err("original and rewritten output paths must differ".into()); }
        let mut original_pcm = Vec::new();
        phonon.stream(text, |chunk| { original_pcm.extend_from_slice(chunk); true })?;
        if original_pcm.is_empty() { return Err("original synthesis produced no audio".into()); }
        ptts::wav::write_wav_file(original_path, &original_pcm, phonon.sample_rate())?;
        Some(original_pcm.len())
    } else { None };
    let mut pcm = Vec::new();
    phonon.stream(&tts_text, |chunk| {
        pcm.extend_from_slice(chunk);
        true
    })?;
    if pcm.is_empty() {
        return Err("synthesis produced no audio".into());
    }
    ptts::wav::write_wav_file(output, &pcm, phonon.sample_rate())?;
    let mut aligner = Wav2VecAligner::load(aligner, vocab)?;
    let provenance = words.iter().map(|w| json!({"spoken": w.spoken, "source": [w.source.start, w.source.end],
        "source_text": &text[w.source.clone()]})).collect::<Vec<_>>();
    let words: Vec<_> = words.into_iter().map(|w| SpokenWord { spoken: w.spoken, source: w.source }).collect();
    let aligned = aligner.align_24khz(&pcm, &words)?;
    let displayed = reader_align::merge_display_intervals(&aligned)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"source": text, "tts_text": tts_text,
        "sample_rate": 24000, "frames": pcm.len(), "original_frames": original_frames,
        "spoken_provenance": provenance, "words": displayed.iter().map(|w| json!({
            "text": &text[w.source.clone()], "source": [w.source.start,w.source.end],
            "samples": [(w.start_seconds * 24000.).round() as usize,(w.end_seconds * 24000.).round() as usize]
        })).collect::<Vec<_>>(), "note": "experimental model predictions, not human reference marks"}))?
    );
    Ok(())
}
