//! Exercise the real Phonon stream's cancellation and subsequent reuse.
use reader_tts::Phonon;

#[test]
#[ignore = "requires the pinned Phonon 31M Q8 checkpoint"]
fn cancelled_stream_does_not_prevent_the_next_sentence() {
    let path = std::env::var("PHONON_MODEL_DIR").expect("set PHONON_MODEL_DIR");
    let phonon = Phonon::load(path).expect("load Phonon checkpoint");
    assert_eq!(phonon.sample_rate(), 24_000);

    let mut cancelled_chunks = 0;
    phonon
        .stream("The first sentence is interrupted while it is being generated.", |chunk| {
            assert!(!chunk.is_empty(), "first stream emitted an empty chunk");
            assert!(chunk.iter().all(|sample| sample.is_finite()));
            cancelled_chunks += 1;
            false
        })
        .expect("cancel the first stream");
    assert_eq!(cancelled_chunks, 1, "the first stream produced no audio");

    let mut frames = 0usize;
    phonon
        .stream("The next sentence should still play.", |chunk| {
            assert!(chunk.iter().all(|sample| sample.is_finite()));
            frames += chunk.len();
            true
        })
        .expect("generate a sentence after cancellation");
    assert!(frames > 0, "the second stream produced no audio");
}
