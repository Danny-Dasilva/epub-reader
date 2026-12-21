# Reader benchmarks

Use the same EPUB and speech text for both implementations. Keep raw output, the
fixture hash, device/OS, app revisions, model versions, backend, trial order and
thermal state with any published result. This harness does not claim that a
desktop browser run represents Android performance.

## Current web application

From the repository root, install the project's dependencies and Playwright
Chromium, ensure the current app's Inflect model files have been downloaded,
then run the **production build** in one terminal:

```sh
npm run build
npm run start -- -p 3417
```

In a second terminal:

```sh
BENCH_URL=http://127.0.0.1:3417 node rust-mobile/benchmarks/web-baseline.mjs e2e/fixtures/sample.epub 5 > /tmp/web-baseline.json
```

Set `BENCH_CHROMIUM_PATH` to a compatible Chromium executable when it is not in
Playwright's browser cache. The optional second positional argument is the
number of trials. A fresh browser context is created for each trial. This clears
the app's persistent browser state but does **not** clear the OS page cache,
browser process cache, server caches, or reset device temperature.

Reported measurements:

- `importToFirstSentenceVisibleMs`: file input selection through parse,
  persistence, navigation, and the first visible sentence. This includes
  Playwright's file-input round trip and is not a parser-only measurement.
- `workerModelInitMs`: the existing worker's `init` to `ready` messages,
  including model fetching and initialization on the reported WebGPU or WASM
  backend. Actual network and cache conditions affect this number.
- `firstPcmDeliveryMs`: the worker's first synthesis request through the first
  output chunk or full waveform message, not time to audible output. The output
  records the request type and exact input text so it can be matched in native
  runs. The model is the current app's Inflect voice, not either new model.
- `isolatedSameTextWorker`: after the app measurement, app workers are stopped
  and the actual TTS worker is initialized again. It synthesizes the same text
  three times in the same loaded worker; the first is its first inference and
  the next two are warm in-process inferences. The PCM timing is complete
  waveform delivery, and the measurement includes message transfer overhead.

The harness intercepts worker messages for timestamps without replacing workers,
model execution or audio. It does not measure highlight accuracy, device output
latency, sentence seams, speech quality, or energy consumption. If startup or
inference fails it exits with an error instead of inventing benchmark results.

## Rust EPUB parser

Build in release mode, then run on the identical fixture:

```sh
cd rust-mobile
cargo run --release -p reader-epub --bin epub-bench -- ../e2e/fixtures/sample.epub 5
```

The parser benchmark reports parse time and output counts. It is **not directly
comparable** to `importToFirstSentenceVisibleMs`: the web figure also includes
file transfer, storage and UI rendering. Compare parser-only timings only once
the web parser has equivalent instrumentation, and compare end-to-end timings
only after the Android reader implements the same complete workflow. Check
chapter, sentence, formatting and image parity before comparing speeds.

`compare-browser-parsers.mjs` bundles the current app's parser separately and
times it and the Rust WebAssembly parser on the same in-memory EPUB in one
Chromium page. It excludes UI, storage and rendering and records output hashes
to expose parity differences. See the [observations and limitations](results/browser-parser-comparison-2026-11-09/README.md)
before interpreting its results; it is not an Android or production-UI test.
On a separate [synthetic prose fixture](results/browser-parity-prose-2026-11-09/README.md),
chapter text, sentence text, normalized formatting and block fields matched;
that narrow result does not establish full parity or user-visible performance.
An [import-to-visible comparison](results/browser-import-parity-retry-2026-11-09/README.md)
uses the same fixture but still measures different UI and persistence workflows.
A further [varied-prose comparison](results/browser-varied-prose-2026-11-09/README.md)
uses a freshly built isolated WASM package and reports both parser and import
timings, with the same workflow and parity limitations. Set `BENCH_WEB_ROOT`
when using `compare-browser-parsers.mjs` to select an isolated web root that
contains the `pkg/reader_web.js` and `pkg/reader_web_bg.wasm` artifacts.
The [six-fixture parity matrix](results/epub-parity-matrix-2026-11-09-76/README.md)
also compares image data-URL strings and positions, selected book/chapter
metadata and TOC fields. It found materially different outputs on several
fixtures, so their timings are not equivalent-work comparisons.

An in-memory parsed-cache feasibility study is recorded in
[`results/cache-study-2026-11-08/README.md`](results/cache-study-2026-11-08/README.md).
It excludes disk, rendering and phone measurements; its results have not been
used to enable a persistent cache.

