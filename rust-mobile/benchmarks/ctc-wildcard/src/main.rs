//! Exploratory CTC wildcard; never used by the application.
use ort::{session::Session, value::Tensor};
use reader_audio::alignment::{TokenSpan, align_ctc};
use reader_tts::Phonon;
use serde_json::{Value, json};
use std::{collections::HashMap, error::Error, ops::Range};

fn tokens(
    words: &[&str],
    vocab: &HashMap<String, usize>,
    mask: Option<Range<usize>>,
    star: usize,
) -> Result<(Vec<usize>, Vec<Range<usize>>), Box<dyn Error>> {
    let mut ids = vec![];
    let mut spans: Vec<Range<usize>> = vec![];
    let separator = *vocab.get("|").ok_or("missing separator")?;
    for (i, word) in words.iter().enumerate() {
        if mask
            .as_ref()
            .is_some_and(|range| range.contains(&i) && i != range.start)
        {
            spans.push(spans.last().ok_or("missing star")?.clone());
            continue;
        }
        if i != 0 {
            ids.push(separator);
        }
        let start = ids.len();
        if mask.as_ref().is_some_and(|range| range.start == i) {
            ids.push(star);
        } else {
            for ch in word.chars() {
                if !ch.is_ascii_alphabetic() {
                    return Err("fixture must use ASCII words".into());
                }
                ids.push(
                    *vocab
                        .get(&ch.to_ascii_uppercase().to_string())
                        .ok_or("missing token")?,
                );
            }
        }
        spans.push(start..ids.len());
    }
    Ok((ids, spans))
}

// The production centered 49-tap 24→16 kHz filter, copied here so the
// experiment is independent of production visibility and feature flags.
fn resample(input: &[f32]) -> Vec<f32> {
    let cutoff = 0.30_f64;
    (0..input.len() * 2 / 3)
        .map(|n| {
            let position = n as f64 * 1.5;
            let center = position.floor() as isize;
            let mut value = 0.;
            let mut weight = 0.;
            for i in center - 24..=center + 24 {
                if i < 0 || i as usize >= input.len() {
                    continue;
                }
                let x = position - i as f64;
                if x.abs() > 24. {
                    continue;
                }
                let sinc = if x.abs() < 1e-12 {
                    2. * cutoff
                } else {
                    (2. * std::f64::consts::PI * cutoff * x).sin() / (std::f64::consts::PI * x)
                };
                let window = 0.5 + 0.5 * (std::f64::consts::PI * x / 24.).cos();
                let w = sinc * window;
                value += input[i as usize] as f64 * w;
                weight += w;
            }
            (value / weight.max(1e-12)) as f32
        })
        .collect()
}

fn bounds(aligned: &[TokenSpan], span: &Range<usize>) -> [usize; 2] {
    [
        aligned[span.start].start_frame,
        aligned[span.end - 1].end_frame,
    ]
}

/// Exact greedy decode used only as an experimental fail-closed gate. This is
/// not a calibrated confidence score and cannot prove acoustic correctness.
fn greedy_words(
    scores: &[f32],
    frames: usize,
    width: usize,
    blank: usize,
    vocab: &HashMap<String, usize>,
) -> Result<Vec<(String, [usize; 2])>, Box<dyn Error>> {
    let mut symbols = vec![String::new(); width];
    for (token, &id) in vocab {
        if id < width {
            symbols[id] = token.clone();
        }
    }
    let mut output = vec![];
    let mut current = String::new();
    let mut start = 0;
    let mut end = 0;
    let mut previous = blank;
    for frame in 0..frames {
        let row = &scores[frame * width..(frame + 1) * width];
        let token = row
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .ok_or("empty row")?
            .0;
        if token != blank && token != previous {
            let symbol = &symbols[token];
            if symbol == "|" {
                if !current.is_empty() {
                    output.push((std::mem::take(&mut current), [start, end]));
                }
            } else if symbol.len() == 1
                && symbol.chars().all(|c| c.is_ascii_alphabetic() || c == '\'')
            {
                if current.is_empty() {
                    start = frame;
                }
                current.push_str(&symbol.to_ascii_lowercase());
                end = frame + 1;
            } else {
                // Special/unknown model labels must not accidentally match.
                if current.is_empty() {
                    start = frame;
                }
                current.push('?');
                end = frame + 1;
            }
        }
        previous = token;
    }
    if !current.is_empty() {
        output.push((current, [start, end]));
    }
    Ok(output)
}

