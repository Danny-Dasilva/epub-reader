# Android benchmark logcat chunk transport

Debug events exceeding 2,800 UTF-8 bytes are now split into 1,024-byte base64
payloads with a run ID, event name, per-process chunk ID, count, original byte
length and SHA-256. The Python runner reassembles interleaved/out-of-order
chunks and verifies identity, length, checksum and complete JSON before it
uses an event. Missing, duplicate, malformed and oversized payloads fail
closed. Events over 1 MiB report an explicit transport error. Small events
remain single logcat lines and original timestamps are preserved. This is a
debug instrumentation change; it does not alter normal audio or alignment.

On the Android 15 ARM-translated, audio-disabled emulator, the previously
truncated [80-word fixture](../android-long-firstwrite-2026-11-09/fixture.epub)
produced a 7-chunk `alignment_complete` event. Its reconstructed JSON held
all 80 word records, and the runner returned `status: complete` with a live,
non-error pre-drain output snapshot. The longest captured chunk line was
1,605 bytes. [Raw log](logcat.jsonl) and [runner result](many-words.json)
are retained; these structural records are not acoustic timing validation.

The separate [195-character fixture](../phonon-alignable-long-2026-11-09/fixture.epub)
also completed, generating 954,240 frames at 24 kHz (39.76 seconds), followed
by a live, non-error pre-drain snapshot. Its first alignment event reported
`available=true`, zero words and `valid_ranges=false` ([result](alignable-long.json)).
Here `available` only means an aligner object existed; it is not a successful
alignment flag. The same fixture normalized on the host and the captured audio
exceeds the implementation's 480,000-frame pre-inference limit, but this event
does not expose the normalized-word count or error reason, so it cannot itself
prove which error branch was taken. A future debug-only outcome/reason field
could distinguish unsupported text, duration limit and model failure without
changing playback; such a field must be tested for consistency and privacy.

The test APK used the `benchmark-pipeline-first-write`,
`benchmark-sentence-trace`, and `benchmark-output-trace` features; SHA-256 was
`180dcb05b00a419cc97fab9b26ab774b1b97d1e33971924b9f3fc54ffbb37926`.
The workspace was shared during compilation, so this hash identifies the APK
but is not a frozen full-source provenance. Library JSON matched before and
after the test; the previous APK and staged JNI were restored. Pre-drain does
not prove audible or fully drained playback. No physical-device or listening
claims follow from these trials.

Run `python3 -m unittest test_android_device.py` from `rust-mobile/benchmarks`
for the decoder tests. The sender can be checked without Android:

```sh
mkdir -p /tmp/narrator-logchunks-test
javac -d /tmp/narrator-logchunks-test \
  rust-mobile/apps/android/gradle/app/src/debug/java/dev/gpui/mobile/BenchmarkLogChunks.java \
  rust-mobile/apps/android/gradle/app/src/test/java/dev/gpui/mobile/BenchmarkLogChunksTest.java
java -cp /tmp/narrator-logchunks-test dev.gpui.mobile.BenchmarkLogChunksTest
```
