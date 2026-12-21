//! Fresh-process resource comparison for retained Phonon PCM. Neither CTC
//! alignment is acoustic ground truth; this does not run the voice model.
use reader_align::{SpokenWord, Wav2VecAligner, windowed_experiment};
use serde_json::{Value, json};
use std::{error::Error, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 6 {
        return Err("usage: phonon-window-rss full|window MODEL VOCAB PCM_F32LE RESULT_JSON CASE".into());
    }
    if args[0] != "full" && args[0] != "window" { return Err("invalid mode".into()); }
    let case_index: usize = args[5].parse()?;
    let result: Value = serde_json::from_slice(&std::fs::read(&args[4])?)?;
    let case = &result["cases"][case_index];
    let entries = case["words"].as_array().ok_or("invalid source words")?;
    let words: Vec<SpokenWord> = entries.iter().map(|entry| {
        let text = entry["spoken"].as_str().ok_or("invalid spoken word")?;
        let start = entry["source"][0].as_u64().ok_or("invalid source start")? as usize;
        let end = entry["source"][1].as_u64().ok_or("invalid source end")? as usize;
        if start >= end { return Err("invalid source range"); }
        Ok(SpokenWord { spoken: text.into(), source: start..end })
    }).collect::<Result<_, &str>>()?;
    let bytes = std::fs::read(&args[3])?;
    if bytes.len() % 4 != 0 || bytes.len() > 24_000 * 60 * 4 { return Err("invalid PCM bytes".into()); }
    let pcm: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect();
    if case["samples"].as_u64() != Some(pcm.len() as u64) { return Err("PCM frame mismatch".into()); }
    let load = Instant::now();
    let mut aligner = Wav2VecAligner::load(&args[1], &args[2])?;
    let load_ms = load.elapsed().as_secs_f64() * 1_000.;
    let start = Instant::now();
    let aligned = if args[0] == "full" {
        windowed_experiment::run_full_up_to_40_seconds(&mut aligner, &pcm, &words, || false)?
    } else {
        windowed_experiment::run(&mut aligner, &pcm, &words, true, || false)?
    };
    let align_ms = start.elapsed().as_secs_f64() * 1_000.;
    if aligned.words.len() != entries.len() { return Err("word count mismatch".into()); }
    let (start_key, end_key) = if args[0] == "full" { ("full_start", "full_end") } else { ("window_start", "window_end") };
    let matches = aligned.words.iter().zip(entries).all(|(word, entry)| {
        entry[start_key].as_f64() == Some(word.start_seconds) && entry[end_key].as_f64() == Some(word.end_seconds)
    });
    println!("{}", json!({"mode":args[0],"case":case_index,"pcm_frames":pcm.len(),"word_count":aligned.words.len(),"acoustic_frames":aligned.frames,"vocab":aligned.vocab,"load_ms":load_ms,"align_ms":align_ms,"matches_recorded_boundaries":matches}));
    if !matches { return Err("alignment boundaries differ from recorded comparison".into()); }
    Ok(())
}