Generate an additional deterministic synthetic multi-chapter fixture with:

```sh
python3 rust-mobile/benchmarks/generate-large-epub.py /tmp/narrator-synthetic-large.epub
```

The default is 24 chapters × 160 paragraphs, about 1.34 MB uncompressed but
highly repetitive and compressible. Its SHA-256 is printed; it does not model
the full diversity of real books. For import-only web runs, set
`BENCH_IMPORT_ONLY=1` on `web-baseline.mjs`. The existing app still performs
its ordinary model initialization concurrently; that work is not suppressed.

The Rust/WASM **prototype** can be served with
`python3 -m http.server 3419 --bind 127.0.0.1 --directory rust-mobile/apps/web`
after `apps/web/build.sh`; then run
`node rust-mobile/benchmarks/wasm-web-baseline.mjs /tmp/narrator-synthetic-large.epub 3`.
Use the same Chrome build and host conditions. The prototype stores original
EPUBs and has Phonon playback, while the current app stores parsed content and
initializes a different speech stack. Import-to-visible is therefore a
product-configuration measurement, not a controlled parser comparison.

## Synthetic search benchmark

On Linux, build `cargo build --release --manifest-path
rust-mobile/benchmarks/search-bench/Cargo.toml`, then run
`rust-mobile/benchmarks/search-bench/target/release/reader-search-benchmark 30000`
and `node --expose-gc rust-mobile/benchmarks/search-web.cjs 30000`. Both
generate the same synthetic sentences, run absent, late-match and common-match
queries, and cap results at 50. Rust keeps a precomputed index while current
web search lowercases during each query. RSS is a process snapshot; runtimes,
heap layout, allocator behavior and earlier transpiler allocations differ, so
absolute RSS must not be compared as application memory. These are desktop
microbenchmarks and do not establish Android search performance.

## Rust TTS

For the rotated matched-text host comparison, `run-matched-host.sh` accepts an
optional `BENCH_TTS_TEXT` environment variable; otherwise it uses its short
default sentence. The production web server and local model/runtime paths must
already be available. A [30-word run](results/matched-long-sentence-2026-11-09/README.md)
provides an example and its limitations.

Rebuild both native benchmark binaries before a new run. The runner requires
each native result to echo the requested text and checks model identity, sample
counts, rates, duration consistency, and timing boundaries in all three runs.
Both binaries reject empty or non-finite PCM. This validates the reported
measurements, not pronunciation, equivalent model behavior, or audible output.
Earlier saved results predate the added native input and sample fields and are
not compatible with the new validator.

Run the `reader-tts` benchmark on the exact `inputText` captured above, after
building the matching model backend and obtaining its model files. Record the
model revision, voice, precision, CPU/GPU backend, thread count and whether the
model was already loaded. `firstPcmDeliveryMs` and the native first-audio
metric are comparable only after verifying the same timing boundaries; neither
is audible output latency. Different models and voices represent a product
comparison, not a runtime-only comparison. Report load time, first PCM, complete
synthesis, audio duration and real-time factor separately.

```sh
cd rust-mobile
BENCH_REPEATS=3 cargo run --release -p reader-tts --bin phonon-benchmark -- ../public/models/phonon/31m-en 'Chapter 1, The Beginning'
```

## Android acceptance run

`android-device.py` is a fail-closed collection runner for a specific ADB serial.
ADB subprocess failures identify a fixed allowlisted operation such as
`adb shell am start` or `adb shell am broadcast`; labels do not include the
device serial, arguments, fixture paths, or broadcast extras. Known exact
transport errors are named; other subprocess output is not echoed in those
errors. This identifies the operation, not the underlying cause.
The capabilities broadcast omits fixture extras, which its receiver does not
use. This avoids empty shell arguments being lost when ADB joins the command;
run broadcasts instead require a validated fixture basename and SHA-256.
Debug Android events larger than 2,800 UTF-8 bytes are transported as bounded
base64 logcat chunks and reassembled by this runner. Reassembly checks the
run/event identity, exact byte count, chunk order-independent completeness and
SHA-256; missing, duplicate or damaged chunks fail the run. Events above 1 MiB
fail explicitly. The original event timestamp is retained. Small events keep
their original single-line format; raw log consumers must use the same decoder
if they need large events.
It does not guess UI coordinates or treat a process launch as proof that a book
or model loaded. Native runs require a debug APK whose Rust library was compiled
with the `benchmark` feature (see below). No connected device was available
when the runner was added; the complete device path remains unverified.