fn greedy_gate(
    words: &[&str],
    mask: Range<usize>,
    greedy: &[(String, [usize; 2])],
    partial: &[TokenSpan],
    spans: &[Range<usize>],
) -> bool {
    let known = words.len() - mask.len();
    let Some(skipped) = greedy.len().checked_sub(known) else {
        return false;
    };
    if known < 3 || !(1..=10).contains(&skipped) {
        return false;
    }
    words
        .iter()
        .enumerate()
        .filter(|(i, _)| !mask.contains(i))
        .all(|(i, word)| {
            let j = if i < mask.start {
                i
            } else {
                i + skipped - mask.len()
            };
            let (decoded, acoustic) = &greedy[j];
            let aligned = bounds(partial, &spans[i]);
            decoded.eq_ignore_ascii_case(word)
                && aligned[0] < acoustic[1]
                && acoustic[0] < aligned[1]
        })
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().collect();
    if !(5..=6).contains(&args.len()) {
        return Err(
            "usage: experiment PHONON_DIR CTC_MODEL CTC_VOCAB FIXTURES_JSON [WAV_DIR]".into(),
        );
    }
    if let Some(path) = args.get(5) {
        std::fs::create_dir_all(path)?;
    }
    let phonon = Phonon::load(&args[1])?;
    let vocab: HashMap<String, usize> = serde_json::from_slice(&std::fs::read(&args[3])?)?;
    let blank = *vocab.get("<pad>").ok_or("missing blank")?;
    let fixtures: Vec<Value> = serde_json::from_slice(&std::fs::read(&args[4])?)?;
    let mut session = Session::builder()?
        .with_intra_threads(2)?
        .commit_from_file(&args[2])?;
    let mut output = vec![];
    for fixture in fixtures {
        let text = fixture["text"].as_str().ok_or("text missing")?;
        let synth_text = fixture["synth_text"].as_str().unwrap_or(text);
        let split = fixture["split"].as_str().ok_or("split missing")?;
        let mask = fixture["mask"].as_u64().ok_or("mask missing")? as usize;
        let mask_count = fixture["mask_count"].as_u64().unwrap_or(1) as usize;
        let words: Vec<_> = text.split_whitespace().collect();
        let mask_end = mask.checked_add(mask_count).ok_or("mask overflow")?;
        if mask_count == 0 || mask_end > words.len() {
            return Err("mask outside words".into());
        }
        let masked = mask..mask_end;
        let mut pcm = vec![];
        phonon.stream(synth_text, |chunk| {
            pcm.extend_from_slice(chunk);
            true
        })?;
        if pcm.len() < 600 || pcm.len() > 24_000 * 20 {
            return Err("unexpected audio duration".into());
        }
        let audio_file = if let Some(dir) = args.get(5) {
            let name = format!("case-{:02}.wav", output.len() + 1);
            write_float_wav(&std::path::Path::new(dir).join(&name), &pcm)?;
            Some(name)
        } else {
            None
        };
        let mut samples = resample(&pcm);
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        let variance =
            samples.iter().map(|s| (s - mean).powi(2)).sum::<f32>() / samples.len() as f32;
        if variance < 1e-12 {
            return Err("silent audio".into());
        }
        let scale = (variance + 1e-7).sqrt();
        samples.iter_mut().for_each(|s| *s = (*s - mean) / scale);
        let outputs = session.run(
            ort::inputs!["input_values" => Tensor::from_array(([1usize, samples.len()], samples))?],
        )?;
        let (shape, logits) = outputs["logits"].try_extract_tensor::<f32>()?;
        if shape.len() != 3 || shape[0] != 1 || shape[1] <= 0 || shape[2] <= 0 {
            return Err("bad acoustic shape".into());
        }
        let frames = shape[1] as usize;
        let width = shape[2] as usize;
        let (full_tokens, full_words) = tokens(&words, &vocab, None, width)?;
        let full = align_ctc(logits, frames, width, &full_tokens, blank)?;
        // Appending logsumexp(logits) is equivalent to adding a log-probability
        // zero star emission after log-softmax, as in the TorchAudio tutorial.
        let mut expanded = Vec::with_capacity(frames * (width + 1));
        for row in logits.chunks_exact(width) {
            let max = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            if !max.is_finite() {
                return Err("nonfinite model logits".into());
            }
            let star = max + row.iter().map(|x| (*x - max).exp()).sum::<f32>().ln();
            expanded.extend_from_slice(row);
            expanded.push(star);
        }
        let (partial_tokens, partial_words) = tokens(&words, &vocab, Some(masked.clone()), width)?;
        let partial = align_ctc(&expanded, frames, width + 1, &partial_tokens, blank)?;
        let greedy = greedy_words(logits, frames, width, blank, &vocab)?;
        let passes_greedy_gate =
            greedy_gate(&words, masked.clone(), &greedy, &partial, &partial_words);
        let rows: Vec<_> = words.iter().enumerate().map(|(i, word)| {
            let complete = bounds(&full, &full_words[i]);
            let estimate = bounds(&partial, &partial_words[i]);
            let mut probability = 0f32;
            let mut count = 0usize;
            for token in &full[full_words[i].clone()] {
                for frame in token.start_frame..token.end_frame {
                    let row = &logits[frame * width..(frame + 1) * width];
                    let max = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                    let denom: f32 = row.iter().map(|v| (*v - max).exp()).sum();
                    probability += (row[token.token] - max).exp() / denom;
                    count += 1;
                }
            }
            json!({"word":word,"masked":masked.contains(&i),"full_frames":complete,"partial_frames":estimate,
                "full_mean_token_probability":probability / count.max(1) as f32,
                "start_difference_ms":(estimate[0] as i64 - complete[0] as i64) * 20,
                "end_difference_ms":(estimate[1] as i64 - complete[1] as i64) * 20})
        }).collect();
        output.push(json!({"split":split,"text":text,"synthesis_input":synth_text,"mask":mask,"mask_count":mask_count,"audio_samples":pcm.len(),"audio_file":audio_file,"greedy":greedy,"passes_greedy_gate":passes_greedy_gate,"words":rows}));
        eprintln!("completed {}: {text}", output.len());
    }
    println!(
        "{}",
        serde_json::to_string_pretty(
            &json!({"schema":1,"sample_rate":24000,"frame_ms":20,"cases":output})
        )?
    );
    Ok(())
}

