#[path = "../../../apps/android/src/leokani_chunk_mapping.rs"]
mod leokani_chunk_mapping;
#[allow(unexpected_cfgs)]
#[path = "../../../apps/android/src/cache_timings.rs"]
mod cache_timings;
use reader_tts::leokani::{LeokaniAudio, TokenTiming, WordMapping};

#[test]
fn local_chunk_timings_recover_original_source_ranges() {
    let words = vec![WordMapping { source_bytes: 0..3, phoneme_bytes: 0..1 },
        WordMapping { source_bytes: 4..7, phoneme_bytes: 2..3 }];
    let audio = LeokaniAudio { pcm: vec![0.; 30], token_timings: Some(vec![TokenTiming {
        phonemes: 0..1, samples: 5..20,
    }]) };
    let out = leokani_chunk_mapping::map_chunk("one two", "a b", 2..3, &audio, &words)
        .unwrap().unwrap();
    assert_eq!(out.words[0].source_bytes, 4..7);
    assert_eq!(out.words[0].samples, 5..20);
    assert_eq!(out.omitted_source_ranges, 0);
}

#[test]
fn split_source_groups_and_crossing_words_fail_closed() {
    let words = vec![WordMapping { source_bytes: 0..2, phoneme_bytes: 0..1 },
        WordMapping { source_bytes: 0..2, phoneme_bytes: 2..3 }];
    let audio = LeokaniAudio { pcm: vec![0.; 30], token_timings: Some(vec![]) };
    assert!(leokani_chunk_mapping::map_chunk("12", "a b", 0..2, &audio, &words).is_err());
    assert!(leokani_chunk_mapping::map_chunk("12", "a b", 2..3, &audio, &words).is_err());
    let crossed = vec![WordMapping { source_bytes: 0..2, phoneme_bytes: 0..3 }];
    assert!(leokani_chunk_mapping::map_chunk("12", "a b", 0..2, &audio, &crossed).is_err());
}

#[test]
fn bad_or_unverified_mapping_never_discards_chunk_audio() {
    let audio = LeokaniAudio { pcm: vec![0.1, -0.2, 0.3], token_timings: Some(vec![]) };
    let crossing = vec![WordMapping { source_bytes: 0..2, phoneme_bytes: 0..3 }];
    assert!(leokani_chunk_mapping::best_effort("12", "a b", 0..2, &audio, Some(&crossing), true).is_none());
    assert!(leokani_chunk_mapping::best_effort("12", "a b", 0..2, &audio, Some(&crossing), false).is_none());
    assert!(leokani_chunk_mapping::best_effort("12", "a b", 0..2, &audio, None, true).is_none());
    assert_eq!(audio.pcm, vec![0.1, -0.2, 0.3]);
}

#[test]
#[ignore = "requires staged Leokani/G2P models and ONNX Runtime"]
fn real_model_chunk_mapping_preserves_words_and_cancellation() {
    use reader_tts::{g2p_context::ContextG2p, leokani::Leokani};
    let root = std::env::var("READER_LEOKANI_DIR").unwrap();
    let mut g2p = ContextG2p::load(format!("{root}/g2p")).unwrap();
    let mut model = Leokani::load(format!("{root}/leokani-aligned.onnx"), format!("{root}/config.json")).unwrap();
    let text = "The old lighthouse stood above the harbor. Every evening the keeper climbed the winding stairs, lit the lantern, and watched the fishing boats return safely through the darkness.";
    let phrase = g2p.phrase_words(text).unwrap();
    let (mut source, mut phonemes, mut words) = (String::new(), String::new(), Vec::new());
    for _ in 0..3 {
        let (s, p) = (source.len(), phonemes.len());
        source.push_str(text);
        phonemes.push_str(&phrase.phonemes);
        words.extend(phrase.words.iter().map(|w| WordMapping { source_bytes: s+w.source.start..s+w.source.end,
            phoneme_bytes: p+w.phonemes.start..p+w.phonemes.end }));
        source.push(' ');
        phonemes.push(' ');
    }
    assert!(model.token_count(&phonemes) > 400);
    let (mut mapped, mut samples, mut chunks) = (Vec::new(), 0usize, 0);
    let mut prior_source_end = 0;
    let progress = model.stream_phonemes_chunked(&source, &phonemes, 1., &words, |chunk| {
        assert_eq!(chunk.start_sample, samples);
        let local = leokani_chunk_mapping::map_chunk(&source, &phonemes, chunk.phoneme_bytes.clone(), &chunk.audio, &words)?.unwrap();
        assert_eq!(local.omitted_source_ranges, 0);
        assert!(cache_timings::valid_after(&source, 0, chunk.audio.pcm.len(), prior_source_end,
            local.words.iter().map(|word| (word.source_bytes.clone(), word.samples.start as u64, word.samples.end as u64))));
        prior_source_end = local.words.last().unwrap().source_bytes.end;
        mapped.extend(local.words.into_iter().map(|w| (w.source_bytes, samples+w.samples.start..samples+w.samples.end)));
        samples += chunk.audio.pcm.len();
        chunks += 1;
        Ok(true)
    }).unwrap();
    assert!(progress.completed && chunks > 1);
    assert_eq!(progress.samples, samples);
    assert_eq!(mapped.iter().map(|(range, _)| range.clone()).collect::<Vec<_>>(), words.iter().map(|w| w.source_bytes.clone()).collect::<Vec<_>>());
    assert!(mapped.windows(2).all(|pair| pair[0].1.end <= pair[1].1.start));
    let mut callbacks = 0;
    let cancelled = model.stream_phonemes_chunked(&source, &phonemes, 1., &words, |_| { callbacks += 1; Ok(false) }).unwrap();
    assert!(!cancelled.completed);
    assert_eq!(callbacks, 1);
}

