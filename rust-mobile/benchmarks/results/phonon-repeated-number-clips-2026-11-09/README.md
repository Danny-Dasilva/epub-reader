# Repeated-number clip containment control

This host-only control tests whether two CTC alignments assign repeated numbers
to their known generating clip. It does **not** label acoustic word boundaries.
The Phonon 31M Q8 model generated the retained PCM16 clips independently, from
the requested strings `9876`, `nine`, `eight`, `seven`, and `six`. We did not
independently listen to or transcribe them. Concatenation repeats the **same**
clip bytes; this is not natural continuous speech and has no natural prosody or
normal variation between repetitions.

Two kinds of PCM were constructed: 12 copies of the complete `9876` clip,
and seven sequences of four individually generated digit clips. The input
transcripts use the corresponding number of `9876` source tokens; the normalizer
maps each to `nine eight seven six`. In the second kind each spoken digit has
its own known source-clip container, rather than only a container for all four
digits. The no-gap case joins clips directly; the other cases insert exact digital
silence between clips. Any leading or trailing silence inside a clip is unknown.

| Clips | Added gap | Audio | Spoken words | Full outside clip | Windowed outside clip | Max full/window difference | Differences >80 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Whole number ×12 | 0 ms | 33.60 s | 48 | 0 | 0 | 20 ms | 0 / 96 |
| Whole number ×12 | 100 ms | 34.70 s | 48 | 0 | 0 | 20 ms | 0 / 96 |
| Whole number ×12 | 200 ms | 35.80 s | 48 | 0 | 0 | 180 ms | 8 / 96 |
| Individual digits ×7 | 0 ms | 35.28 s | 28 | 0 | 0 | 20 ms | 0 / 56 |
| Individual digits ×7 | 100 ms | 37.98 s | 28 | 0 | 0 | 20 ms | 0 / 56 |

Both aligners placed every interval within the corresponding generating clip,
including the more specific per-digit clip. The 200 ms whole-number case shows
that containment can hide substantial disagreement between the aligners. The
80 ms threshold is exploratory; full CTC is an estimate, not ground truth. Even
an interval inside its clip can be badly timed because a clip contains unmeasured
silence. These fixtures do not invalidate the much larger disagreement on the
earlier [continuous repeated-number sentence](../phonon-alignable-long-2026-11-09/README.md),
nor justify enabling long-windowed alignment. There are no physical-phone,
listening, human timing annotation, or ordinary continuous prose results here.

The 200 ms per-digit fixture would exceed the 40-second experimental full-CTC
cap and was not run. Results are one uncontrolled x86-64 host run each, with
ONNX Runtime 1.31.1. Full/windowed times were 2.11/2.56, 2.14/2.76, 2.31/2.83,
2.27/2.82, and 2.44/3.19 seconds respectively; they exclude synthesis and do
not measure Android. Full per-word alignments, manifests and summaries are in
the `*-result.json`, `*-manifest.json`, and `*-summary.json` files. Their PCM
paths refer to ephemeral `/tmp`; rebuild them with the retained WAVs.

## Reproduce

From the repository root, with local CTC assets and ONNX Runtime installed:

```sh
RESULT=rust-mobile/benchmarks/results/phonon-repeated-number-clips-2026-11-09
python3 "$RESULT/build_fixture.py" /tmp/align16-repro
cargo +1.97.1 build --release --locked --offline --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml --bin phonon-long-full-compare
export ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so
ulimit -v 6291456
for item in number-0 number-2400 number-4800 digit-0 digit-2400; do
  rust-mobile/benchmarks/context-chunks/target/release/phonon-long-full-compare \
    rust-mobile/models/wav2vec2-ctc/model_uint8.onnx rust-mobile/models/wav2vec2-ctc/vocab.json \
    "/tmp/align16-repro/$item.json" > "/tmp/align16-repro/$item-result.json"
  python3 "$RESULT/summarize.py" "/tmp/align16-repro/$item.json" "/tmp/align16-repro/$item-result.json"
done
```

Run `python3 -m unittest test_summarize.py` in this directory to check that the
evaluator rejects transcript/source mismatches and catches an intentionally
out-of-clip interval. It verifies the PCM file's length and SHA-256 before
summarizing. The retained WAV SHA-256 values, in the order `9876`, `nine`,
`eight`, `seven`, `six`, are `d5337545e156cbeeb5bd67895ea30c62a1ec006efdb6170000265254efb79fd7`,
`c7c4003466a4392ce23b13dd9f4b841ce530e324ed63e777847bba41e58294c4`,
`adaf9eca7028ac4d6fc50c032f3c5ec9a523b3b97f9b90922ef5207b0fc42646`,
`186df54d4843ac43861086f91909ca8bc5282a14c1d2844dcb6bd9aad6ca7978`, and
`3eff2c1e1556bd9a4973019db345f7a8a76e9b3d6c6778c962f834d1a9e8ba2a`.
Phonon weights SHA-256: `a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`;
voice: `f739e8c4c76ee7f92e7c94a82002748c8cd22e99582ac49f7b9b94cd63786e18`;
CTC model: `cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`;
vocabulary: `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.
The comparator source SHA-256 was `5ee87e141cf4a92c1bc1a505d23ce2ac65aeda452b5366f17792065b44dfe410`
and the aligner source SHA-256 was `f5e7271df0e74f405b87a25fb666f04883ac53e6c61dc659c396f52a6d22063b`.
