# Long Phonon audio from short mixed prose

Two synthetic English sentences combine prose with runs of distinct four-digit numbers. Their [EPUB fixtures](case-0.epub) ([second](case-1.epub)) were made by replacing only the first chapter of the earlier synthetic [long-number fixture](../phonon-alignable-long-2026-11-09/fixture.epub). The sentences are 159 and 162 ASCII characters. A host build of the current `reader-epub` parsed each exact sentence intact; [parser output](parser.jsonl) records this. Thus the production 200-character split does not prevent this class of sentence from reaching TTS. The original synthetic archive still has other chapters; these measurements use only the first sentence of each fixture.

Each sentence was synthesized once as a single Phonon request. The offline comparison aligned the same float PCM twice, first with full-utterance CTC and then with the experimental overlapping-window CTC (10-second windows, 2-second context, 6-second hop, one global transcript alignment). The reference is **full CTC, not an acoustic label**. Each row compares onset and end boundaries after merging the digit-word intervals belonging to one displayed source range; >80 ms is only an exploratory disagreement threshold.

| Audio | Spoken words | Displayed source ranges | Mean absolute difference | Maximum | Boundaries >80 ms | Full CTC | Windowed CTC |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 29.28 s | 89 | 29 | 8.97 ms | 40 ms | 0 / 58 | 1,839.6 ms | 3,207.3 ms |
| 24.80 s | 70 | 28 | 7.86 ms | 100 ms | 1 / 56 | 1,531.3 ms | 2,197.4 ms |

Both audio lengths exceed the shipping aligner's 20-second cap, so the Android production path currently plays these sentences without word highlights and reports the limitation. This experiment does not prove that Phonon actually speaks every normalized digit as expected, that either aligner is accurate, or that windowing is safe to ship. It is a small numeric-heavy synthetic sample, not a representative book corpus. See the earlier [repeated-number stress case](../phonon-alignable-long-2026-11-09/) where the same two estimates disagreed much more.

One uncontrolled Linux x86-64 run used two ONNX Runtime inference threads, local model files and a 6 GiB virtual-address limit. The 25.63-second process peaked at 1,218,072 KiB RSS, including Phonon and both alignments; this is not an isolated aligner or Android memory measurement. Source, model and binary hashes in [hashes-after.txt](hashes-after.txt) were captured **after** the run only, not verified before it. Raw float PCM remains under `/tmp/narrator-long-prose23/` and may disappear. [Raw results](result.json) contain model estimates and source ranges. No human labeling, listening, physical-device measurement, power or underrun test was performed.

## Blinded annotation

Each [case-0](case-0/) and [case-1](case-1/) directory contains a 24 kHz mono PCM16 WAV, normalized spoken transcript and audio-identity manifest. The WAV conversion clamps float PCM to [-1, 1] and rounds to signed 16-bit samples; alignment was run on the original float PCM. WAVs may be ignored by Git and must be retained separately. Listen and verify the transcript first; if it differs from the audio, edit it for annotation and map predictions manually. Do **not** inspect `result.json` or model predictions before completing labels. Use `benchmarks/word-annotation/` and the directions in `benchmarks/README.md` to label every spoken word.

After independent annotation, if the human-entered transcript exactly matches the supplied normalized words, create predictions for either model estimate and merge/evaluate them:

```sh
python3 rust-mobile/benchmarks/windowed-phonon-annotation.py predictions reference.json \
  rust-mobile/benchmarks/results/phonon-long-numeric-prose-2026-11-09/case-0/manifest.json \
  rust-mobile/benchmarks/results/phonon-long-numeric-prose-2026-11-09/result.json --kind window > predictions.json
python3 rust-mobile/benchmarks/merge-word-annotations.py reference.json predictions.json > combined.json
python3 rust-mobile/benchmarks/evaluate-word-timing.py combined.json \
  rust-mobile/benchmarks/results/phonon-long-numeric-prose-2026-11-09/case-0/audio.wav
```

Use `--kind full` to evaluate full CTC independently. The converter checks raw-result SHA-256, WAV hash, decoded sample rate and frame count, transcript text, IDs and ordered sample ranges. It refuses mismatches; it does not judge human annotation or validate actual pronunciation. Both conversion modes passed a format check with synthetic null-reference data, not human labels.

To regenerate, from the repository root with the pinned local models and ONNX Runtime available:

```sh
CARGO_BUILD_JOBS=2 cargo +1.97.1 build --locked --offline --release \
  --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml --bin phonon-windowed-alignment
export ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so
ulimit -v 6291456
mkdir -p /tmp/new-phonon-long-prose
python3 - <<'PY'
import pathlib, subprocess
root = pathlib.Path('rust-mobile/benchmarks/results/phonon-long-numeric-prose-2026-11-09')
texts = [(root / f'case-{i}/source.txt').read_text().rstrip('\n') for i in range(2)]
cmd = ['rust-mobile/benchmarks/context-chunks/target/release/phonon-windowed-alignment',
       '/tmp/epub-phonon-pinned', 'rust-mobile/models/wav2vec2-ctc/model_uint8.onnx',
       'rust-mobile/models/wav2vec2-ctc/vocab.json', '/tmp/new-phonon-long-prose', *texts]
with open('/tmp/new-phonon-long-prose/result.json', 'w') as out:
    subprocess.run(cmd, stdout=out, check=True)
PY
```

Generated audio may differ on another runtime or platform; use new directories and record fresh hashes. Run `windowed-phonon-annotation.py prepare RAW_JSON CASE_INDEX NEW_OUTPUT_DIRECTORY` to prepare each new WAV and transcript.
