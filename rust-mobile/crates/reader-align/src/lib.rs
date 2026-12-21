//! Offline English CTC forced alignment for short generated audio chunks.
//!
//! The caller must supply the words *actually spoken* by the TTS frontend and
//! their source ranges. Numeric expansions can map several words to one range.
//! Durations are acoustic-model estimates, not guaranteed word boundaries.
use ort::{session::Session, value::Tensor};
#[cfg(test)]
use reader_audio::alignment::align_ctc;
#[cfg(test)]
use reader_audio::ctc_preprocess::downsample_24_to_16;
use std::{collections::HashMap, error::Error, ops::Range, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const RATE: usize = 16_000;
const STRIDE: usize = 320;

#[derive(Clone, Debug)]
pub struct SpokenWord {
    /// English word as spoken, after TTS normalization (letters and apostrophe).
    pub spoken: String,
    /// Half-open UTF-8 byte range of this word's source in the displayed text.
    pub source: Range<usize>,
}

#[derive(Clone, Debug)]
pub struct WordAlignment {
    pub source: Range<usize>,
    pub start_seconds: f64,
    pub end_seconds: f64,
    /// Mean probability of assigned character-token frames; a diagnostic, not
    /// a calibrated probability that the word boundaries are correct.
    pub mean_token_probability: f32,
}

/// Display interval for one source range, possibly spoken as several words.
#[derive(Clone, Debug, PartialEq)]
pub struct DisplayWordAlignment {
    pub source: Range<usize>,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

/// Merge adjacent spoken words that refer to the exact same displayed source.
/// This keeps a number or abbreviation highlighted through its spoken
/// expansion, including CTC blank gaps between its words. Distinct source
/// ranges are never merged. Boundaries remain acoustic-model estimates.
pub fn merge_display_intervals(words: &[WordAlignment]) -> Result<Vec<DisplayWordAlignment>> {
    let duration = words.last().ok_or("empty alignment")?.end_seconds;
    validate_alignment(words, duration)?;
    let mut result: Vec<DisplayWordAlignment> = Vec::new();
    for word in words {
        if word.source.is_empty() {
            return Err("empty source range".into());
        }
        if let Some(previous) = result.last_mut() {
            if word.source == previous.source {
                previous.end_seconds = word.end_seconds;
                continue;
            }
            if word.source.start < previous.source.end {
                return Err("unordered or overlapping source ranges".into());
            }
        }
        result.push(DisplayWordAlignment {
            source: word.source.clone(),
            start_seconds: word.start_seconds,
            end_seconds: word.end_seconds,
        });
    }
    Ok(result)
}

pub struct Wav2VecAligner {
    session: Session,
    vocab: HashMap<String, usize>,
    blank: usize,
}

impl Wav2VecAligner {
    pub fn load(model: impl AsRef<Path>, vocab: impl AsRef<Path>) -> Result<Self> {
        Self::load_with_threads(model, vocab, 2)
    }

    /// Load with an explicit CPU intra-op thread count for controlled testing.
    /// The default remains two; callers should select a different count only
    /// after measuring it on their target device and workload.
    pub fn load_with_threads(
        model: impl AsRef<Path>,
        vocab: impl AsRef<Path>,
        threads: usize,
    ) -> Result<Self> {
        if threads == 0 {
            return Err("intra-op thread count must be positive".into());
        }
        let vocab: HashMap<String, usize> = serde_json::from_slice(&std::fs::read(vocab)?)?;
        let blank = *vocab.get("<pad>").ok_or("missing CTC blank token")?;
        if !vocab.contains_key("|") {
            return Err("missing CTC word separator".into());
        }
        let session = Session::builder()?
            .with_intra_threads(threads)?
            .commit_from_file(model)?;
        Ok(Self {
            session,
            vocab,
            blank,
        })
    }

    /// Align 24 kHz mono PCM from a synthesized phrase. Bounded to 20 seconds;
    /// longer audio should be aligned as independently synthesized chunks.
    pub fn align_24khz(&mut self, pcm: &[f32], words: &[SpokenWord]) -> Result<Vec<WordAlignment>> {
        if pcm.len() < 600 || pcm.len() > 24_000 * 20 || pcm.iter().any(|s| !s.is_finite()) {
            return Err("expected finite 24 kHz PCM of 25 ms to 20 seconds".into());
        }
        let (tokens, spans) = tokenize(words, &self.vocab)?;
        let samples = reader_audio::ctc_preprocess::preprocess_24khz(pcm)?;
        let input = Tensor::from_array(([1usize, samples.len()], samples))?;
        let outputs = self.session.run(ort::inputs!["input_values" => input])?;
        let (shape, scores) = outputs.get("logits")
            .ok_or("acoustic model did not return logits")?
            .try_extract_tensor::<f32>()?;
        if shape.len() != 3 || shape[0] != 1 || shape[1] <= 0 || shape[2] <= 0 {
            return Err("unexpected acoustic model output shape".into());
        }
        scores_to_words(
            scores,
            shape[1] as usize,
            shape[2] as usize,
            &tokens,
            spans,
            words,
            self.blank,
            pcm.len(),
        )
    }
}

fn scores_to_words(
    scores: &[f32],
    frames: usize,
    vocab_size: usize,
    tokens: &[usize],
    spans: Vec<Range<usize>>,
    words: &[SpokenWord],
    blank: usize,
    pcm_len: usize,
) -> Result<Vec<WordAlignment>> {
    scores_to_words_cancellable(scores, frames, vocab_size, tokens, spans, words, blank, pcm_len, || false)
}

fn scores_to_words_cancellable(
    scores: &[f32],
    frames: usize,
    vocab_size: usize,
    tokens: &[usize],
    spans: Vec<Range<usize>>,
    words: &[SpokenWord],
    blank: usize,
    pcm_len: usize,
    mut cancelled: impl FnMut() -> bool,
) -> Result<Vec<WordAlignment>> {
    let aligned = reader_audio::alignment::align_ctc_cancellable(scores, frames, vocab_size, tokens, blank, &mut cancelled)?;
    let duration = pcm_len as f64 / 24_000.;
    let result: Vec<_> = spans
        .into_iter()
        .zip(words)
        .map(|(span, word)| -> Result<WordAlignment> {
            if cancelled() { return Err("alignment cancelled".into()); }
            let mut probability = 0.;
            let mut count = 0;
            for token in &aligned[span.clone()] {
                for frame in token.start_frame..token.end_frame {
                    if frame % 64 == 0 && cancelled() { return Err("alignment cancelled".into()); }
                    let row = &scores[frame * vocab_size..(frame + 1) * vocab_size];
                    let max = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                    let denominator: f32 = row.iter().map(|value| (*value - max).exp()).sum();
                    probability += (row[token.token] - max).exp() / denominator;
                    count += 1;
                }
            }
            Ok(WordAlignment {
                source: word.source.clone(),
                start_seconds: ((aligned[span.start].start_frame * STRIDE) as f64 / RATE as f64)
                    .min(duration),
                end_seconds: ((aligned[span.end - 1].end_frame * STRIDE) as f64 / RATE as f64)
                    .min(duration),
                mean_token_probability: probability / count.max(1) as f32,
            })
        })
        .collect::<Result<_>>()?;
    if cancelled() { return Err("alignment cancelled".into()); }
    validate_alignment(&result, duration)?;
    Ok(result)
}

/// Reject malformed intervals instead of handing impossible highlights to
/// callers. This is a structural check, not acoustic confidence or proof.
fn validate_alignment(words: &[WordAlignment], duration: f64) -> Result<()> {
    if !duration.is_finite() || duration <= 0. || words.is_empty() {
        return Err("invalid aligned duration or empty alignment".into());
    }
    let mut last_end = 0.;
    for word in words {
        if !word.start_seconds.is_finite()
            || !word.end_seconds.is_finite()
            || word.start_seconds < last_end
            || word.start_seconds >= word.end_seconds
            || word.end_seconds > duration
            || !word.mean_token_probability.is_finite()
            || !(0. ..=1.).contains(&word.mean_token_probability)
        {
            return Err("invalid aligned word interval".into());
        }
        last_end = word.end_seconds;
    }
    Ok(())
}

fn tokenize(
    words: &[SpokenWord],
    vocab: &HashMap<String, usize>,
) -> Result<(Vec<usize>, Vec<Range<usize>>)> {
    if words.is_empty() {
        return Err("empty spoken transcript".into());
    }
    let separator = *vocab.get("|").ok_or("missing word separator")?;
    let mut tokens = Vec::new();
    let mut spans = Vec::new();
    for (index, word) in words.iter().enumerate() {
        if word.source.start >= word.source.end || word.spoken.is_empty() {
            return Err("invalid spoken word".into());
        }
        if index > 0 {
            let previous = &words[index - 1].source;
            if word.source != *previous && word.source.start < previous.end {
                return Err("unordered or partially overlapping source word ranges".into());
            }
        }
        if index > 0 {
            tokens.push(separator);
        }
        let start = tokens.len();
        for ch in word.spoken.chars() {
            if !ch.is_ascii_alphabetic() && ch != '\'' {
                return Err(format!(
                    "unsupported spoken word {:?}; normalize before alignment",
                    word.spoken
                )
                .into());
            }
            tokens.push(
                *vocab
                    .get(&ch.to_ascii_uppercase().to_string())
                    .ok_or("character missing from CTC vocabulary")?,
            );
        }
        spans.push(start..tokens.len());
    }
    Ok((tokens, spans))
}

// Windowed-sinc anti-alias filter at 7.2 kHz, centered interpolation, avoiding
// the timing shift that comes from a causal streaming filter's group delay.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a provisioned ONNX Runtime dynamic library"]
    fn incompatible_model_missing_logits_returns_error_without_panic() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let mut aligner = Wav2VecAligner::load(
            fixture.join("missing-logits.onnx"),
            fixture.join("minimal-vocab.json"),
        ).expect("minimal identity model should load");
        let pcm: Vec<_> = (0..2_400).map(|index| (index as f32 * 0.1).sin() * 0.1).collect();
        let words = [SpokenWord { spoken: "a".into(), source: 0..1 }];
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            aligner.align_24khz(&pcm, &words)
        }));
        let error = result.expect("incompatible model must not panic").unwrap_err();
        assert_eq!(error.to_string(), "acoustic model did not return logits");
        #[cfg(feature = "windowed-experiment")]
        for windowed in [false, true] {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                super::windowed_experiment::run(&mut aligner, &pcm, &words, windowed, || false)
            }));
            let error = result.expect("experimental alignment must not panic").unwrap_err();
            assert_eq!(error.to_string(), "acoustic model did not return logits");
        }
    }

    #[test]
    #[ignore = "requires a provisioned acoustic model, PCM and ONNX Runtime"]
    fn real_model_returns_bounded_word_intervals() {
        let model = std::env::var("ALIGN_PROFILE_MODEL").expect("ALIGN_PROFILE_MODEL");
        let vocab = std::env::var("ALIGN_PROFILE_VOCAB").expect("ALIGN_PROFILE_VOCAB");
        let raw = std::fs::read(std::env::var("ALIGN_PROFILE_PCM").expect("ALIGN_PROFILE_PCM")).unwrap();
        assert_eq!(raw.len() % 4, 0);
        let pcm: Vec<_> = raw.chunks_exact(4)
            .map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap())).collect();
        let words = [("the", 0..3), ("lighthouse", 4..14), ("shines", 15..21), ("brightly", 22..30)]
            .into_iter().map(|(spoken, source)| SpokenWord { spoken: spoken.into(), source }).collect::<Vec<_>>();
        let mut aligner = Wav2VecAligner::load(model, vocab).unwrap();
        let aligned = aligner.align_24khz(&pcm, &words).unwrap();
        assert_eq!(aligned.len(), words.len());
        for (alignment, word) in aligned.iter().zip(&words) {
            assert_eq!(alignment.source, word.source);
            assert!(alignment.start_seconds >= 0. && alignment.start_seconds < alignment.end_seconds);
            assert!(alignment.end_seconds <= pcm.len() as f64 / 24_000.);
        }
    }

    #[test]
    fn cancellation_during_word_conversion_returns_no_partial_alignment() {
        let scores = [-9., 0., -9., 0., -9., 0., -9., 0., -9., 0.];
        let words = [SpokenWord { spoken: "a".into(), source: 0..1 }];
        let expected = scores_to_words(&scores, 5, 2, &[1], vec![0..1], &words, 0, 2400).unwrap();
        let actual = scores_to_words_cancellable(&scores, 5, 2, &[1], vec![0..1], &words, 0, 2400, || false).unwrap();
        assert_eq!((expected[0].start_seconds, expected[0].end_seconds), (actual[0].start_seconds, actual[0].end_seconds));
        let mut checks = 0;
        let error = scores_to_words_cancellable(&scores, 5, 2, &[1], vec![0..1], &words, 0, 2400, || {
            checks += 1;
            checks == 5
        }).unwrap_err();
        assert_eq!(error.to_string(), "alignment cancelled");
    }

    // Independent direct implementation of the original filter, retained to
    // catch phase, padding or edge-normalization shifts in the optimized path.
    fn direct_resample(input: &[f32]) -> Vec<f32> {
        let cutoff = 0.30_f64;
        (0..input.len() * 2 / 3)
            .map(|n| {
                let position = n as f64 * 1.5;
                let center = position.floor() as isize;
                let mut value = 0.;
                let mut weight = 0.;
                for i in center - 24..=center + 24 {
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
                    if i >= 0 && (i as usize) < input.len() {
                        value += input[i as usize] as f64 * w;
                        weight += w;
                    }
                }
                (value / weight.max(1e-12)) as f32
            })
            .collect()
    }

    #[test]
    fn polyphase_matches_direct_filter_for_edges_and_both_phases() {
        for len in [0, 1, 2, 3, 5, 23, 24, 25, 26, 47, 48, 49, 50, 101, 2400] {
            let input: Vec<f32> = (0..len)
                .map(|i| ((i as f64 * 1.17).sin() * 0.7 + (i as f64 * 0.09).cos() * 0.2) as f32)
                .collect();
            assert_eq!(
                downsample_24_to_16(&input),
                direct_resample(&input),
                "len={len}"
            );
        }
    }

    #[test]
    #[ignore = "manual host microbenchmark, not a physical Android measurement"]
    fn benchmark_resampling_against_direct_filter() {
        use std::{hint::black_box, time::Instant};
        let input: Vec<f32> = (0..24_000 * 5).map(|i| (i as f32 * 0.023).sin()).collect();
        assert_eq!(downsample_24_to_16(&input), direct_resample(&input));
        let mut direct_times = Vec::new();
        let mut optimized_times = Vec::new();
        for _ in 0..5 {
            let start = Instant::now();
            black_box(direct_resample(black_box(&input)));
            direct_times.push(start.elapsed().as_secs_f64() * 1000.);
            let start = Instant::now();
            black_box(downsample_24_to_16(black_box(&input)));
            optimized_times.push(start.elapsed().as_secs_f64() * 1000.);
        }
        println!("direct_ms={direct_times:?} polyphase_ms={optimized_times:?}");
    }

    #[test]
    #[ignore = "manual real-model host profile, not Android timing"]
    fn profile_alignment_stages_on_fixed_audio() {
        use std::{hint::black_box, time::Instant};
        let model = std::env::var("ALIGN_PROFILE_MODEL").expect("ALIGN_PROFILE_MODEL");
        let vocab = std::env::var("ALIGN_PROFILE_VOCAB").expect("ALIGN_PROFILE_VOCAB");
        let audio = std::fs::read(std::env::var("ALIGN_PROFILE_PCM").expect("ALIGN_PROFILE_PCM"))
            .expect("fixed f32 PCM");
        assert_eq!(audio.len() % 4, 0);
        let pcm: Vec<f32> = audio
            .chunks_exact(4)
            .map(|v| f32::from_le_bytes([v[0], v[1], v[2], v[3]]))
            .collect();
        let words = [
            ("the", 0..3),
            ("lighthouse", 4..14),
            ("shines", 15..21),
            ("brightly", 22..30),
        ]
        .into_iter()
        .map(|(spoken, source)| SpokenWord {
            spoken: spoken.into(),
            source,
        })
        .collect::<Vec<_>>();
        let mut aligner = Wav2VecAligner::load(model, vocab).expect("model");
        let (tokens, spans) = tokenize(&words, &aligner.vocab).unwrap();
        let mut prior = None;
        for round in 0..7 {
            let start = Instant::now();
            let mut samples = downsample_24_to_16(&pcm);
            let mean = samples.iter().sum::<f32>() / samples.len() as f32;
            let variance =
                samples.iter().map(|s| (s - mean).powi(2)).sum::<f32>() / samples.len() as f32;
            let scale = (variance + 1e-7).sqrt();
            samples.iter_mut().for_each(|s| *s = (*s - mean) / scale);
            let input = Tensor::from_array(([1usize, samples.len()], samples)).unwrap();
            let prep = start.elapsed();
            let start = Instant::now();
            let outputs = aligner
                .session
                .run(ort::inputs!["input_values" => input])
                .unwrap();
            let (shape, scores) = outputs["logits"].try_extract_tensor::<f32>().unwrap();
            let infer = start.elapsed();
            let start = Instant::now();
            let aligned = align_ctc(
                scores,
                shape[1] as usize,
                shape[2] as usize,
                &tokens,
                aligner.blank,
            )
            .unwrap();
            let ctc = start.elapsed();
            if let Some(previous) = &prior {
                assert_eq!(previous, &aligned);
            }
            prior = Some(aligned.clone());
            let start = Instant::now();
            let mut totals = Vec::new();
            for span in &spans {
                let mut probability = 0.;
                let mut count = 0;
                for token in &aligned[span.clone()] {
                    for frame in token.start_frame..token.end_frame {
                        let width = shape[2] as usize;
                        let row = &scores[frame * width..(frame + 1) * width];
                        let max = row.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                        let denominator: f32 = row.iter().map(|value| (*value - max).exp()).sum();
                        probability += (row[token.token] - max).exp() / denominator;
                        count += 1;
                    }
                }
                totals.push(probability / count.max(1) as f32);
            }
            black_box(totals);
            let probability = start.elapsed();
            println!(
                "round={round} prep_ms={:.3} inference_ms={:.3} ctc_ms={:.3} probability_ms={:.3}",
                prep.as_secs_f64() * 1000.,
                infer.as_secs_f64() * 1000.,
                ctc.as_secs_f64() * 1000.,
                probability.as_secs_f64() * 1000.
            );
        }
    }
    #[test]
    fn preserves_source_mapping_and_rejects_unnormalized_numbers() {
        let vocab = [("|", 4), ("A", 7), ("B", 24), ("'", 27)]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        let words = vec![
            SpokenWord {
                spoken: "ab".into(),
                source: 0..2,
            },
            SpokenWord {
                spoken: "a".into(),
                source: 4..5,
            },
        ];
        assert_eq!(
            tokenize(&words, &vocab).unwrap(),
            (vec![7, 24, 4, 7], vec![0..2, 3..4])
        );
        assert!(
            tokenize(
                &[SpokenWord {
                    spoken: "12".into(),
                    source: 0..2
                }],
                &vocab
            )
            .is_err()
        );
    }
    #[test]
    fn resample_preserves_duration_and_constant_signal() {
        let output = downsample_24_to_16(&vec![0.5; 2400]);
        assert_eq!(output.len(), 1600);
        assert!(output.iter().all(|v| (*v - 0.5).abs() < 1e-5));
    }
    #[test]
    fn source_ranges_allow_only_ordered_disjoint_or_identical_expansions() {
        let vocab: HashMap<_, _> = [("<pad>", 0), ("|", 1), ("A", 2)]
            .into_iter()
            .map(|(k, v)| (k.into(), v))
            .collect();
        let word = |range| SpokenWord {
            spoken: "a".into(),
            source: range,
        };
        assert!(tokenize(&[word(0..2), word(0..2), word(3..4)], &vocab).is_ok());
        assert!(tokenize(&[word(0..2), word(1..3)], &vocab).is_err());
        assert!(tokenize(&[word(3..4), word(0..2)], &vocab).is_err());
    }
    #[test]
    fn malformed_output_intervals_are_rejected() {
        let word = |start, end, probability| WordAlignment {
            source: 0..1,
            start_seconds: start,
            end_seconds: end,
            mean_token_probability: probability,
        };
        assert!(validate_alignment(&[word(0., 0.1, 0.4), word(0.1, 0.2, 0.5)], 0.2).is_ok());
        assert!(validate_alignment(&[word(0.2, 0.2, 0.5)], 0.2).is_err());
        assert!(validate_alignment(&[word(0., 0.15, 0.5), word(0.1, 0.2, 0.5)], 0.2).is_err());
        assert!(validate_alignment(&[word(0., 0.2, f32::NAN)], 0.2).is_err());
    }

    #[test]
    fn display_intervals_hold_one_source_group_through_internal_blank_gaps() {
        let word = |source, start, end| WordAlignment {
            source,
            start_seconds: start,
            end_seconds: end,
            mean_token_probability: 0.9,
        };
        let merged = merge_display_intervals(&[
            word(0..3, 0.1, 0.2),
            word(0..3, 0.3, 0.4),
            word(4..7, 0.5, 0.6),
            word(8..11, 0.7, 0.8),
        ])
        .unwrap();
        assert_eq!(
            merged,
            vec![
                DisplayWordAlignment {
                    source: 0..3,
                    start_seconds: 0.1,
                    end_seconds: 0.4
                },
                DisplayWordAlignment {
                    source: 4..7,
                    start_seconds: 0.5,
                    end_seconds: 0.6
                },
                DisplayWordAlignment {
                    source: 8..11,
                    start_seconds: 0.7,
                    end_seconds: 0.8
                },
            ]
        );
        assert!(merge_display_intervals(&[word(0..3, 0.1, 0.3), word(0..3, 0.2, 0.4),]).is_err());
        assert!(merge_display_intervals(&[word(0..3, 0.1, 0.2), word(2..4, 0.3, 0.4),]).is_err());
        assert!(
            merge_display_intervals(&[
                word(0..3, 0.1, 0.2),
                word(4..7, 0.3, 0.4),
                word(0..3, 0.5, 0.6),
            ])
            .is_err()
        );
        assert!(merge_display_intervals(&[]).is_err());
    }

    #[test]
    fn zero_inference_threads_are_rejected_before_loading() {
        let error = match Wav2VecAligner::load_with_threads("missing.onnx", "missing.json", 0) {
            Ok(_) => panic!("zero threads unexpectedly accepted"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("thread count must be positive"));
    }
}

