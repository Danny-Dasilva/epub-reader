# Exploratory partial CTC alignment, 2026-11-08

**Not enabled in the reader.** This is a small, same-model proxy experiment,
not a measurement of acoustic boundary accuracy or Android performance. It
asks whether known words can retain their existing CTC boundaries when one
unpronounceable/unknown fragment is replaced by a wildcard. It never outputs a
highlight for the unknown fragment.

Phonon's English normalizer leaves many small numbers as digits. The existing
aligner rejects the entire sentence because its spoken form is unknown. A
wildcard could eventually retain highlights for surrounding words without
guessing whether, for example, `105` was spoken as “one hundred five” or “one
hundred and five.” The star emission follows the approach illustrated in the
[TorchAudio forced-alignment tutorial](https://docs.pytorch.org/audio/2.5.0/tutorials/ctc_forced_alignment_api_tutorial.html#advanced-handling-transcripts-with-star-token):
after log-softmax, a wildcard has log score zero. This experiment adds the
equivalent `logsumexp` score to raw model logits, then uses the existing CTC
Viterbi routine. It is an experimental implementation, not TorchAudio.

We synthesized 24 short English phrases with the actual local Phonon Q8 model
and aligned them with the pinned unsigned wav2vec2 CTC model. One source word
or multiword number expansion was replaced by a wildcard, then the remaining
word boundaries were compared to a **full-transcript alignment from the same
CTC model on the same audio**. This only measures consistency between two
forced alignments. The full transcript is not manually verified and some
numeric pronunciations differ from the assumed expansion. The initial eight
holdout examples were selected before examining the initial run; later stress
and negative cases were chosen after inspecting earlier results and are not
independent holdout data.

| Group | Cases | Unmasked words | Same start and end frame as full alignment | Exact-greedy gate accepted |
| --- | ---: | ---: | ---: | ---: |
| Development | 3 | 18 | 18 | 3 |
| Initial holdout | 8 | 50 | 50 | 6 |
| Later stress | 13 | 84 | 84 | 12 |
| Deliberately mismatched audio | 3 | 13 | 9 | 0 |

On the mismatched cases, some unmasked endpoints shifted by up to 340 ms and
incorrect words could still have mean token probabilities around 0.5. Mean
probability is not a calibrated correctness measure. The exploratory gate
requires at least three known words, one wildcard corresponding to 1–10 greedy
decoded words, exact agreement for every other greedily decoded word, and
temporal overlap between its greedy and forced intervals. It rejects some
potentially correct cases when the recognizer makes an error; rejecting three
adversarial examples does **not** establish a reliable false-positive rate.
Neither the gate nor the wildcard is used in production.

Examples include actual numeric input `21`, `35`, and `105`. The greedy CTC
transcript for `105` omitted “and” even though the full reference assumed it;
the wildcard intentionally does not decide which form was spoken. Human
listening and independent, manually annotated word boundaries are still
needed, including realistic long sentences, multiple unknowns, names,
homophones, punctuation, lower-end Android, and speaker/Bluetooth output.
CTC frame assignments are peaky and need not equal audible word edges.

`final.json` contains every frame interval, greedy transcript, gate result and
fixture text. Each frame is 20 ms. `audio-final/*.wav` contains the unmodified
32-bit float PCM used for the recorded final run in this local workspace; WAVs
are ignored by Git and must be regenerated for a fresh checkout.
`audio-sha256.txt` identifies those recordings. The earlier `initial.json`,
`stress.json`, `negative.json`, `greedy-gate.json`, and `with-audio.json` are
preserved exploratory runs made while developing the gate; their fixture sets
and binary revisions differ. `input-sha256.txt` records the final fixture,
source, lockfile, executable, model, vocabulary, and runtime hashes. Runs used
the shared x86-64 host and were not thermal- or load-controlled; no timing or
speed comparison is reported.

Reproduce from the repository root with staged model assets and a compatible
ONNX Runtime shared library:

```sh
CARGO_TARGET_DIR=/tmp/narrator-wildcard-target cargo +1.97.1 test --release --offline --manifest-path rust-mobile/benchmarks/ctc-wildcard/Cargo.toml
CARGO_TARGET_DIR=/tmp/narrator-wildcard-target cargo +1.97.1 build --release --offline --manifest-path rust-mobile/benchmarks/ctc-wildcard/Cargo.toml
ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so /tmp/narrator-wildcard-target/release/reader-ctc-wildcard-experiment \
  rust-mobile/assets/android/models/phonon-31m-en \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx \
  rust-mobile/models/wav2vec2-ctc/vocab.json \
  rust-mobile/benchmarks/ctc-wildcard/fixtures.json /tmp/wildcard-audio > /tmp/wildcard-results.json
```

The executable writes audio files when the optional final directory argument is
provided. Record fresh hashes when regenerating: different runtime, build,
voice or model settings may change waveform and alignment results.
