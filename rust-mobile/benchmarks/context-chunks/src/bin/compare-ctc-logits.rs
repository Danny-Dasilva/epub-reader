//! Apply the same Rust CTC decoder to native and browser logits.
use reader_audio::alignment::align_ctc;
use std::{collections::HashMap, error::Error, fs, ops::Range};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 4 { return Err("usage: compare-ctc-logits VOCAB NATIVE_F32 BROWSER_F32 TRANSCRIPT".into()); }
    let vocab: HashMap<String, usize> = serde_json::from_slice(&fs::read(&args[0])?)?;
    let mut tokens = Vec::new();
    let mut spans: Vec<Range<usize>> = Vec::new();
    for (index, word) in args[3].split_whitespace().enumerate() {
        if index > 0 { tokens.push(vocab["|"]); }
        let start = tokens.len();
        for character in word.chars() {
            tokens.push(*vocab.get(&character.to_ascii_uppercase().to_string()).ok_or("unsupported transcript")?);
        }
        if tokens.len() == start { return Err("empty word".into()); }
        spans.push(start..tokens.len());
    }
    let mut results = Vec::new();
    for path in [&args[1], &args[2]] {
        let bytes = fs::read(path)?;
        if bytes.len() % 4 != 0 { return Err("invalid float file".into()); }
        let scores: Vec<_> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0],b[1],b[2],b[3]])).collect();
        let width = vocab.len();
        if scores.len() % width != 0 { return Err("invalid logit shape".into()); }
        let aligned = align_ctc(&scores, scores.len()/width, width, &tokens, vocab["<pad>"])?;
        results.push(spans.iter().map(|span| [aligned[span.start].start_frame, aligned[span.end-1].end_frame]).collect::<Vec<_>>());
    }
    println!("{}", serde_json::to_string_pretty(&serde_json::json!({"native_frames":results[0], "browser_frames":results[1], "identical":results[0] == results[1], "hop_ms":20}))?);
    Ok(())
}
