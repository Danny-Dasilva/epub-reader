#![cfg(feature = "windowed-experiment")]

use reader_align::{SpokenWord, Wav2VecAligner, windowed_experiment};

#[test]
#[ignore = "requires READER_ALIGN_MODEL, READER_ALIGN_VOCAB, READER_LONG_PCM and ONNX Runtime"]
fn real_long_audio_can_cancel_during_ctc_dynamic_programming() {
    let path = |name: &str| std::env::var(name).expect(name);
    let bytes = std::fs::read(path("READER_LONG_PCM")).unwrap();
    assert_eq!(bytes.len() % 4, 0);
    let pcm: Vec<f32> = bytes.chunks_exact(4)
        .map(|bytes| f32::from_le_bytes(bytes.try_into().unwrap())).collect();
    // Default experiment uses 300-frame hops and the pinned model emits 32
    // logits per frame. Cancel at the first dynamic-programming checkpoint,
    // after preprocessing, all model windows and score validation complete.
    let frames = (pcm.len() * 2 / 3 - 400) / 320 + 1;
    let windows = frames.div_ceil(300);
    let validation_chunks = (frames * 32).div_ceil(16_384);
    let cancel_at = 1 + windows + 1 + 1 + validation_chunks + 1;
    let mut checks = 0;
    let mut aligner = Wav2VecAligner::load(path("READER_ALIGN_MODEL"), path("READER_ALIGN_VOCAB")).unwrap();
    let words = [SpokenWord { spoken: "hello".into(), source: 0..5 }];
    let error = windowed_experiment::run(&mut aligner, &pcm, &words, true, || {
        checks += 1;
        checks >= cancel_at
    }).unwrap_err();
    assert_eq!(error.to_string(), "alignment cancelled");
    assert_eq!(checks, cancel_at);
}