For the web side, run a production server bound to localhost at port 3417, open
Chrome on the Android device, and forward both the web server and Chrome's
DevTools socket. Keep the browser open and unlocked; the benchmark uses a new
incognito context and closes it when finished.

```sh
adb -s "$SERIAL" reverse tcp:3417 tcp:3417
adb -s "$SERIAL" forward tcp:9222 localabstract:chrome_devtools_remote
python3 rust-mobile/benchmarks/android-device.py --serial "$SERIAL" --mode web \
  --web-url http://127.0.0.1:3417 --cdp-url http://127.0.0.1:9222 \
  --fixture e2e/fixtures/sample.epub --trials 3 > /tmp/android-web.json
```

The web server must serve the **current production build** and model assets.
Record the git revision, build flags, model checksum, network, and server host
in run notes. The runner checks that the CDP socket is forwarded from the same
serial; an unsupported Android Chrome incognito/CDP or file upload explicitly
fails. `navigationToFileInputReadyMs` is a navigation in an already-running
browser, not a cold Chrome process launch. Raw `gfxinfo` can exclude native
SurfaceView rendering and raw `meminfo` is a point-in-time process snapshot,
not peak memory. The web model is Inflect; results with a different native model
and voice compare product configurations, not inference runtimes.

The parsed `gfxinfo` frame percentiles are omitted when the reported frame count
is zero or missing: some Android builds print sentinel values for an empty
histogram. Existing result files retain the parsed values from their collection
version, so use their raw dumps to identify empty histograms.

For CDP runs, the EPUB is transferred as a file payload rather than passed as
a controller filesystem path, which Android Chrome cannot access. This transfer
is included in the measured import boundary and is subject to Playwright's
payload size limit. `BENCH_TTS_TEXT`, when set, is sent to each isolated worker
synthesis and the actual requested text is recorded per request. To verify
this path with a disposable Chrome and the production app, set `BENCH_URL` and
`BENCH_CDP_URL` and run `node rust-mobile/benchmarks/test-web-baseline-cdp.mjs`.
That local check does not establish Android CDP support or performance.

When native instrumentation is available, run `--mode native` or `--mode both`
and choose `--model phonon` or `--model leokani`. The runner force-stops the
native app for each activity startup, stages a uniquely named temporary fixture
inside the debuggable app's private files using `run-as`, cleans it on exit, and does not clear library,
model, browser, or OS caches. Model files must already be installed. Combined
runs check that the native and web event streams identify the same fixture hash
and exact spoken text on every isolated worker request, with nonempty PCM.
If a later native trial fails, earlier completed trials remain in the JSON with
overall status `incomplete`. The current harness runs native trials then web trials;
it does not interleave them, so account for order and thermal drift.

### Android benchmark instrumentation

Only the debug manifest registers an explicit receiver for action
`app.narrator.reader.BENCHMARK`, scoped to package `app.narrator.reader`.
Build the Rust library for the Android debug APK with
`cargo +1.97.1 build --profile benchmark --features benchmark --target aarch64-linux-android`;
use the same NDK environment as the regular Android build, package that library
in the debug APK, and install it separately from a production release. The
benchmark profile inherits release optimization but enables debug assertions,
which may change runtime characteristics. The receiver is absent from release
manifests and requires the shell's `android.permission.DUMP`. The feature is
rejected when Rust debug assertions are off.
It must accept string extras `command`, `run_id`, `fixture_path`,
`fixture_sha256`, and `model`. `fixture_path` is a validated basename in the
app's private files directory, not an arbitrary path. All events below are one-line JSON written under
logcat tag `NarratorBench` at INFO, include the matching string `run_id`, a
string `event`, and an integer `monotonic_ns` from Android's monotonic clock.
The runner ignores other run IDs and fails on missing/duplicate events or
non-monotonic timestamps.

- `command=capabilities`: emit `event=capabilities`, with `features` containing
  `import`, `model_load`, `tts`, and `first_pcm`. The native control poll must
  declare readiness before capabilities are emitted. This is checked **before**
  the fixture is staged or any benchmark import starts.
- `command=run`: import the fixture at `fixture_path`; emit `import_start` when
  import begins and `reader_ready` only after the first reading content is
  rendered, including its verified `fixture_sha256`.
- Emit `model_load_start` and `model_ready` around actual model initialization,
  and `synthesis_start` with the exact input `text`; emit `first_pcm` when real
  PCM is produced by the TTS model, including actual `model` equal to the
  requested value. Emit `synthesis_complete` when that first utterance's full
  PCM has been generated. An absent model, import error, or cancelled playback
  must fail without emitting fabricated success events. These are generation
  milestones and do not establish when a listener hears the output.
