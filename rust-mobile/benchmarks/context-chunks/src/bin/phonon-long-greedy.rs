//! Host-only diagnostic: compare unforced greedy CTC words against the
//! supplied transcript. Neither is an independent acoustic reference.
use reader_align::{SpokenWord, Wav2VecAligner, windowed_experiment};
use serde_json::{Value, json};
use std::{collections::HashMap, error::Error};

fn greedy(
    scores: &[f32],
    width: usize,
    vocab: &HashMap<String, usize>,
) -> Result<Vec<String>, Box<dyn Error>> {
    if width == 0 || scores.len() % width != 0 || scores.iter().any(|s| !s.is_finite()) {
        return Err("invalid scores".into());
    }
    let blank = *vocab.get("<pad>").ok_or("missing blank")?;
    let mut symbols = vec![None; width];
    for (symbol, &id) in vocab {
        if id >= width || symbols[id].replace(symbol.as_str()).is_some() {
            return Err("invalid vocabulary".into());
        }
    }
    let mut words = Vec::new();
    let mut word = String::new();
    let mut prev = blank;
    for row in scores.chunks_exact(width) {
        // Explicit tie order matches the retained wildcard diagnostic.
        let token = row
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .ok_or("empty frame")?
            .0;
        if token != blank && token != prev {
            let symbol = symbols[token].ok_or("missing vocabulary symbol")?;
            if symbol == "|" {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            } else if symbol.len() == 1
                && symbol.chars().all(|c| c.is_ascii_alphabetic() || c == '\'')
            {
                word.push_str(&symbol.to_ascii_lowercase());
            } else {
                word.push('?');
            }
        }
        prev = token;
    }
    if !word.is_empty() {
        words.push(word);
    }
    Ok(words)
}

fn edit_distance(expected: &[String], decoded: &[String]) -> usize {
    let mut previous: Vec<usize> = (0..=decoded.len()).collect();
    for (i, left) in expected.iter().enumerate() {
        let mut current = vec![i + 1; decoded.len() + 1];
        for (j, right) in decoded.iter().enumerate() {
            current[j + 1] = (previous[j + 1] + 1)
                .min(current[j] + 1)
                .min(previous[j] + usize::from(left != right));
        }
        previous = current;
    }
    previous[decoded.len()]
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 5 {
        return Err(
            "usage: phonon-long-greedy MODEL VOCAB PCM_F32LE RESULT_JSON CASE_OR_REPEATED".into(),
        );
    }
    let input: Value = serde_json::from_slice(&std::fs::read(&args[3])?)?;
    let repeated = args[4] == "repeated";
    let case = if repeated {
        &input
    } else {
        &input["cases"][args[4].parse::<usize>()?]
    };
    let entries = case["words"].as_array().ok_or("invalid source words")?;
    let words: Vec<SpokenWord> = entries
        .iter()
        .map(|entry| {
            let text = entry[if repeated { "word" } else { "spoken" }]
                .as_str()
                .ok_or("invalid spoken word")?;
            let start = entry["source"][0].as_u64().ok_or("invalid source start")? as usize;
            let end = entry["source"][1].as_u64().ok_or("invalid source end")? as usize;
            if start >= end {
                return Err("invalid source range");
            }
            Ok(SpokenWord {
                spoken: text.into(),
                source: start..end,
            })
        })
        .collect::<Result<_, &str>>()?;
    if words.is_empty() {
        return Err("empty transcript".into());
    }
    let bytes = std::fs::read(&args[2])?;
    if bytes.len() % 4 != 0 || bytes.len() > 24_000 * 40 * 4 {
        return Err("invalid PCM bytes".into());
    }
    let pcm: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    if case["samples"].as_u64() != Some(pcm.len() as u64) {
        return Err("PCM frame mismatch".into());
    }
    let vocab: HashMap<String, usize> = serde_json::from_slice(&std::fs::read(&args[1])?)?;
    let mut aligner = Wav2VecAligner::load(&args[0], &args[1])?;
    let expected: Vec<String> = words.iter().map(|w| w.spoken.to_lowercase()).collect();
    let mut results = Vec::new();
    for windowed in [false, true] {
        let output = if windowed {
            windowed_experiment::run(&mut aligner, &pcm, &words, true, || false)?
        } else {
            windowed_experiment::run_full_up_to_40_seconds(&mut aligner, &pcm, &words, || false)?
        };
        let decoded = greedy(&output.scores, output.vocab, &vocab)?;
        let edits = edit_distance(&expected, &decoded);
        results.push(json!({"mode":if windowed {"window"} else {"full"}, "decoded":decoded,
            "decoded_words":decoded.len(), "word_edit_distance":edits, "reference_words":expected.len()}));
    }
    println!(
        "{}",
        json!({"input_pcm":args[2], "samples":pcm.len(), "expected":expected, "results":results,
        "limitations":"Greedy CTC and forced transcript are model-derived, not human acoustic labels."})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ctc_collapses_repetitions_but_blank_allows_same_letter_again() {
        let v = HashMap::from([("<pad>".into(), 0), ("A".into(), 1), ("|".into(), 2)]);
        let frame = |token| {
            (0..3)
                .map(move |i| if i == token { 1. } else { 0. })
                .collect::<Vec<f32>>()
        };
        let scores: Vec<f32> = [1, 1, 0, 1, 2, 1].into_iter().flat_map(frame).collect();
        assert_eq!(greedy(&scores, 3, &v).unwrap(), ["aa", "a"]);
    }
    #[test]
    fn distance_counts_insertions_deletions_and_substitutions() {
        let words = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert_eq!(edit_distance(&words("a b c"), &words("a x c d")), 2);
        assert_eq!(edit_distance(&words("a b"), &[]), 2);
    }
}