/// Diagnostic only: windowed Wav2Vec emissions have not been validated for
/// accurate highlights. This API is unavailable without the explicit feature.
#[cfg(feature = "windowed-experiment")]
pub mod windowed_experiment {
    use super::*;
    const MAX_PCM: usize = 24_000 * 60;
    const RECEPTIVE: usize = 400;
    const HOP_FRAMES: usize = 300;
    const CONTEXT_FRAMES: usize = 100;
    const MAX_VOCAB: usize = 512;
    const MAX_CELLS: usize = 16_000_000;

    #[derive(Debug)]
    pub struct Output {
        pub words: Vec<WordAlignment>,
        pub scores: Vec<f32>,
        pub frames: usize,
        pub vocab: usize,
    }

    /// Re-align an experimentally combined emission matrix. This helper is
    /// intentionally feature-gated; combining model outputs has not been
    /// validated against independent acoustic annotations.
    pub fn align_emissions(
        aligner: &Wav2VecAligner,
        pcm_len: usize,
        words: &[SpokenWord],
        scores: &[f32],
        frames: usize,
        vocab: usize,
    ) -> Result<Vec<WordAlignment>> {
        if pcm_len < 600 || pcm_len > MAX_PCM || vocab == 0 || vocab > MAX_VOCAB
            || frame_count(pcm_len.checked_mul(2).ok_or("PCM size overflow")? / 3)? != frames
            || frames.checked_mul(vocab) != Some(scores.len())
            || scores.iter().any(|v| !v.is_finite())
        {
            return Err("invalid experimental emission matrix".into());
        }
        let (tokens, spans) = tokenize(words, &aligner.vocab)?;
        let cells = tokens.len().checked_mul(2).and_then(|n| n.checked_add(1))
            .and_then(|n| n.checked_mul(frames)).ok_or("alignment size overflow")?;
        if cells > MAX_CELLS { return Err("alignment exceeds experimental cell budget".into()); }
        scores_to_words(scores, frames, vocab, &tokens, spans, words, aligner.blank, pcm_len)
    }