- Newer benchmark APKs advertise `first_output_write_start` and emit that
  event immediately before submitting the first PCM buffer to AudioTrack.
  The runner then reports time from synthesis start and from first generated
  PCM to that submission point. Older APKs do not advertise it and retain the
  prior fields. Neither submission nor generation establishes when sound is
  audible: output buffering, device route, and hardware latency still apply.
- For Phonon, emit `alignment_complete` after CTC finishes or is explicitly
  unavailable, with `available`, `word_count`, and `valid_ranges`. The runner
  requires this separate event: first PCM and synthesis completion happen
  before alignment, so they do not prove word timing was produced. A nonempty
  valid-range result is still not a manual acoustic accuracy measurement.

The runner records the Android `am start -W` `TotalTime` separately from
import-to-first-render, model load, synthesis-to-first-PCM and complete
synthesis. In combined mode it explicitly sends the native first utterance text
to a fresh current-app worker for the isolated warm synthesis test; the regular
web reader's own first utterance is also recorded separately. It captures
battery, thermalservice, memory, and graphics dumps before and after each trial.
The app's instrumentation should distinguish cached versus unloaded models;
force-stop creates a new process but does not clear filesystem or OS caches.

The native trial validates model, sample rate and nonempty PCM in both the
first-chunk and completed-synthesis events. It reports complete generated-audio
duration and synthesis real-time factor (synthesis elapsed time divided by
that duration). This factor excludes subsequent alignment and output latency;
it is not a measure of audible playback or seamless multi-sentence delivery.

Use representative lower- and higher-end physical devices with documented
battery and thermal conditions. Compare equivalent release builds and perform
multiple interleaved runs with the same book, text and output device. Capture
time to first visible text, model load, time to first audible speech, synthesis
real-time factor, peak memory, frame-time percentiles, audio underruns, energy and
thermal throttling. Repeat playback through speaker, wired and Bluetooth output.
Use manually annotated audio and blind listening for word-timing accuracy and
sentence-boundary quality. Neither those measures nor physical-device results
can be inferred from the desktop benchmark.

## Manual word-boundary evaluation

For each model, independently annotate word starts and ends on the exact
generated audio, then compare those labels with the model or aligner's predicted
intervals. Do not show the predicted boundaries to the annotator. Include
numbers, punctuation, Unicode, short words and sentence boundaries, and retain
the full set of attempted words including ones with no prediction. Record the
voice, source text, model versions, annotation procedure and device route.
Set aside separate development and evaluation passages before tuning any
offsets or heuristics.

`evaluate-word-timing.py annotations.json exact-audio.wav` verifies the audio
file SHA-256 and reports coverage and absolute start/end errors for matched
words. Its input uses sample-frame offsets in the annotation's sample rate.

The `both_boundaries_within_ms` results count a word only when its start and
end are both within the stated 50, 100, or 200 ms tolerance. `matched_fraction`
uses only words with predictions; `all_reference_fraction` includes missing
predictions in its denominator. Use the latter alongside coverage to avoid
mistaking selective predictions for good overall accuracy. These thresholds
are diagnostics, not validated perceptual quality targets. When `frames` is
present, intervals extending past it are rejected.
Each endpoint summary also reports mean and median signed error and counts of
early, exact, and late predictions among matched words. Positive error means a
predicted boundary is later than its reference. These show directional bias in
the model's audio-relative boundaries; they do not measure speaker or
Bluetooth latency, display latency, or identify the cause of any bias.
Reference intervals must be ordered and non-overlapping, as required by the
annotation tool. Out-of-order or overlapping predictions remain in the
measurements and appear in `prediction_order_violations`, comparing successive
available predictions even when words between them are missing.

For supported PCM WAVs, the CLI compares `frames` against the WAV header when
the file and annotation sample rates match. It skips this check when they
differ because browser decoding may resample, and for other audio encodings.
The file hash still binds the annotation to the exact input in every case.

Example input:

```json
{
  "audio_sha256": "replace-with-sha256-of-exact-audio-file",
  "sample_rate": 24000,
  "words": [
    {"id": "passage-1-word-1", "reference": [2400, 7200], "predicted": [2500, 7300]},
    {"id": "passage-1-word-2", "reference": [7500, 10000], "predicted": null}
  ]
}
```

