#[path = "../../../apps/android/src/leokani_primed.rs"]
mod leokani_primed;
use leokani_primed::{BodySpan, Priming, SentenceInfo, eligible, split_pair, verified_body_space};
use reader_tts::{
    chunking::{Chunk, Limits, Measurement, Sentence, SentenceSpan, plan},
    leokani::{LeokaniAudio, TokenTiming, WordMapping},
};

fn info<'a>(text: &'a str, sentence: usize, source_offset: usize) -> SentenceInfo<'a> {
    SentenceInfo {
        text,
        chapter: 0,
        sentence,
        source_offset,
        paragraph: true,
        block_start: false,
        block_end: false,
        image_before: false,
        verified_space_before: true,
    }
}

#[test]
fn start_seek_chapter_and_deferred_fallback_reprime_independently() {
    let mut p = Priming::default();
    assert!(!p.may_group(2, false));
    assert!(p.may_group(2, false));
    assert!(!p.may_group(2, true));
    assert!(p.may_group(2, false));
    assert!(!p.may_group(3, false));
    assert!(p.may_group(3, false));
    let mut seek = Priming::default();
    assert!(!seek.may_group(3, false));
}

#[test]
fn group_cannot_cross_navigation_or_structural_boundaries() {
    let first = info("Hello there.", 4, 10);
    let mut second = info("Next line.", 5, 23);
    assert!(eligible(first, second));
    second.chapter = 1;
    assert!(!eligible(first, second));
    second.chapter = 0;
    second.sentence = 6;
    assert!(!eligible(first, second));
    second.sentence = 5;
    second.source_offset = 22;
    assert!(!eligible(first, second));
    second.source_offset = 23;
    second.block_start = true;
    assert!(!eligible(first, second));
    second.block_start = false;
    second.image_before = true;
    assert!(!eligible(first, second));
    second.image_before = false;
    second.verified_space_before = false;
    assert!(!eligible(first, second));
    second.verified_space_before = true;
    second.paragraph = false;
    assert!(!eligible(first, second));
    let mut first = first;
    first.block_end = true;
    second.paragraph = true;
    assert!(!eligible(first, second));
}

#[test]
fn legacy_missing_block_flags_cannot_merge_distinct_paragraphs() {
    // Legacy imports default absent isBlockStart/isBlockEnd to false for both
    // paragraphs. Their actual body contains a paragraph break, not a space.
    let title_len = "Chapter One".len();
    let prefix = title_len + 3; // legacy title + period + two newlines
    let first = BodySpan {
        text: "First.",
        start: prefix,
        end: prefix + 6,
    };
    let mut next = BodySpan {
        text: "Second.",
        start: prefix + 8,
        end: prefix + 15,
    };
    assert!(!verified_body_space(
        "First.\n\nSecond.",
        title_len,
        first,
        next
    ));
    next.start -= 1;
    next.end -= 1;
    assert!(verified_body_space(
        "First. Second.",
        title_len,
        first,
        next
    ));
    assert!(!verified_body_space(
        "First.\nSecond.",
        title_len,
        first,
        next
    ));
    assert!(!verified_body_space(
        "First. Wrong!!",
        title_len,
        first,
        next
    ));
    // Native titles ending in punctuation have one fewer prefix byte.
    let native = BodySpan {
        start: first.start - 1,
        end: first.end - 1,
        ..first
    };
    let native_next = BodySpan {
        start: next.start - 1,
        end: next.end - 1,
        ..next
    };
    assert!(verified_body_space(
        "First. Second.",
        title_len,
        native,
        native_next
    ));
}

#[test]
fn grouped_pcm_is_split_losslessly_and_timing_remains_segment_local() {
    let first = info("Hello there.", 4, 10);
    let second = info("Next line.", 5, 23);
    let chunks = plan(
        &[
            Sentence {
                text: first.text,
                source_start: first.source_offset,
            },
            Sentence {
                text: second.text,
                source_start: second.source_offset,
            },
        ],
        Limits {
            max_sentences: 2,
            max_tokens: 100,
        },
        |text| {
            let mut pos = 0;
            let words = text
                .split_whitespace()
                .map(|word| {
                    let begin = pos + text[pos..].find(word).unwrap();
                    pos = begin + word.len();
                    WordMapping {
                        source_bytes: begin..pos,
                        phoneme_bytes: begin..pos,
                    }
                })
                .collect();
            Ok(Measurement {
                phonemes: text.into(),
                words: Some(words),
            })
        },
        str::len,
    )
    .unwrap();
    let chunk = &chunks[0];
    let tokens = chunk
        .words
        .as_ref()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(i, w)| TokenTiming {
            phonemes: w.phoneme_bytes.clone(),
            samples: (i * 100 + 10)..(i * 100 + 80),
        })
        .collect();
    let mut audio = LeokaniAudio {
        pcm: (0..500).map(|n| n as f32 / 1000.).collect(),
        token_timings: Some(tokens),
    };
    let parts = split_pair(first, second, chunk, &audio).unwrap();
    assert_eq!(parts[0].samples, 0..210);
    assert_eq!(parts[1].samples, 210..500);
    assert_eq!(parts[0].sentence, 4);
    assert_eq!(parts[1].sentence, 5);
    assert_eq!(parts[1].words[0].samples, 0..70);
    assert_eq!(parts[1].words[0].source_bytes, 23..27);
    assert_eq!(
        [
            &audio.pcm[parts[0].samples.clone()],
            &audio.pcm[parts[1].samples.clone()]
        ]
        .concat(),
        audio.pcm
    );
    audio.pcm[499] = f32::NAN;
    assert!(split_pair(first, second, chunk, &audio).is_err());
    audio.pcm[499] = 0.499;
    audio.token_timings.as_mut().unwrap().pop();
    assert!(split_pair(first, second, chunk, &audio).is_err());
}