    /// The candidate retains the middle six seconds of each 10-second window.
    /// It never modifies input PCM. Cancellation is checked between inferences
    /// and throughout CTC alignment; preprocessing and an ONNX inference already
    /// running are not interruptible by this function.
    pub fn run(
        aligner: &mut Wav2VecAligner,
        pcm: &[f32],
        words: &[SpokenWord],
        windowed: bool,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Output> {
        run_geometry(aligner, pcm, words, windowed.then_some((HOP_FRAMES, CONTEXT_FRAMES)), cancelled)
    }

    /// Compare bounded window geometries, expressed in 20 ms output frames.
    /// This is for offline accuracy/performance research, not playback.
    pub fn run_geometry(
        aligner: &mut Wav2VecAligner,
        pcm: &[f32],
        words: &[SpokenWord],
        geometry: Option<(usize, usize)>,
        cancelled: impl FnMut() -> bool,
    ) -> Result<Output> {
        run_geometry_bounded(aligner, pcm, words, geometry, 30, cancelled)
    }

    /// Offline comparison only. Full CTC memory grows with duration; callers
    /// must impose a process memory limit and must not use this in playback.
    /// This does not raise the shipping aligner's 20-second limit.
    pub fn run_full_up_to_40_seconds(
        aligner: &mut Wav2VecAligner,
        pcm: &[f32],
        words: &[SpokenWord],
        cancelled: impl FnMut() -> bool,
    ) -> Result<Output> {
        run_geometry_bounded(aligner, pcm, words, None, 40, cancelled)
    }

    fn run_geometry_bounded(
        aligner: &mut Wav2VecAligner,
        pcm: &[f32],
        words: &[SpokenWord],
        geometry: Option<(usize, usize)>,
        full_limit_seconds: usize,
        mut cancelled: impl FnMut() -> bool,
    ) -> Result<Output> {
        if let Some((hop, context)) = geometry {
            if hop == 0 || hop.checked_add(context.saturating_mul(2)).is_none_or(|n| n > 1500) {
                return Err("experimental window must be 1 to 1500 frames".into());
            }
        }
        if pcm.len() < 600 || pcm.len() > MAX_PCM || pcm.iter().any(|x| !x.is_finite()) {
            return Err("experimental PCM must be finite and between 25 ms and 60 seconds".into());
        }
        if geometry.is_none() && pcm.len() > 24_000 * full_limit_seconds {
            return Err(format!("experimental full oracle limited to {full_limit_seconds} seconds").into());
        }
        let (tokens, spans) = tokenize(words, &aligner.vocab)?;
        let frames = frame_count(pcm.len().checked_mul(2).ok_or("PCM size overflow")? / 3)?;
        let cells = tokens
            .len()
            .checked_mul(2)
            .and_then(|n| n.checked_add(1))
            .and_then(|n| n.checked_mul(frames))
            .ok_or("alignment size overflow")?;
        if cells > MAX_CELLS {
            return Err("alignment exceeds experimental cell budget".into());
        }
        if cancelled() { return Err("alignment cancelled".into()); }
        let samples = preprocess(pcm)?;
        let mut stitched = Vec::new();
        let mut vocab = None;
        let mut next = 0;
        while next < frames {
            if cancelled() {
                return Err("alignment cancelled".into());
            }
            let (begin, end, keep_end) = if let Some((hop, context)) = geometry {
                window_bounds(next, frames, hop, context)?
            } else {
                (0, frames, frames)
            };
            let sample_begin = begin.checked_mul(STRIDE).ok_or("window overflow")?;
            let sample_end = if end == frames {
                samples.len()
            } else {
                (end - 1)
                    .checked_mul(STRIDE)
                    .and_then(|n| n.checked_add(RECEPTIVE))
                    .ok_or("window overflow")?
            };
            let input = Tensor::from_array((
                [1usize, sample_end - sample_begin],
                samples[sample_begin..sample_end].to_vec(),
            ))?;
            let outputs = aligner.session.run(ort::inputs!["input_values" => input])?;
            let (shape, scores) = outputs.get("logits")
                .ok_or("acoustic model did not return logits")?
                .try_extract_tensor::<f32>()?;
            if shape.len() != 3
                || shape[0] != 1
                || shape[1] != (end - begin) as i64
                || shape[2] <= 0
                || shape[2] as usize > MAX_VOCAB
            {
                return Err("unexpected acoustic output shape".into());
            }
            let width = shape[2] as usize;
            if vocab.is_some_and(|old| old != width) {
                return Err("inconsistent acoustic vocabulary".into());
            }
            vocab = Some(width);
            let from = (next - begin).checked_mul(width).ok_or("window overflow")?;
            let to = (keep_end - begin)
                .checked_mul(width)
                .ok_or("window overflow")?;
            let retained = scores.get(from..to).ok_or("truncated acoustic output")?;
            if retained.iter().any(|x| !x.is_finite()) {
                return Err("non-finite acoustic output".into());
            }
            stitched.extend_from_slice(retained);
            next = keep_end;
        }
        if cancelled() {
            return Err("alignment cancelled".into());
        }
        let vocab = vocab.ok_or("empty acoustic output")?;
        if frames.checked_mul(vocab) != Some(stitched.len()) {
            return Err("stitched frame mismatch".into());
        }
        let words = scores_to_words_cancellable(
            &stitched,
            frames,
            vocab,
            &tokens,
            spans,
            words,
            aligner.blank,
            pcm.len(),
            &mut cancelled,
        )?;
        Ok(Output {
            words,
            scores: stitched,
            frames,
            vocab,
        })
    }

    fn preprocess(pcm: &[f32]) -> Result<Vec<f32>> {
        // Identical to the normal preprocessing for the shared 20-second domain.
        let mut samples = reader_audio::ctc_preprocess::downsample_24_to_16(pcm);
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        let variance =
            samples.iter().map(|s| (s - mean).powi(2)).sum::<f32>() / samples.len() as f32;
        if !variance.is_finite() || variance < 1e-12 {
            return Err("invalid or silent audio".into());
        }
        let scale = (variance + 1e-7).sqrt();
        samples.iter_mut().for_each(|s| *s = (*s - mean) / scale);
        Ok(samples)
    }

    fn window_bounds(next: usize, frames: usize, hop: usize, context: usize) -> Result<(usize, usize, usize)> {
        if next >= frames || hop == 0 {
            return Err("invalid window position".into());
        }
        let keep_end = next.saturating_add(hop).min(frames);
        Ok((
            next.saturating_sub(context),
            keep_end.saturating_add(context).min(frames),
            keep_end,
        ))
    }

    fn frame_count(samples: usize) -> Result<usize> {
        Ok(samples.checked_sub(RECEPTIVE).ok_or("audio too short")? / STRIDE + 1)
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn windows_cover_frame_grid_exactly_and_stay_in_bounds() {
            for (hop, context) in [(1, 0), (300, 100), (300, 600), (499, 200)] {
              for frames in [1, 299, 300, 301, 499, 500, 501, 999, 1000, 3000] {
                let mut retained = vec![0; frames];
                let mut next: usize = 0;
                while next < frames {
                    let (begin, window_end, end) = window_bounds(next, frames, hop, context).unwrap();
                    assert!(begin <= next && end <= window_end && window_end <= frames);
                    for count in &mut retained[next..end] {
                        *count += 1;
                    }
                    next = end;
                }
                assert!(retained.iter().all(|n| *n == 1));
              }
            }
            assert!(window_bounds(0, 100, 0, 10).is_err());
        }
        #[test]
        fn global_preprocessing_matches_shipping_path() {
            let pcm: Vec<_> = (0..24_037)
                .map(|i| (i as f32 * 0.019).sin() * 0.2)
                .collect();
            assert_eq!(
                preprocess(&pcm).unwrap(),
                reader_audio::ctc_preprocess::preprocess_24khz(&pcm).unwrap()
            );
        }
        #[test]
        fn model_frame_count_matches_receptive_field_and_stride() {
            assert!(frame_count(399).is_err());
            assert_eq!(frame_count(400).unwrap(), 1);
            assert_eq!(frame_count(719).unwrap(), 1);
            assert_eq!(frame_count(720).unwrap(), 2);
            assert_eq!(frame_count(320_000).unwrap(), 999);
        }
    }
}