These numbers are an example of the format, not a measured result. The script
does not extract predictions or verify that annotations are accurate; it
cannot account for speaker or Bluetooth presentation latency. Report coverage
alongside timing error, and test end-to-end playback separately. Sentence-seam
quality still requires listening and should not be inferred from boundary
errors.

To create manual reference marks, serve `benchmarks/word-annotation/` on
localhost and open it in a browser:

```sh
python3 -m http.server 3421 --bind 127.0.0.1 --directory rust-mobile/benchmarks/word-annotation
```

Choose the exact mono recording and enter its spoken words one per line. Mark
each start and end using the waveform and zoom controls, then download JSON.
The file includes the audio hash, decoded sample rate and frame offsets;
predicted intervals are initially `null` and must be populated separately by
matching word IDs before running the evaluator. Alternatively, supply a JSON
file with the same `audio_sha256` and `sample_rate` and `words` entries such as
`{"id":"word-0001","text":"The","predicted":[2400,7200]}` to
`python3 rust-mobile/benchmarks/merge-word-annotations.py reference.json predictions.json > combined.json`.
The merge checks IDs and exact per-word text for every matched prediction, and
retains words with no prediction so coverage is not inflated. Both input word
lists must include nonempty `text` fields by default. This catches changed or
reordered labels when IDs are reused, but identical repeated words can still
be mapped to the wrong occurrence; verify their correspondence separately.
Old saved prediction files may contain only IDs and timings. Prefer generating
new predictions from the exact capture and independently marked reference;
when that is impossible, `--allow-id-only` permits missing text for legacy
files. This explicitly bypasses the text check for entries missing a label and
cannot establish correct word correspondence. If both labels are present,
even legacy mode rejects mismatches. Do not edit previous evidence to add
unverified labels. Audio decoding can resample to
the browser's 24 kHz context; convert predictions into the recorded sample
rate. Live listening through speakers or Bluetooth has output latency, so use
the waveform and replay to refine marks. This tool does not establish that a
particular person's annotations are correct.

For a Leokani sample, build `context-speak` in release mode and use
`capture-leokani.py` with explicit `--binary`, `--model`, `--config`, `--g2p`,
`--espeak`, `--text`, and a new `--output` directory. It saves the exact WAV,
raw synthesis timings, and model/G2P hashes together. Record the ONNX Runtime
and eSpeak data versions separately; they are not captured automatically. Mark
the WAV without viewing its predicted timings. If every manually entered word
exactly matches one distinct predicted source range, convert and score it:

```sh
python3 rust-mobile/benchmarks/leokani-capture-predictions.py reference.json capture/capture.json > predictions.json
python3 rust-mobile/benchmarks/merge-word-annotations.py reference.json predictions.json > combined.json
python3 rust-mobile/benchmarks/evaluate-word-timing.py combined.json capture/audio.wav
```

The converter emits the exact matched source text alongside each ID and
predicted interval, and rejects missing, ambiguous, mismatched, overlapping, or
non-matching words rather than guessing correspondence. Those cases require
explicit manual mapping, and rejected words must still count toward coverage.
This pipeline scores saved PCM boundaries, not audio-device presentation latency.

For seam diagnostics, give `context-speak` a destination ending in `.f32le`
to write the original float samples. Use the reported sample rate and frame
count. PCM16 WAV files can round nonzero low-amplitude samples to zero.

For Phonon, build the `phonon-capture` binary in `benchmarks/context-chunks`
and run `capture-phonon.py` with `--binary`, `--model` (the Q8 model
directory), `--aligner` (the Android-compatible unsigned ONNX model), `--vocab`,
`--text` and a new `--output` directory. The capture aligns the same in-memory
PCM it writes as 16-bit WAV, then records the exact WAV hash, source ranges,
sample offsets, model/voice/aligner hashes, and any alignment failure. The WAV
is quantized to 16-bit for annotation; the Android aligner receives float PCM.
It uses the same transcript normalizer and aligner as Android. Do not show the
capture JSON to the annotator. For an exact one-to-one word match, the existing
`leokani-capture-predictions.py` converter accepts this capture format too;
otherwise retain all reference words and map predictions manually. An
alignment error deliberately produces no predictions, not guessed timestamps.

An opt-in, host-only chapter-heading experiment is available as
`phonon-chapter-experiment` in the same Cargo manifest. It accepts only
standalone English `Chapter 1` through `Chapter 99` (optionally ending in
`.`, `!`, or `?`). It spells the number out *before* synthesis, feeds that
same text through the Phonon transcript normalizer and aligner, and maps all
words of the number back to its original source span. For example:

```sh
ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so \
cargo run --release --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml \
  --bin phonon-chapter-experiment -- rust-mobile/assets/android/models/phonon-31m-en \
  rust-mobile/models/wav2vec2-ctc/model_uint8.onnx rust-mobile/models/wav2vec2-ctc/vocab.json \
  'Chapter 42.' /tmp/phonon-chapter-42.wav
```

The JSON intervals are model estimates, not human labels. The rewrite changes
the spoken input and could alter pronunciation, prosody, or meaning in other
contexts. The Android app also exposes this as the default-off build feature
`experimental-phonon-chapter-headings`; see its README. Listen to paired
samples and create independent boundary labels before deciding whether to use
it in production. Headings with subtitles, Roman numerals, zero, larger numbers,
and other formats are deliberately rejected.

For a matched original/rewrite capture using the same loaded voice and the
same model files, run the experiment through the wrapper below. The output
directory must not already exist:

```sh
ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so \
python3 rust-mobile/benchmarks/capture-chapter-pair.py \
  --binary rust-mobile/benchmarks/context-chunks/target/release/phonon-chapter-experiment \
  --model rust-mobile/assets/android/models/phonon-31m-en \
  --aligner rust-mobile/models/wav2vec2-ctc/model_uint8.onnx \
  --vocab rust-mobile/models/wav2vec2-ctc/vocab.json \
  --text 'Chapter 42.' --output /tmp/chapter-pair
```

The pair contains `original.wav`, `rewritten.wav`, and `capture.json`, with
hashes, the exact inputs, spoken-word source spans, and displayed CTC intervals.
Alignment uses the same in-memory float PCM as the rewritten WAV writer; the
16-bit WAV is quantized. The original is synthesized first, then the rewrite;
the wrapper does not establish identical random state or blind the listener.
Compare pronunciation and prosody on the same output device and independently
mark the rewritten audio before drawing accuracy conclusions.

For example, from the repository root after staging the models:

```sh
cargo +1.97.1 build --release --offline \
  --manifest-path rust-mobile/benchmarks/context-chunks/Cargo.toml --bin phonon-capture
ORT_DYLIB_PATH=/absolute/path/to/libonnxruntime.so \
python3 rust-mobile/benchmarks/capture-phonon.py \
  --binary rust-mobile/benchmarks/context-chunks/target/release/phonon-capture \
  --model rust-mobile/assets/android/models/phonon-31m-en \
  --aligner rust-mobile/models/wav2vec2-ctc/model_uint8.onnx \
  --vocab rust-mobile/models/wav2vec2-ctc/vocab.json \
  --text 'The lighthouse shines brightly.' --output /tmp/phonon-new-capture
```

## Listening to sentence transitions

From the repository root, run
`python3 -m http.server 3420 --bind 127.0.0.1 --directory rust-mobile/benchmarks/listening-test`,
then open `http://127.0.0.1:3420/` and choose two recordings of the same passage
(for example, the raw concatenation
and contextual synthesis generated by `run-seam-comparison.sh`). The page
randomizes the A/B labels for each trial and can export choices, notes, file
names and SHA-256 hashes as JSON. Files stay local to the browser. Listen on the
same output device at the same volume, and record the model, voice and device
separately.

This is a listener-selected, single-pair comparison, not a double-blind study:
repeated trials replay the same recordings, which can be recognizable. It does
not compare the models on a phone unless those recordings are captured there,
and it cannot measure actual device timing or prove word-highlight accuracy.
### Android output-underrun diagnostic

The instrumented Rust benchmark build emits `output_underruns_before_drain`
when the playback producer ends, provided an output track was started. The
`baseline` snapshot is taken just before the first write attempt and `end`
after the last queued write, before draining. `delta` is their nonnegative
difference, or `null` if either reading is unavailable or the count decreases.
These are Android AudioTrack underrun counts, not durations or direct measures
of audible gaps. The window can include startup and excludes the final drain;
it can also be shortened by cancellation or output failure. A missing event or
`null` is not zero, and zero does not establish seamless or natural speech.
The default `android-device.py` first-audio trial completes before this event;
use `--wait-for-underruns` to capture and validate it for the matching run ID.
The event also reports session-alive, output-failure and producer-error flags;
none establishes that the final drain completed. Compare
devices only with a defined fixture, playback state, route, warm-up and thermal
conditions, and validate sentence transitions by listening on physical devices.