#[test]
#[ignore = "requires staged Leokani/G2P models and ONNX Runtime"]
fn find_long_fixture_within_parser_limit() {
    use reader_tts::{g2p_context::ContextG2p, leokani::Leokani};
    let root = std::env::var("READER_LEOKANI_DIR").unwrap();
    let mut g2p = ContextG2p::load(format!("{root}/g2p")).unwrap();
    let mut model = Leokani::load(format!("{root}/leokani-aligned.onnx"), format!("{root}/config.json")).unwrap();
    for word in ["w", "a", "I", "one", "W", "two", "six", "0", "1"] {
        let count = 198 / (word.len() + 1);
        let text = format!("{}.", format!("{word} ").repeat(count).trim_end());
        match g2p.phrase_words(&text) {
            Ok(piece) => println!("{word:?} chars={} tokens={} mappings={}",text.chars().count(),model.token_count(&piece.phonemes),piece.words.len()),
            Err(e) => println!("{word:?} error {e}"),
        }
    }
    let text = format!("{}.", "w ".repeat(99).trim_end());
    let phrase = g2p.phrase_words(&text).unwrap();
    let mappings: Vec<_> = phrase.words.iter().map(|w| WordMapping {
        source_bytes: w.source.clone(), phoneme_bytes: w.phonemes.clone(),
    }).collect();
    assert!(model.token_count(&phrase.phonemes) > 400);
    let mut chunks = 0;
    let progress = model.stream_phonemes_chunked(&text, &phrase.phonemes, 1., &mappings, |chunk| {
        let mapped = leokani_chunk_mapping::map_chunk(&text, &phrase.phonemes, chunk.phoneme_bytes.clone(), &chunk.audio, &mappings)?.unwrap();
        assert_eq!(mapped.omitted_source_ranges, 0);
        chunks += 1;
        Ok(false)
    }).unwrap();
    assert_eq!(chunks, 1);
    assert!(!progress.completed);
}

#[test]
#[ignore = "requires staged Leokani/G2P models and ONNX Runtime"]
fn real_model_terminated_run_leaves_session_reusable_and_completed_audio_unchanged() {
    use reader_tts::{g2p_context::ContextG2p, leokani::{Leokani, RunOptions}};
    let root = std::env::var("READER_LEOKANI_DIR").unwrap();
    let mut g2p = ContextG2p::load(format!("{root}/g2p")).unwrap();
    let mut model = Leokani::load(format!("{root}/leokani-aligned.onnx"), format!("{root}/config.json")).unwrap();
    let text = "The lighthouse stood above the harbor.";
    let phrase = g2p.phrase_words(text).unwrap();
    let mut expected = Vec::new();
    model.stream_phonemes_chunked_audio_fallback(text, &phrase.phonemes, 1., None, |chunk, _| {
        expected.extend(chunk.audio.pcm); Ok(true)
    }).unwrap();
    let options = RunOptions::new().unwrap();
    options.terminate().unwrap();
    let mut chunks = 0;
    assert!(model.stream_phonemes_chunked_audio_fallback_with_options(text, &phrase.phonemes, 1., None, Some(&options), |_, _| {
        chunks += 1; Ok(true)
    }).is_err());
    assert_eq!(chunks, 0);
    let options = RunOptions::new().unwrap();
    let mut actual = Vec::new();
    model.stream_phonemes_chunked_audio_fallback_with_options(text, &phrase.phonemes, 1., None, Some(&options), |chunk, _| {
        actual.extend(chunk.audio.pcm); Ok(true)
    }).unwrap();
    assert_eq!(actual, expected);
}

