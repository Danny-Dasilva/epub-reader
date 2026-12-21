//! Offline feasibility test, not a streaming alignment implementation.
//!
//! Uses full-utterance CTC results as an oracle to select which words a
//! hypothetical streaming aligner could include at each PCM prefix. Compares
//! prefix reruns on the *same waveform* with that full-utterance result.
use reader_align::{SpokenWord, Wav2VecAligner};
use reader_tts::{Phonon, transcript::normalize_with_source_ranges};
use serde_json::{json, Value};
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() < 5 {
        return Err("usage: phonon-prefix-oracle MODEL_DIR ALIGNER_ONNX VOCAB_JSON PCM_DIR TEXT [TEXT ...]".into());
    }
    let voice = Phonon::load(&args[0])?;
    if voice.sample_rate() != 24_000 { return Err("expected 24 kHz".into()); }
    let mut aligner = Wav2VecAligner::load(&args[1], &args[2])?;
    let mut cases = Vec::new();
    std::fs::create_dir_all(&args[3])?;
    for (case_index, text) in args[4..].iter().enumerate() {
        let words: Vec<_> = normalize_with_source_ranges(text)?.into_iter().map(|word| SpokenWord {
            spoken: word.spoken, source: word.source,
        }).collect();
        let start = Instant::now();
        let mut chunks = Vec::new();
        let mut pcm = Vec::new();
        let pcm_path = std::path::Path::new(&args[3]).join(format!("case-{case_index}.f32le"));
        let replay = std::env::var_os("PHONON_PREFIX_REPLAY").is_some();
        if replay {
            let bytes = std::fs::read(&pcm_path)?;
            if bytes.len() % 4 != 0 { return Err("invalid f32le PCM".into()); }
            pcm.extend(bytes.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())));
        } else {
            voice.stream(text, |chunk| {
                pcm.extend_from_slice(chunk);
                if !chunk.is_empty() { chunks.push(json!({"samples": pcm.len(), "elapsed_ms": start.elapsed().as_secs_f64()*1000.})); }
                true
            })?;
            let bytes: Vec<u8> = pcm.iter().flat_map(|sample| sample.to_le_bytes()).collect();
            std::fs::write(&pcm_path, bytes)?;
        }
        let full_started = Instant::now();
        let full = aligner.align_24khz(&pcm, &words)?;
        let full_ms = full_started.elapsed().as_secs_f64()*1000.;
        let mut prefixes: Vec<Value> = Vec::new();
        // Observe 0.5 s increments, keeping the complete emitted waveform
        // unchanged. Selection uses the full result and is unattainable online.
        for end in (12_000..pcm.len()).step_by(12_000) {
            for margin in [0.2_f64, 0.5] {
                let at = end as f64 / 24_000.;
                let count = full.iter().take_while(|word| word.end_seconds <= at - margin).count();
                if count == 0 { continue; }
                let started = Instant::now();
                let result = aligner.align_24khz(&pcm[..end], &words[..count]);
                let ms = started.elapsed().as_secs_f64()*1000.;
                match result {
                    Ok(predicted) => {
                        let deltas: Vec<_> = predicted.iter().zip(&full).map(|(p, f)| {
                            json!({"start_ms": (p.start_seconds-f.start_seconds)*1000., "end_ms": (p.end_seconds-f.end_seconds)*1000.})
                        }).collect();
                        prefixes.push(json!({"prefix_samples":end, "margin_s":margin, "oracle_words":count, "align_ms":ms, "deltas":deltas}));
                    }
                    Err(error) => prefixes.push(json!({"prefix_samples":end, "margin_s":margin, "oracle_words":count, "align_ms":ms, "error":error.to_string()})),
                }
            }
        }
        cases.push(json!({"text":text,"samples":pcm.len(),"pcm_path":pcm_path,"replayed":replay,"chunks":chunks,"full_alignment_ms":full_ms,
            "full_words":full.iter().map(|w|json!({"source":[w.source.start,w.source.end],"start_s":w.start_seconds,"end_s":w.end_seconds})).collect::<Vec<_>>(),"prefixes":prefixes}));
    }
    println!("{}",serde_json::to_string(&json!({"sample_rate":24_000,"oracle":"full_utterance_ctc","cases":cases}))?);
    Ok(())
}
