# Source-mappable long Phonon stress fixture

The [EPUB fixture](fixture.epub) puts 39 repetitions of `9876`, separated by
spaces and followed by a period, into its first chapter. The sentence is 195
ASCII characters and survives the reader's 200-character splitting limit.
Its SHA-256 is `d7c260e2572a0ef3a804fed723dd46cfb2d09f5c2be6a342cdfc9dd00e396f10`.
It is generated from `../android-long-firstwrite-2026-11-09/fixture-numbers.epub`
by replacing only `OEBPS/chapter1.xhtml`; it is a synthetic stress test, not
a representative book passage.

On one Linux x86-64 host run, Phonon's exact transcript normalizer accepted
the full sentence and mapped 156 spoken digit words (`nine eight seven six`
repeated) back to 39 source ranges. Phonon generated 940,800 frames at 24 kHz
(39.2 seconds). The experimental windowed CTC returned 156 nonempty, ordered
intervals inside the PCM duration. The retained replay took 3,467 ms for the
windowed experiment; this is an uncontrolled single host measurement, not a
phone benchmark. [Raw result](host-result.json) includes every interval.

These are structural checks only. Repetitive words make this a particularly
ambiguous alignment test: neither the normalizer's provenance nor the CTC
intervals prove what is audible at each boundary. No human labels, listening,
or audible Android output were evaluated. The production `align_24khz` call
rejected this 39.2-second PCM with its documented 20-second limit. The existing
full-utterance experiment has a 30-second cap. A separate, opt-in host-only
40-second comparison helper was added to investigate this particular case;
it does not alter the production limit, and windowing remains disabled in Android.

## Full versus windowed CTC

On this same retained PCM, one x86-64 host run with a 6 GiB virtual-address
limit took 2,879 ms for full CTC and 3,449 ms for 2-second-context windowing.
The two 156-spoken-word results differed by more than 80 ms at 103 of 312
boundaries, with a 233.5 ms mean absolute difference and a 1,040 ms maximum.
When the four spoken digits are merged into each displayed `9876` source
range, 24 of 78 source-word boundaries differed by more than 80 ms; the mean
was 228.7 ms and the maximum 840 ms. These are **differences between two CTC
estimates**, not errors measured against speech. This intentionally repetitive
fixture can produce ambiguous alignments and is not representative of all
prose. [Full per-word output](full-comparison.json) is retained.

The process peak RSS was 732,996 KiB ([`time -v`](full-time.txt)), including
model loading and both sequential inference passes; it excludes Phonon, other
app allocations, Android, and user audio. It is not isolated peak model memory
or an Android requirement. The shared host was uncontrolled. Full and windowed
CTC may both be wrong; do not enable either on this evidence. The comparison
used `phonon-long-full-compare` from `benchmarks/context-chunks`; its source
SHA-256 was `5ee87e141cf4a92c1bc1a505d23ce2ac65aeda452b5366f17792065b44dfe410`,
and the feature-gated aligner source SHA-256 was
`f5e7271df0e74f405b87a25fb666f04883ac53e6c61dc659c396f52a6d22063b`.
The default aligner and its 20-second limit were not changed.

For reproduction, run the `phonon-windowed-alignment` binary described in
`../phonon-windowed-2026-11-08/README.md` with the fixture sentence as its only
text argument. The retained PCM lives in `/tmp/longalign13/case-0.f32le` and
is ephemeral; replay with `PHONON_WINDOW_REPLAY=1` while it exists. The PCM
SHA-256 was `ef3556722b6fe514f503a030c983f5ee84a01fc105f938ff82b254a780bfc5a1`;
the host Phonon weights, voice and uint8 CTC model hashes were respectively
`a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`,
`f739e8c4c76ee7f92e7c94a82002748c8cd22e99582ac49f7b9b94cd63786e18`, and
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`.
Generated audio duration may differ across runs and platforms; any Android
trial must verify the actual emitted sample count and source text.

For the 40-second host comparison, build the `phonon-long-full-compare` binary
in the same benchmark workspace, set `ORT_DYLIB_PATH` as documented in the
windowed report, and impose a process limit before running it:

```sh
ulimit -v 6291456
/usr/bin/time -v rust-mobile/benchmarks/context-chunks/target/release/phonon-long-full-compare \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx \
  rust-mobile/models/wav2vec2-ctc/vocab.json \
  rust-mobile/benchmarks/results/phonon-alignable-long-2026-11-09/host-result.json
```

Run `python3 rust-mobile/benchmarks/results/phonon-alignable-long-2026-11-09/summarize.py rust-mobile/benchmarks/results/phonon-alignable-long-2026-11-09/full-comparison.json`
to reproduce the source-range aggregate from the retained comparison.