#[test]
#[ignore = "requires staged Leokani/G2P models and ONNX Runtime"]
fn real_model_long_run_options_preserve_pcm_and_token_timings() {
    use reader_tts::{g2p_context::ContextG2p, leokani::{Leokani, RunOptions}};
    let root = std::env::var("READER_LEOKANI_DIR").unwrap();
    let mut g2p = ContextG2p::load(format!("{root}/g2p")).unwrap();
    let mut model = Leokani::load(format!("{root}/leokani-aligned.onnx"), format!("{root}/config.json")).unwrap();
    let text = format!("{}.", "water ".repeat(100).trim_end());
    let phrase = g2p.phrase_words(&text).unwrap();
    let words: Vec<WordMapping> = phrase.words.iter().map(|word| WordMapping {
        source_bytes: word.source.clone(), phoneme_bytes: word.phonemes.clone(),
    }).collect();
    assert!(model.token_count(&phrase.phonemes) > 400);
    let mut expected = Vec::new();
    model.stream_phonemes_chunked_audio_fallback(&text, &phrase.phonemes, 1., Some(&words), |chunk, mapped| {
        expected.push((chunk.start_sample, chunk.phoneme_bytes, chunk.audio.pcm, chunk.audio.token_timings, mapped)); Ok(true)
    }).unwrap();
    let options = RunOptions::new().unwrap();
    let mut actual = Vec::new();
    model.stream_phonemes_chunked_audio_fallback_with_options(&text, &phrase.phonemes, 1., Some(&words), Some(&options), |chunk, mapped| {
        actual.push((chunk.start_sample, chunk.phoneme_bytes, chunk.audio.pcm, chunk.audio.token_timings, mapped)); Ok(true)
    }).unwrap();
    assert!(actual.len() > 1);
    assert_eq!(actual, expected);
}

#[test]
#[ignore = "requires staged Leokani/G2P models and ONNX Runtime"]
fn real_model_short_preparation_options_preserve_words_and_pcm_after_termination() {
    use reader_tts::{espeak::Phonemized, g2p_context::ContextG2p, leokani::{Leokani, RunOptions}};
    let root = std::env::var("READER_LEOKANI_DIR").unwrap();
    let mut g2p = ContextG2p::load(format!("{root}/g2p")).unwrap();
    let mut model = Leokani::load(format!("{root}/leokani-aligned.onnx"), format!("{root}/config.json")).unwrap();
    let text = format!("{}.", "water ".repeat(50).trim_end());
    let phrase = g2p.phrase_words(&text).unwrap();
    let phonemized = Phonemized { phonemes: phrase.phonemes, provenance: Some(phrase.words.into_iter().map(|word| WordMapping {
        source_bytes: word.source, phoneme_bytes: word.phonemes,
    }).collect()), provenance_complete: true };
    assert!((1..=400).contains(&model.token_count(&phonemized.phonemes)));
    let expected = model.synthesize_sentence(&text, &phonemized, 1.).unwrap();
    let options = RunOptions::new().unwrap();
    options.terminate().unwrap();
    assert!(model.synthesize_sentence_with_options(&text, &phonemized, 1., Some(&options)).is_err());
    let options = RunOptions::new().unwrap();
    let actual = model.synthesize_sentence_with_options(&text, &phonemized, 1., Some(&options)).unwrap();
    assert_eq!(actual.pcm, expected.pcm);
    assert_eq!(actual.words, expected.words);
    assert_eq!(actual.incomplete, expected.incomplete);
}
