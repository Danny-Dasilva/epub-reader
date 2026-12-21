# Long Phonon clip-containment control

This synthetic control gives a weak independent check on long CTC alignment.
Four retained mono 24 kHz PCM16 WAV clips were generated separately by the
Phonon 31M Q8 model using the inputs `cat`, `dog`, `bird`, and `fish`. We
concatenated the four clips six times, preserving the sample range contributed
by each original clip. One 30.72-second fixture adds no gap; another inserts
200 ms of exact digital silence between clips and lasts 35.32 seconds. These
are synthetic sequences of independently generated utterances, **not natural
long-sentence synthesis**. Source labels are the text requested from the TTS;
they were not independently listened to or transcribed.

For each fixture, the existing experimental full and 2-second-context windowed
CTC paths returned 24 word intervals. All 24 full intervals and all 24 windowed
intervals fell inside the corresponding generating clip in both fixtures.
Maximum full-vs-windowed boundary disagreement was 20 ms for each fixture.
This does **not** measure word-boundary error: a clip may contain leading or
trailing silence, so an interval can be inside its clip and still be inaccurate.
It does not establish natural-prosody quality, correctness under ambiguous
repetition or digit expansions, Android performance, or acoustic timing. Earlier
real continuous 39-second numeric speech showed much larger disagreement; this
control does not invalidate that finding. Both paths remain unsuitable for
production long alignment without independent annotations and phone tests.

On one uncontrolled Linux x86-64 host run, full/windowed inference took
1,910/2,419 ms without added silence and 2,208/2,784 ms with added silence.
These include preprocessing and forced alignment, exclude synthesis and audio
output, and are not a phone benchmark. Raw per-word results are in
[`no-gap.json`](no-gap.json) and [`with-gap.json`](with-gap.json).

## Reproduce

The four generated WAVs are retained in `clips/`, so rebuilding these exact
fixtures does not rely on deterministic model synthesis. Reassemble and verify
their hashes, then use the existing feature-gated host-only comparison binary
under an explicit memory ceiling:

```sh
python3 rust-mobile/benchmarks/results/phonon-clip-containment-2026-11-09/build_fixture.py /tmp/narrator-clip-repro
cargo +1.97.1 build --release --locked --offline --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml --bin phonon-long-full-compare
export ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so
ulimit -v 6291456
rust-mobile/benchmarks/context-chunks/target/release/phonon-long-full-compare \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx rust-mobile/models/wav2vec2-ctc/vocab.json \
  /tmp/narrator-clip-repro/gap-0.json > /tmp/narrator-clip-no-gap.json
python3 rust-mobile/benchmarks/results/phonon-clip-containment-2026-11-09/summarize.py \
  /tmp/narrator-clip-repro/gap-0.json /tmp/narrator-clip-no-gap.json
```

Repeat with `gap-4800.json` for the 200 ms gap. `test_containment.py` verifies
that the summary rejects a transcript mismatch and identifies a deliberately
out-of-clip interval. PCM SHA-256: no gap
`5fea37ee5be96acb233e74853dae31384595f565023cd0170f34c84dc5ac3840`;
with gap `88cd08ce74ce306e83beb5bc055631dd5ec9ac8a185b253cd0014e1c4ba6bcb7`.
The four WAV SHA-256 values in order are `75efb88f448d03889486646421ec7e3c0e7e22b894dd77451aded34be3ba2801`,
`c45e05519cb408689bc3a9e141ef8821644a48b5add33306e131c663775d3774`,
`444cfa6a1364b8bc242a61e76a471038b08a74d0738c36dffdcf224a12d429bf`, and
`93d66cb03ef6043e4051a332256cfb9c56096c2a03387c36b469dbe42d891990`.
Phonon weights SHA-256 `a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`;
voice `f739e8c4c76ee7f92e7c94a82002748c8cd22e99582ac49f7b9b94cd63786e18`;
CTC model `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`;
vocabulary `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`;
experiment source `5ee87e141cf4a92c1bc1a505d23ce2ac65aeda452b5366f17792065b44dfe410`;
aligner source `f5e7271df0e74f405b87a25fb666f04883ac53e6c61dc659c396f52a6d22063b`.
