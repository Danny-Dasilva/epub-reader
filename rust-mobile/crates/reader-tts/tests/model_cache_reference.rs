//! Real-model regression for the Android single-entry cache. This verifies
//! reuse and deterministic outputs on the host; it does not measure Android.
#[allow(dead_code)]
#[path = "../../../apps/android/src/model_cache.rs"]
mod model_cache;

use model_cache::{ModelCache, ModelKey};
use reader_tts::{
    g2p_context::ContextG2p,
    leokani::{Leokani, WordMapping, map_words, map_words_partial},
};
use std::{path::PathBuf, time::Instant};

struct Engine {
    voice: Leokani,
    g2p: ContextG2p,
}

#[test]
#[ignore = "requires pinned Leokani speech and G2P models and ONNX Runtime"]
fn cached_engine_reuses_real_models_and_preserves_pcm_and_word_ranges() {
    let dir = PathBuf::from(std::env::var("LEOKANI_MODEL_DIR").expect("LEOKANI_MODEL_DIR"));
    let g2p = dir.join("g2p");
    let files = [
        dir.join("leokani-aligned.onnx"),
        dir.join("config.json"),
        g2p.join("context.onnx"),
        g2p.join("oov-encoder.onnx"),
        g2p.join("oov-decoder.onnx"),
        g2p.join("leokani-g2p.data"),
        g2p.join("leokani-g2p-words.data"),
    ];
    let mut cache = ModelCache::<ModelKey, Engine>::new();
    let mut outputs = Vec::new();
    let mut loads = 0;
    let mut lookups = Vec::new();
    for _ in 0..2 {
        let start = Instant::now();
        let engine = cache
            .get_or_try_load(ModelKey::inspect(&files).unwrap(), || {
                loads += 1;
                Ok::<_, Box<dyn std::error::Error>>(Engine {
                    voice: Leokani::load(&files[0], &files[1])?,
                    g2p: ContextG2p::load(&g2p)?,
                })
            })
            .unwrap();
        lookups.push(start.elapsed());
        let text = "The lighthouse shines brightly.";
        let piece = engine.g2p.phrase_words(text).unwrap();
        let audio = engine
            .voice
            .synthesize_phonemes(&piece.phonemes, 1.)
            .unwrap();
        let mappings: Vec<_> = piece
            .words
            .into_iter()
            .map(|word| WordMapping {
                source_bytes: word.source,
                phoneme_bytes: word.phonemes,
            })
            .collect();
        let words = map_words(
            audio.token_timings.as_ref().expect("instrumented model"),
            &mappings,
        )
        .unwrap();
        let tokens = audio.token_timings.as_ref().expect("instrumented model");
        let full =
            map_words_partial(text, &piece.phonemes, audio.pcm.len(), tokens, &mappings).unwrap();
        assert_eq!(full.words, words);
        assert_eq!(full.omitted_source_ranges, 0);
        // Simulate one unsupported token using otherwise real model timings.
        // Unaffected words must retain the model's exact sample intervals.
        let target = &mappings[1];
        let index = tokens
            .iter()
            .position(|token| {
                token.phonemes.start >= target.phoneme_bytes.start
                    && token.phonemes.end <= target.phoneme_bytes.end
            })
            .unwrap();
        let mut missing = tokens.clone();
        missing.remove(index);
        let partial =
            map_words_partial(text, &piece.phonemes, audio.pcm.len(), &missing, &mappings).unwrap();
        assert_eq!(partial.omitted_source_ranges, 1);
        assert_eq!(
            partial.words,
            words
                .iter()
                .filter(|word| word.source_bytes != target.source_bytes)
                .cloned()
                .collect::<Vec<_>>()
        );
        assert!(!words.is_empty() && audio.pcm.iter().any(|sample| sample.abs() > 1e-6));
        outputs.push((audio.pcm, words));
    }
    assert_eq!(loads, 1);
    assert_eq!(outputs[0], outputs[1]);
    eprintln!(
        "model cache host lookup times: first={:?}, reused={:?}",
        lookups[0], lookups[1]
    );
}
