//! Compare model-reported word timings with the independent CTC aligner.
//!
//! cargo run --release -p reader-tts --example word_timing MESM_DIR PARADEE_DIR ALIGNER_DIR COUNT BOOK.epub...
use reader_tts::model_timing::SpokenAudio;
use std::{path::Path, time::Instant};

const RATE: f64 = 24_000.;

fn quantile(values: &[f64], q: f64) -> f64 {
    values.get(((values.len().saturating_sub(1)) as f64 * q).round() as usize).copied().unwrap_or(f64::NAN)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mesm, paradee, align, count, books @ ..] = &args[..] else {
        return Err("usage: word_timing MESM_DIR PARADEE_DIR ALIGNER_DIR COUNT BOOK.epub...".into());
    };
    let (paradee, count) = (Path::new(paradee), count.parse::<usize>()?);
    let mut sentences = Vec::new();
    for book in books {
        let book = reader_epub::parse_epub(&std::fs::read(book)?)?;
        let all: Vec<&str> = book.chapters.iter().flat_map(|chapter| chapter.sentences.iter().map(|sentence| sentence.text.as_str()))
            .filter(|text| !reader_tts::paradee::is_nonverbal(text)).collect();
        let step = (all.len() / (count / books.len()).max(1)).max(1);
        sentences.extend(all.into_iter().step_by(step).map(str::to_owned));
    }
    let mut aligner = reader_align::Wav2VecAligner::load(Path::new(align).join("model_int8.onnx"), Path::new(align).join("vocab.json"))?;
    let mut baseline = reader_tts::Paradee::load(paradee)?;
    type Speak<'a> = Box<dyn FnMut(&str) -> Result<SpokenAudio, Box<dyn std::error::Error>> + 'a>;
    let mut engines: Vec<(&str, Speak)> = vec![("paradee", Box::new(|text| baseline.synthesize(text, 1.0)))];
    for speaker in reader_tts::mesm::SPEAKERS {
        let mut tts = reader_tts::mesm::Mesm::load(Path::new(mesm), speaker, paradee)?;
        engines.push((speaker.id, Box::new(move |text| tts.synthesize(text, 1.0))));
    }
    for (name, mut speak) in engines {
        let (mut starts, mut ends, mut worst) = (Vec::new(), Vec::new(), Vec::new());
        let (mut compared, mut different, mut untimed, mut failed) = (0, 0, 0, 0);
        let (mut speech_ms, mut align_ms) = (0., 0.);
        for text in &sentences {
            let started = Instant::now();
            let speech = speak(text)?;
            speech_ms += started.elapsed().as_secs_f64() * 1e3;
            if speech.words.is_empty() { untimed += 1; continue; }
            for pair in speech.words.windows(2) {
                assert!(pair[0].samples.end <= pair[1].samples.start && pair[0].source_bytes.end <= pair[1].source_bytes.start, "{text}");
            }
            for word in &speech.words {
                assert!(word.samples.start < word.samples.end && word.samples.end <= speech.pcm.len(), "{text}");
                assert!(reader_tts::leokani::is_grapheme_range(text, &word.source_bytes), "{text}");
            }
            let Ok(words) = reader_tts::paradee::spoken_words(text) else { failed += 1; continue; };
            let words: Vec<_> = words.into_iter().map(|word| reader_align::SpokenWord { spoken: word.spoken, source: word.source }).collect();
            let started = Instant::now();
            let Ok(aligned) = aligner.align_24khz(&speech.pcm, &words).and_then(|words| reader_align::merge_display_intervals(&words)) else {
                failed += 1; continue;
            };
            align_ms += started.elapsed().as_secs_f64() * 1e3;
            compared += 1;
            let mut unmatched = Vec::new();
            for word in &aligned {
                let Some(own) = speech.words.iter().find(|own| own.source_bytes == word.source) else {
                    unmatched.push(&text[word.source.clone()]); continue;
                };
                let start = own.samples.start as f64 / RATE - word.start_seconds;
                starts.push(start * 1e3);
                ends.push((own.samples.end as f64 / RATE - word.end_seconds) * 1e3);
                worst.push((start.abs() * 1e3, text[word.source.clone()].to_owned(), text.clone()));
            }
            if !unmatched.is_empty() || aligned.len() != speech.words.len() {
                different += 1;
                if different <= 12 {
                    let own: Vec<&str> = speech.words.iter().map(|word| &text[word.source_bytes.clone()]).filter(|word|
                        !aligned.iter().any(|other| &&text[other.source.clone()] == word)).collect();
                    println!("  {name} words differ: aligner {unmatched:?} model {own:?}");
                }
            }
        }
        println!("{name}: {} sentences, {compared} compared, {untimed} untimed, {failed} not alignable, {different} with different words, speech {speech_ms:.0} ms, aligner {align_ms:.0} ms", sentences.len());
        for (label, values) in [("start", &mut starts), ("end", &mut ends)] {
            values.sort_by(f64::total_cmp);
            let mut size: Vec<f64> = values.iter().map(|v| v.abs()).collect();
            size.sort_by(f64::total_cmp);
            println!("  {label}: n={} bias {:.0} ms, |error| median {:.0}, p90 {:.0}, p99 {:.0}, max {:.0} ms", values.len(),
                quantile(values, 0.5), quantile(&size, 0.5), quantile(&size, 0.9), quantile(&size, 0.99), quantile(&size, 1.));
        }
        worst.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (error, word, text) in worst.iter().take(20) {
            println!("  worst {error:.0} ms {word:?} in {:?}", text.chars().take(110).collect::<String>());
        }
    }
    Ok(())
}
