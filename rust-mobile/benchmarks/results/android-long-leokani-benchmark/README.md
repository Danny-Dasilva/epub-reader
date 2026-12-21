# Experimental long Leokani path: translated-emulator check

On 2026-11-08, separate debug-instrumented baseline and opt-in
`benchmark-long-leokani` APKs were installed with `adb install -r --abi
arm64-v8a` on the existing isolated Android 15 x86-64 `reader-test` AVD. It
used ARM64 native translation, host GPU rendering, and no audio output. No
app or emulator data was cleared. The artificial EPUB fixture is
`benchmarks/fixtures/leokani-long-phrase.epub`, SHA-256
`033d4ecd4ed80d8590d10feeea8fe676f7d248797e609525f1b1aaef20db5df0`.
Its first sentence consists of 99 space-separated `w` words, 198 characters.
The ordinary parser retains it as one sentence; on the host its contextual G2P
output contains 990 model tokens. This fixture is deliberately contrived and
is not a representative reading passage.

- The [baseline](baseline.json) imported the fixture but returned an
  **incomplete** benchmark result after its 35-second event timeout: no
  first PCM, output-write or synthesis-complete event appeared. The captured
  [screen](baseline-screen.png) displayed the explicit error `phoneme phrase
  exceeds 400 tokens; split at a phrase boundary`. That failure is expected;
  it is not a successful synthesis benchmark.
- The [experimental run](experimental.json) synthesized the same exact first
  sentence in three chunks, returning a total of 1,246,200 PCM frames at
  24 kHz; first PCM and first output-write-attempt events were observed.
  The harness reported complete; its synthesis-complete timestamp includes
  bounded-queue backpressure and is not pure inference time.
- The opt-in build also completed a [short Leokani smoke](short-smoke.json)
  on `e2e/fixtures/sample.epub`, generating 60,000 frames with the ordinary
  non-split code path. [Filtered benchmark events](bench-events.log) are
  retained. Model and library files were not reset between runs.

The experimental APK SHA-256 was
`ef4593a70746cddad86865e6cf004f252be595025e482bd0155f7d78f3b82f1b`;
the baseline APK SHA-256 was
`0c492b546a4ce7d4b145e0740e0ec387742c8f2789391ff7f5a2f755141c60f0`.
The companion normal debug APK `app-debug-long-prep.apk` was
`9441a6c56d3732d23a855ecc1b1bf484be4c73b357155a0088df02fd56186b56`;
it was not used in the instrumented runs. All three development APKs passed
signature and packaged-asset checks.
The sample EPUB SHA-256 was
`95852307fe00567b0ddb1b7cfea0c574490cb0fdb94028ad2b5f6eccdc05a583`.

On the host, the exact frontend and model separately produced 990 tokens for
the fixture and verified local chunk/source mapping and cooperative
cancellation. Another real-model test streamed 495 tokens and structurally
mapped all 84 words across chunks. Neither test establishes acoustic word
accuracy. The emulator test did not capture or listen to the audio, validate
word highlight timing, measure peak memory, or reproduce physical-phone
performance. Independently synthesized chunks reset model context and can
change prosody; the normal Android build keeps this experimental path off.

## Subsequent normal-path promotion

The long-phrase path has since been promoted into the normal Android reader.
The standard `benchmark` build, without `benchmark-long-leokani`, imported the
same fixture and emitted `long_phrase_chunked: true`, three chunks and
1,246,200 frames; see [production.json](production.json). The instrumented
APK SHA-256 was
`744fe1a67e953f36375512d5587aae10701e0ebcde8e7c60ef23db2c211b690a`.
The emulator and audio limitations above still apply. In particular, this
functional result does not establish how the chunk seams sound or whether
word boundaries are acoustically accurate. The earlier statement that the
normal build kept the path disabled describes the older APK in that run.

To repeat, install the corresponding APK without clearing app data, set
`ADB_SERVER_PORT=5048`, and invoke `android-device.py --serial emulator-5580
--mode native --model leokani --trials 1 --timeout 300 --fixture
rust-mobile/benchmarks/fixtures/leokani-long-phrase.epub`. The baseline run
should be interpreted as incomplete if it emits no PCM; inspect the UI error
and log rather than treating timeout as a successful result.
