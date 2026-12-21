# Blind word-boundary annotation material

The two WAVs contain the same synthetic sentence: “The keeper took a breath and started up the stairs again.” [Leokani audio](leokani/audio.wav), [Phonon audio](phonon/audio.wav), and [one word per line](words.txt) are the only files needed by the annotator. Both recordings were synthesized on a Linux x86-64 host at 24 kHz, not captured from an Android output device. Leokani used the contextual G2P path; Phonon used the unsigned wav2vec2 CTC aligner. Phonon aligned float PCM before the WAV was quantized to 16-bit; the annotation listens to the quantized WAV. This single, plain-English passage is a convenience sample, not a representative evaluation set.

No human reference boundaries or listening judgments have been supplied. **Do not inspect `capture.json` or `predictions.json` while annotating:** these files contain predicted timings. Both models produced 11 mapped word predictions on this input; the source text and intervals matched the strict converter's structural checks. That count does not establish acoustic accuracy.

## Mark the audio

From the repository root, start the local annotation page:

```sh
python3 -m http.server 3421 --bind 127.0.0.1 --directory rust-mobile/benchmarks/word-annotation
```

Open `http://127.0.0.1:3421/`, select one WAV, paste the lines from `words.txt`, mark every word's audible start and end, and download the annotation JSON. Repeat independently for the other WAV, preserving the two files separately. Use the waveform and replay controls to place marks; speaker and Bluetooth output latency can affect live listening. Record the annotator and procedure separately. The page does not verify the marks. It may decode to a different sample rate on some browsers; do not silently compare frame numbers at different rates.

## Score after independent annotation

Only after marking, regenerate labeled predictions from the matching capture
and reference. The preserved `predictions.json` files predate text-bound
merging and contain IDs and timings only; they have not been modified. The
converter checks exact source words, and the merge checks both IDs and word
text, audio hash, and sample rate. The evaluator checks the WAV length where
supported. Choose new output filenames so the historical evidence stays intact:

```sh
python3 rust-mobile/benchmarks/leokani-capture-predictions.py /path/to/leokani-reference.json rust-mobile/benchmarks/results/word-reference-2026-11-09-68/leokani/capture.json > /path/to/new-leokani-predictions.json
python3 rust-mobile/benchmarks/merge-word-annotations.py /path/to/leokani-reference.json /path/to/new-leokani-predictions.json > /path/to/leokani-scored.json
python3 rust-mobile/benchmarks/evaluate-word-timing.py /path/to/leokani-scored.json rust-mobile/benchmarks/results/word-reference-2026-11-09-68/leokani/audio.wav
```

Repeat with the Phonon reference, capture, new predictions, and WAV. If only a
legacy ID-only file is available, `--allow-id-only` explicitly permits the
merge without verifying the missing word labels; it cannot establish correct
word correspondence. Even labeled matching cannot distinguish incorrectly
mapped occurrences of identical repeated words. Verify the mapping separately.

The exact-match prediction converter was originally run against an **unmarked** 11-word template, and the evaluator rejected that template because reference intervals were missing. A separate temporary pipeline check used mock reference intervals copied from predictions solely to verify merge/evaluator mechanics; it is not a measurement and those artificial references were discarded.

## Provenance

[Hashes](hashes.sha256) record the outputs, selected binaries, scripts, source files, lockfiles and host runtime. Each `capture.json` additionally records model and frontend hashes. The build used Rust 1.97.1 and offline locked release builds; source hashes were recorded after the captures and do not establish a hermetic build. The captures were generated with `capture-leokani.py` and `capture-phonon.py` as documented in [`benchmarks/README.md`](../../README.md), using the exact sentence above, the `context-speak` and `phonon-capture` binaries, the local aligned Leokani and Q8 Phonon assets, unsigned CTC model, contextual G2P assets, system eSpeak library, and the ONNX Runtime in the hash manifest. WAV and prediction files may be ignored by Git and require separate preservation.

This prepares an independent annotation; it does not establish timing accuracy, presentation-clock accuracy, natural sentence transitions, Android performance, or a comparison with the existing app. Further evaluation needs separate development and held-out passages, diverse text, independent labels, physical output-route measurements and listening tests.
