//! Optional real-model check against the short Kokoro-synthesized reference from the
//! MIT/Apache forced-alignment project; the fixture is not redistributed here.
use reader_align::{SpokenWord, Wav2VecAligner, merge_display_intervals};

#[test]
#[ignore = "requires READER_ALIGN_MODEL, READER_ALIGN_VOCAB, READER_ALIGN_PCM and ONNX Runtime"]
fn short_reference_has_reasonable_word_boundaries() {
    let model = std::env::var("READER_ALIGN_MODEL").unwrap();
    let vocab = std::env::var("READER_ALIGN_VOCAB").unwrap();
    let pcm = std::fs::read(std::env::var("READER_ALIGN_PCM").unwrap()).unwrap();
    assert_eq!(pcm.len() % 4, 0);
    let samples: Vec<f32> = pcm
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let text = "it may contain annotations additions and footnotes";
    let words: Vec<_> = text
        .split_whitespace()
        .scan(0usize, |offset, word| {
            let start = *offset + text[*offset..].find(word)?;
            *offset = start + word.len();
            Some(SpokenWord {
                spoken: word.into(),
                source: start..*offset,
            })
        })
        .collect();
    let predicted = Wav2VecAligner::load(model, vocab)
        .unwrap()
        .align_24khz(&samples, &words)
        .unwrap();
    let expected = [
        (0.27, 0.42),
        (0.42, 0.54),
        (0.54, 0.99),
        (0.99, 1.80),
        (1.98, 2.61),
        (2.61, 2.73),
        (2.73, 3.30),
    ];
    assert_eq!(predicted.len(), expected.len());
    let onset_mae = predicted
        .iter()
        .zip(expected)
        .map(|(w, (s, _))| (w.start_seconds - s).abs())
        .sum::<f64>()
        / expected.len() as f64;
    let end_mae = predicted
        .iter()
        .zip(expected)
        .map(|(w, (_, e))| (w.end_seconds - e).abs())
        .sum::<f64>()
        / expected.len() as f64;
    assert!(
        onset_mae < 0.15 && end_mae < 0.20,
        "onset MAE={onset_mae}, end MAE={end_mae}"
    );
}

#[test]
#[ignore = "requires READER_ALIGN_MODEL, READER_ALIGN_VOCAB, READER_DIGIT_PCM and ONNX Runtime"]
fn real_digit_expansion_keeps_each_source_group_highlighted() {
    let model = std::env::var("READER_ALIGN_MODEL").unwrap();
    let vocab = std::env::var("READER_ALIGN_VOCAB").unwrap();
    let pcm = std::fs::read(std::env::var("READER_DIGIT_PCM").unwrap()).unwrap();
    assert_eq!(pcm.len() % 4, 0);
    let samples: Vec<_> = pcm
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    // "Ring +44 20 7946 0958." as normalized by the pinned Phonon frontend.
    let source_words = [
        ("ring", 0..4),
        ("plus", 5..6),
        ("four", 6..8),
        ("four", 6..8),
        ("two", 9..11),
        ("zero", 9..11),
        ("seven", 12..16),
        ("nine", 12..16),
        ("four", 12..16),
        ("six", 12..16),
        ("zero", 17..21),
        ("nine", 17..21),
        ("five", 17..21),
        ("eight", 17..21),
    ];
    let words: Vec<_> = source_words
        .into_iter()
        .map(|(spoken, source)| SpokenWord {
            spoken: spoken.into(),
            source,
        })
        .collect();
    let aligned = Wav2VecAligner::load(model, vocab)
        .unwrap()
        .align_24khz(&samples, &words)
        .unwrap();
    assert_eq!(aligned.len(), 14);
    let grouped = merge_display_intervals(&aligned).unwrap();
    assert_eq!(grouped.len(), 6);
    let groups = [(0, 1), (1, 2), (2, 4), (4, 6), (6, 10), (10, 14)];
    for (item, (first, end)) in grouped.iter().zip(groups) {
        assert_eq!(item.source, aligned[first].source);
        assert_eq!(item.start_seconds, aligned[first].start_seconds);
        assert_eq!(item.end_seconds, aligned[end - 1].end_seconds);
    }
    // This proves structural merging only; it is not an acoustic label test.
}