/// IEEE-f32 WAV preserves the actual samples supplied to the acoustic model.
fn write_float_wav(path: &std::path::Path, pcm: &[f32]) -> Result<(), Box<dyn Error>> {
    use std::io::{BufWriter, Write};
    let bytes = u32::try_from(pcm.len().checked_mul(4).ok_or("PCM too large")?)?;
    let mut out = BufWriter::new(std::fs::File::create(path)?);
    out.write_all(b"RIFF")?;
    out.write_all(&bytes.checked_add(36).ok_or("PCM too large")?.to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    out.write_all(&3u16.to_le_bytes())?; // IEEE float
    out.write_all(&1u16.to_le_bytes())?;
    out.write_all(&24_000u32.to_le_bytes())?;
    out.write_all(&96_000u32.to_le_bytes())?;
    out.write_all(&4u16.to_le_bytes())?;
    out.write_all(&32u16.to_le_bytes())?;
    out.write_all(b"data")?;
    out.write_all(&bytes.to_le_bytes())?;
    for sample in pcm {
        out.write_all(&sample.to_le_bytes())?;
    }
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(start: usize, end: usize) -> TokenSpan {
        TokenSpan {
            token: 1,
            start_frame: start,
            end_frame: end,
        }
    }

    #[test]
    fn gate_requires_exact_known_words_and_temporal_overlap() {
        let words = ["we", "found", "seven", "birds", "today"];
        let spans = [0..1, 1..2, 2..3, 3..4, 4..5];
        let partial = [
            token(0, 2),
            token(2, 4),
            token(4, 7),
            token(7, 9),
            token(9, 11),
        ];
        let mut greedy = vec![
            ("we".into(), [0, 2]),
            ("found".into(), [2, 4]),
            ("seven".into(), [4, 7]),
            ("birds".into(), [7, 9]),
            ("today".into(), [9, 11]),
        ];
        assert!(greedy_gate(&words, 2..3, &greedy, &partial, &spans));
        greedy[1].0 = "founder".into();
        assert!(!greedy_gate(&words, 2..3, &greedy, &partial, &spans));
        greedy[1].0 = "found".into();
        greedy[3].1 = [12, 13];
        assert!(!greedy_gate(&words, 2..3, &greedy, &partial, &spans));
    }

    #[test]
    fn gate_rejects_missing_unknown_and_short_context() {
        let partial = [token(0, 1), token(1, 2), token(2, 3)];
        let words = ["a", "number", "here"];
        let spans = [0..1, 1..2, 2..3];
        let greedy = vec![
            ("a".into(), [0, 1]),
            ("one".into(), [1, 2]),
            ("here".into(), [2, 3]),
        ];
        assert!(!greedy_gate(&words, 1..2, &greedy, &partial, &spans));
    }

    #[test]
    fn one_wildcard_can_cover_multiple_spoken_words() {
        let vocab = HashMap::from([
            ("|".to_string(), 1),
            ("A".to_string(), 2),
            ("Z".to_string(), 3),
        ]);
        let words = ["a", "twenty", "one", "z"];
        let (ids, spans) = tokens(&words, &vocab, Some(1..3), 4).unwrap();
        assert_eq!(ids, [2, 1, 4, 1, 3]);
        assert_eq!(spans, [0..1, 2..3, 2..3, 4..5]);
        let partial = [
            token(0, 1),
            token(1, 2),
            token(2, 6),
            token(6, 7),
            token(7, 8),
        ];
        let greedy = vec![
            ("a".into(), [0, 1]),
            ("twenty".into(), [2, 4]),
            ("one".into(), [4, 6]),
            ("z".into(), [7, 8]),
        ];
        // Two known words are deliberately below the three-word safety floor.
        assert!(!greedy_gate(&words, 1..3, &greedy, &partial, &spans));
    }
}
