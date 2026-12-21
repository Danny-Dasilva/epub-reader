use reader_tts::{espeak::Espeak, leokani::Leokani};
use std::path::Path;

#[test]
#[ignore = "requires pinned Leokani model, eSpeak bundle and ONNX Runtime"]
fn reports_unsupported_phonemes_without_changing_native_synthesis() {
    let model = std::env::var("READER_LEOKANI_DIR").expect("READER_LEOKANI_DIR");
    let espeak = std::env::var("READER_ESPEAK_LIBRARY").expect("READER_ESPEAK_LIBRARY");
    let data = std::env::var("READER_ESPEAK_DATA_PARENT").expect("READER_ESPEAK_DATA_PARENT");
    let frontend = Espeak::load(espeak, Some(Path::new(&data))).unwrap();
    let mut voice = Leokani::load(Path::new(&model).join("leokani-aligned.onnx"), Path::new(&model).join("config.json")).unwrap();
    let english = frontend.phonemize_with_provenance("The lighthouse shines brightly.").unwrap();
    let mixed = frontend.phonemize_with_provenance("A العربية text appears.").unwrap();
    assert!(!voice.has_unsupported_phonemes(&english.phonemes));
    assert!(mixed.phonemes.contains('ʕ'));
    assert!(voice.has_unsupported_phonemes(&mixed.phonemes));
    let audio = voice.synthesize_phonemes(&mixed.phonemes, 1.).unwrap();
    assert!(!audio.pcm.is_empty() && audio.pcm.iter().all(|sample| sample.is_finite()));
}