#[test]
fn grouped_timing_rejects_a_word_that_splits_a_combining_grapheme() {
    let first = info("e\u{301}.", 0, 0);
    let second = info("OK.", 1, first.text.len() + 1);
    let mut chunk = Chunk {
        text: format!("{} {}", first.text, second.text),
        phonemes: "a b".into(),
        token_count: 2,
        sentences: vec![
            SentenceSpan { chunk_bytes: 0..4, source_bytes: 0..4 },
            SentenceSpan { chunk_bytes: 5..8, source_bytes: 5..8 },
        ],
        words: Some(vec![
            WordMapping { source_bytes: 0..1, phoneme_bytes: 0..1 },
            WordMapping { source_bytes: 5..7, phoneme_bytes: 2..3 },
        ]),
    };
    let audio = LeokaniAudio {
        pcm: vec![0.; 80],
        token_timings: Some(vec![
            TokenTiming { phonemes: 0..1, samples: 10..30 },
            TokenTiming { phonemes: 2..3, samples: 40..60 },
        ]),
    };
    assert!(split_pair(first, second, &chunk, &audio).is_err());
    chunk.words.as_mut().unwrap()[0].source_bytes = 0..3;
    let result = split_pair(first, second, &chunk, &audio).unwrap();
    assert_eq!(result[0].words[0].source_bytes, 0..3);
}

#[test]
#[ignore = "requires pinned Leokani speech/G2P models and ONNX Runtime"]
fn real_group_preserves_pcm_and_sentence_mappings() {
    use reader_tts::{g2p_context::ContextG2p, leokani::Leokani};
    let dir = std::path::PathBuf::from(std::env::var("LEOKANI_MODEL_DIR").unwrap());
    let mut front = ContextG2p::load(std::env::var("LEOKANI_G2P_DIR").unwrap()).unwrap();
    let mut model =
        Leokani::load(dir.join("leokani-aligned.onnx"), dir.join("config.json")).unwrap();
    let first = info("The lighthouse stood by the bay.", 4, 0);
    let second = info("The keeper climbed the stairs.", 5, first.text.len() + 1);
    let mut chunks = plan(
        &[
            Sentence {
                text: first.text,
                source_start: first.source_offset,
            },
            Sentence {
                text: second.text,
                source_start: second.source_offset,
            },
        ],
        Limits {
            max_sentences: 2,
            max_tokens: 400,
        },
        |text| {
            let p = front.phrase_words(text)?;
            Ok(Measurement {
                phonemes: p.phonemes,
                words: Some(
                    p.words
                        .into_iter()
                        .map(|w| WordMapping {
                            source_bytes: w.source,
                            phoneme_bytes: w.phonemes,
                        })
                        .collect(),
                ),
            })
        },
        |phonemes| model.token_count(phonemes),
    )
    .unwrap();
    assert_eq!(chunks.len(), 1);
    let chunk = chunks.pop().unwrap();
    let audio = model.synthesize_phonemes(&chunk.phonemes, 1.).unwrap();
    let parts = split_pair(first, second, &chunk, &audio).unwrap();
    assert_eq!(parts[0].samples.start, 0);
    assert_eq!(parts[0].samples.end, parts[1].samples.start);
    assert_eq!(parts[1].samples.end, audio.pcm.len());
    assert_eq!(
        [
            &audio.pcm[parts[0].samples.clone()],
            &audio.pcm[parts[1].samples.clone()]
        ]
        .concat(),
        audio.pcm
    );
    for (part, info) in parts.iter().zip([first, second]) {
        assert!(!part.words.is_empty());
        for word in &part.words {
            let start = word.source_bytes.start - info.source_offset;
            let end = word.source_bytes.end - info.source_offset;
            assert!(info.text.is_char_boundary(start) && info.text.is_char_boundary(end));
            assert!(
                word.samples.start < word.samples.end && word.samples.end <= part.samples.len()
            );
        }
    }
}
