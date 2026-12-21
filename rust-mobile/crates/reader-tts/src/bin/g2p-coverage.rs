//! Inspect conservative mapping coverage using actual native frontends.
use reader_tts::{espeak::Espeak, g2p_context::ContextG2p};
use serde_json::json;
use std::{error::Error, fs, time::Instant};
fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let library = args
        .next()
        .ok_or("usage: g2p-coverage LIBESPEAK PASSAGES.txt [G2P_DIR]")?;
    let file = args.next().ok_or("missing input fixture")?;
    let source = fs::read_to_string(file)?;
    let fallback = Espeak::load(library, None)?;
    let mut context = args.next().map(ContextG2p::load).transpose()?;
    for line in source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
    {
        let start = Instant::now();
        let output = fallback.phonemize_with_provenance(line)?;
        let context_result = context.as_mut().map(|g| g.phrase_words(line));
        let context_count = context_result
            .as_ref()
            .and_then(|r| r.as_ref().ok())
            .map(|p| p.words.len());
        let context_reason = context_result
            .as_ref()
            .and_then(|r| r.as_ref().err())
            .map(|e| e.to_string());
        let selected = context_count
            .map(|count| json!({"frontend":"context","word_count":count}))
            .or_else(|| {
                output
                    .provenance
                    .as_ref()
                    .map(|w| json!({"frontend":"espeak","word_count":w.len()}))
            });
        let mapped = output.provenance.as_ref().map(|words| words.iter().map(|w| json!({"source_range":[w.source_bytes.start,w.source_bytes.end],"source":&line[w.source_bytes.clone()],"phonemes_range":[w.phoneme_bytes.start,w.phoneme_bytes.end],"phonemes":&output.phonemes[w.phoneme_bytes.clone()]})).collect::<Vec<_>>());
        println!(
            "{}",
            json!({"text":line,"espeak_phonemes":output.phonemes,"espeak_mapping":mapped,"context_word_count":context_count,"context_fallback_reason":context_reason,"selected_mapping":selected,"elapsed_ms":start.elapsed().as_secs_f64()*1000.})
        );
    }
    Ok(())
}
