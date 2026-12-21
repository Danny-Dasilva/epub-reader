//! Fixed-PCM provider experiment. Never used by the reader.
use ort::{ep, session::Session, value::Tensor};
use reader_audio::{alignment::align_ctc, ctc_preprocess::preprocess_24khz};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{collections::HashMap, error::Error, fs, num::NonZeroUsize, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 5 || !matches!(args[3].as_str(), "cpu" | "xnnpack") {
        return Err("usage: ctc-ep-probe MODEL VOCAB PCM_F32LE cpu|xnnpack OUTPUT_LOGITS".into());
    }
    let bytes = fs::read(&args[2])?;
    if bytes.len() % 4 != 0 { return Err("partial float".into()); }
    let pcm: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    let samples = preprocess_24khz(&pcm)?;
    let vocab: HashMap<String, usize> = serde_json::from_slice(&fs::read(&args[1])?)?;
    let mut tokens = Vec::new();
    let mut spans = Vec::new();
    for (i, word) in ["THE", "LIGHTHOUSE", "SHINES", "BRIGHTLY"].iter().enumerate() {
        if i != 0 { tokens.push(*vocab.get("|").ok_or("missing separator")?); }
        let start = tokens.len();
        for c in word.chars() { tokens.push(*vocab.get(&c.to_string()).ok_or("missing letter")?); }
        spans.push(start..tokens.len());
    }
    let now = Instant::now();
    // Verbose placement logs are retained separately from the JSON. They are
    // needed to distinguish provider registration from actual node use.
    let mut builder = Session::builder()?.with_log_level(ort::logging::LogLevel::Verbose)?;
    if args[3] == "cpu" {
        builder = builder.with_intra_threads(2)?;
    } else {
        // Fail rather than silently measuring a session when registration is
        // unavailable. Registration alone does not prove any node used it.
        builder = builder.with_intra_threads(1)?.with_intra_op_spinning(false)?
            .with_execution_providers([ep::XNNPACK::default()
                .with_intra_op_num_threads(NonZeroUsize::new(2).unwrap())
                .build().error_on_failure()])?;
    }
    let mut session = builder.commit_from_file(&args[0])?;
    let load_ms = now.elapsed().as_secs_f64()*1000.;
    let mut runs = Vec::new();
    for run in 0..3 {
        let input = Tensor::from_array(([1usize, samples.len()], samples.clone()))?;
        let now = Instant::now();
        let outputs = session.run(ort::inputs!["input_values" => input])?;
        let elapsed_ms = now.elapsed().as_secs_f64()*1000.;
        let (shape, logits) = outputs["logits"].try_extract_tensor::<f32>()?;
        if shape.len() != 3 || shape[0] != 1 || shape[1] <= 0 || shape[2] <= 0
            || logits.iter().any(|v| !v.is_finite()) { return Err("invalid logits".into()); }
        let mut raw = Vec::with_capacity(logits.len()*4);
        for value in logits { raw.extend_from_slice(&value.to_le_bytes()); }
        let aligned = align_ctc(logits, shape[1] as usize, shape[2] as usize, &tokens, *vocab.get("<pad>").ok_or("missing pad")?)?;
        let ranges: Vec<_> = spans.iter().map(|span| [aligned[span.start].start_frame, aligned[span.end-1].end_frame]).collect();
        let hash = format!("{:x}", Sha256::digest(&raw));
        if run == 0 { fs::write(&args[4], &raw)?; }
        runs.push(json!({"inference_ms":elapsed_ms, "logits_sha256":hash, "word_frame_ranges":ranges}));
    }
    println!("{}",serde_json::to_string_pretty(&json!({"provider_requested":args[3],"provider_registration_required":args[3]=="xnnpack","load_ms":load_ms,"pcm_sha256":format!("{:x}",Sha256::digest(&bytes)),"pcm_samples":pcm.len(),"runs":runs}))?);
    Ok(())
}
