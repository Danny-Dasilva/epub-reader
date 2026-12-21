//! Inspect raw Leokani edge samples and model timing ranges without changing audio.
use reader_tts::{espeak::{Espeak, phonemize_prefer_context}, g2p_context::ContextG2p,
    leokani::{Leokani, map_words_partial}};
use sha2::{Digest, Sha256};
use std::{error::Error, fs, path::Path};

fn edge_count(pcm: &[f32], threshold: f32, reverse: bool) -> usize {
    if reverse { pcm.iter().rev().take_while(|sample| sample.abs() <= threshold).count() }
    else { pcm.iter().take_while(|sample| sample.abs() <= threshold).count() }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 5 { return Err("usage: context_edge_probe MODEL CONFIG G2P_DIR ESPEAK_LIB SENTENCES.txt".into()); }
    let mut context = ContextG2p::load(&args[2])?;
    let espeak = Espeak::load(&args[3], None)?;
    let mut voice = Leokani::load(&args[0], &args[1])?;
    let speed = 1.05;
    let sentences = fs::read_to_string(Path::new(&args[4]))?;
    let mut rows = Vec::new();
    for text in sentences.lines().map(str::trim).filter(|text| !text.is_empty()) {
        let phonemized = phonemize_prefer_context(Some(&mut context), &espeak, text)?;
        let audio = voice.synthesize_phonemes(&phonemized.phonemes, speed)?;
        if audio.pcm.is_empty() || audio.pcm.iter().any(|s| !s.is_finite()) { return Err("invalid PCM".into()); }
        let tokens = audio.token_timings.as_ref();
        let token_first = tokens.and_then(|v| v.iter().filter(|t| t.samples.start < t.samples.end).map(|t| t.samples.start).min());
        let token_last = tokens.and_then(|v| v.iter().filter(|t| t.samples.start < t.samples.end).map(|t| t.samples.end).max());
        let mapped = match (tokens, phonemized.provenance.as_ref()) {
            (Some(tokens), Some(words)) => map_words_partial(text, &phonemized.phonemes, audio.pcm.len(), tokens, words).ok(),
            _ => None,
        };
        let first_word = mapped.as_ref().and_then(|m| m.words.first()).map(|w| w.samples.start);
        let last_word = mapped.as_ref().and_then(|m| m.words.last()).map(|w| w.samples.end);
        let mut digest = Sha256::new();
        for sample in &audio.pcm { digest.update(sample.to_le_bytes()); }
        let edges: Vec<_> = [0., 1. / 32768., 0.0001, 0.001].into_iter().map(|threshold| {
            serde_json::json!({"threshold": threshold, "leading_frames": edge_count(&audio.pcm, threshold, false),
                "trailing_frames": edge_count(&audio.pcm, threshold, true)})
        }).collect();
        rows.push(serde_json::json!({"text": text, "phonemes": phonemized.phonemes,
            "provenance_complete": phonemized.provenance_complete, "frames": audio.pcm.len(),
            "pcm_f32_le_sha256": format!("{:x}", digest.finalize()), "edges": edges,
            "first_nonempty_token_start": token_first, "last_nonempty_token_end": token_last,
            "first_mapped_word_start": first_word, "last_mapped_word_end": last_word,
            "mapped_words": mapped.as_ref().map(|m| m.words.len()),
            "omitted_words": mapped.as_ref().map(|m| m.omitted_source_ranges)}));
    }
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({"sample_rate":voice.sample_rate(),"speed":speed,"sentences":rows}))?);
    Ok(())
}
