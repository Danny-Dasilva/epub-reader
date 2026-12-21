//! Real G2P + ONNX speech integration for contextual chunk planning.
use reader_tts::{
    chunking::{Limits, Measurement, Sentence, plan_primed, sentence_playback_ranges},
    g2p_context::ContextG2p,
    leokani::{Leokani, WordMapping, map_words},
};
use std::path::PathBuf;

#[test]
#[ignore = "requires pinned Leokani speech and G2P models with ONNX Runtime"]
fn planned_chunks_respect_actual_token_limit_and_source_mapping() {
    let g2p = PathBuf::from(std::env::var("LEOKANI_G2P_DIR").unwrap());
    let model = PathBuf::from(std::env::var("LEOKANI_MODEL_DIR").unwrap());
    let mut front = ContextG2p::load(g2p).unwrap();
    let mut tts = Leokani::load(
        model.join("leokani-aligned.onnx"),
        model.join("config.json"),
    )
    .unwrap();
    let document = "Hello there. The old lighthouse stood at the edge of the bay. She opened the door and looked outside.";
    let lines = [
        "Hello there.",
        "The old lighthouse stood at the edge of the bay.",
        "She opened the door and looked outside.",
    ];
    let mut offset = 0;
    let inputs: Vec<_> = lines
        .iter()
        .map(|text| {
            let start = document[offset..].find(text).unwrap() + offset;
            offset = start + text.len();
            Sentence {
                text,
                source_start: start,
            }
        })
        .collect();
    let chunks = plan_primed(
        &inputs,
        Limits {
            max_sentences: 2,
            max_tokens: 400,
        },
        |text| {
            let piece = front.phrase_words(text)?;
            Ok(Measurement {
                phonemes: piece.phonemes,
                words: Some(
                    piece
                        .words
                        .into_iter()
                        .map(|w| WordMapping {
                            source_bytes: w.source,
                            phoneme_bytes: w.phonemes,
                        })
                        .collect(),
                ),
            })
        },
        |phonemes| tts.token_count(phonemes),
    )
    .unwrap();
    assert_eq!(chunks.len(), 2);
    assert_eq!(chunks[0].sentences.len(), 1);
    assert_eq!(chunks[1].sentences.len(), 2);
    for chunk in chunks {
        assert!(chunk.token_count <= 400);
        let audio = tts.synthesize_phonemes(&chunk.phonemes, 1.).unwrap();
        let tokens = audio.token_timings.unwrap();
        assert_eq!(tokens.len(), chunk.token_count);
        let words = map_words(&tokens, chunk.words.as_ref().unwrap()).unwrap();
        assert!(!words.is_empty());
        assert!(words.iter().all(|w| w.samples.start < w.samples.end
            && w.samples.end <= audio.pcm.len()
            && document.is_char_boundary(w.source_bytes.start)
            && document.is_char_boundary(w.source_bytes.end)));
        assert!(
            words
                .windows(2)
                .all(|w| w[0].samples.end <= w[1].samples.start)
        );
        let sentences = sentence_playback_ranges(&chunk, &words, audio.pcm.len()).unwrap();
        assert_eq!(sentences.len(), chunk.sentences.len());
        assert_eq!(sentences[0].samples.start, 0);
        assert_eq!(sentences.last().unwrap().samples.end, audio.pcm.len());
        assert!(
            sentences
                .windows(2)
                .all(|s| s[0].samples.end == s[1].samples.start)
        );
    }
}
