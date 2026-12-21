# Phonon prefix-alignment feasibility experiment

This offline experiment asks whether aligning a prefix of an **unchanged**
Phonon waveform gives word boundaries similar to the current full-sentence CTC
alignment. It uses the full-sentence result to select exactly which words have
finished at each prefix, an oracle unavailable to a real streaming app. Even
this optimistic comparison does not establish acoustic ground truth.

On 2026-11-08 one warm x86-64 Linux host run synthesized four short English
sentences with the same Phonon model used by the app and aligned each complete
waveform with the staged unsigned-int8 CTC model. It then reran the same CTC
model on 0.5-second PCM prefixes with oracle-selected transcript prefixes.
The completed word's full-sentence end had to precede the prefix end by at
least the stated margin. The threshold of 80 ms below is an exploratory
comparison threshold, not a validated quality requirement.

| Oracle margin | Prefix runs | Boundary observations | More than 80 ms from full result | Maximum difference |
| --- | ---: | ---: | ---: | ---: |
| 200 ms | 26 | 320 | 9 | 460 ms |
| 500 ms | 22 | 262 | 17 | 620 ms |

Repeated prefixes reuse the same utterances and are strongly correlated. A
larger oracle margin selecting fewer words does not ensure greater stability:
the forced alignment path and normalization depend on the prefix and target
transcript. No prefix run failed structurally, demonstrating that structural
validity alone is not a sufficient acceptance gate. The 500 ms case reached
620 ms discrepancy despite oracle transcript selection; a production system
also has to infer which words have actually been spoken. The full-sentence
alignment may itself be inaccurate. The original run and a second synthesis
run had identical reported drift for these particular phrases. A replay of the
second run's retained f32 PCM produced the same full boundaries and prefix
deltas, excluding timing fields; this does not imply all future synthesis is
deterministic. Results are in [run.json](run.json),
[run-retained.json](run-retained.json) and [replay.json](replay.json).

## Candidate design, not enabled

Keep Phonon synthesizing the entire sentence as one request, preserving its
current prosodic context and PCM sequence. A bounded producer feeds the exact
streamed PCM into a staging buffer while an independent alignment worker tries
overlapping prefixes. A new incremental CTC decoder must infer how many source
words are actually supported by the observed PCM; the existing
`align_24khz` API forces every supplied word into the audio and exposes only a
complete alignment, so it cannot safely make this selection by itself. Prefix
results could be committed only after a tested stability/confidence rule and
enough lookahead; output may begin only through a region with committed word
ranges. If the rule cannot establish the next region, retain bounded buffered
audio and ultimately fall back to full-sentence alignment. Cancellation,
audio-clock offsets, model errors, source normalization, and output queue
ordering must remain fenced to the playback session.

The PCM queue, staging buffer, maximum utterance, and alignment worker must
have explicit byte and time bounds. Repeated prefix inference competes with
the synthesizer for mobile CPU and may consume more memory or delay output;
some sentences may never meet a safe early-commit criterion. The existing
model applies global normalization to the available waveform and exposes no
causal incremental state, so prefix predictions may change with future audio.
Parallel model loading is a separate cold-start candidate, but it also needs
peak-memory and contention measurements before enabling on Android.

Before shipping, test the incremental decoder against manually annotated word
onsets and offsets across diverse voices, phrasing, punctuation, numbers,
silence and long sentences. Pre-register onset/offset error and coverage
targets, test failure and cancellation interleavings, confirm output PCM is
bit-for-bit identical to whole-sentence synthesis, and compare first audible
output, underruns, memory, thermals and battery against current playback on
representative low- and higher-end Android devices. Include blind listening
for sentence prosody and transition quality. Full-sentence CTC agreement is a
useful regression signal but cannot replace independent acoustic labels.

## Reproduction and provenance

Build with `cargo +1.97.1 build --release --offline --manifest-path
rust-mobile/benchmarks/context-chunks/Cargo.toml --bin phonon-prefix-oracle`.
Run the resulting binary with the Phonon model directory, CTC ONNX path,
vocabulary path, a writable PCM directory, and the four exact sentences in
`run-retained.json`, in that order. Set `ORT_DYLIB_PATH` to a compatible host
ONNX Runtime library. Set `PHONON_PREFIX_REPLAY=1` to reuse the named raw PCM
files rather than resynthesize. PCM is mono 24 kHz little-endian f32, retained
only under `/tmp/narrator-phonon-prefix-oracle/` in this workspace; `/tmp` is
ephemeral. The run used ONNX Runtime 1.31.1 on the host, not Android's runtime.
Run `python3 rust-mobile/benchmarks/results/phonon-prefix-oracle/summarize.py
PATH_TO_JSON` for the table counts.

Hashes (SHA-256):

- Phonon q8 weights: `a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`.
- CTC ONNX: `a4249bb7b7bcbe391be19980922b0523c0907e976a9e5d5aabfadb40fcea5058`.
- CTC vocabulary: `4178db26b3c7570f6a47f14ac6a1c7b32950b8c2800fb097287e53776934f1c5`.
- Experiment source: `3d830e37a4f7b2189afca39ee58d4552a653f36229061accf48c822b8a367b20`.
- Retained cases 0–3: `73e9689643a5412ada26724316d4d63dca4b056e26b4b879b9f3d00d65673cae`,
  `a0fd1bccce8a18fa751ec28135625f3d28f40ea4c18edf1202edc709e435ef20`,
  `bdbbec486e43ad5089b494d9a061556a1693132d3f1cba6bad7c83e13e5a5f0d`,
  `52007d931eb173387f70b9d6c599d1f4ecb1f35b5d162f4c941b160836ef0399`.
