# Short-stream app-path attempt

The goal was to exercise the actual Android playback service, Rust PCM queue, JNI `start`/`write`/`finish`, and Java `AudioTrack` drain with 1,000 synthetic silent frames. An API 35 x86-64 emulator was restarted without wiping its existing AVD. A separately built benchmark-profile debug APK was temporarily installed, but the emulator exited with code 139 and SwiftShader/SPIR-V diagnostics during GPUI startup. ADB closed before the benchmark receiver became ready. **The app-path test did not run; this attempt provides no playback, latency or audible-output result.** The separate [shell-owned AudioTrack probe](../android-short-stream-2026-11-09/) is still the strongest device evidence for the drain helper.

The original installed APK was backed up and, after a no-wipe emulator restart, reinstalled and pulled back byte-for-byte. Its SHA-256 was `8993cac6e8526a16b1ae62519203d400864e873a7b42e4e914ed852759fa18a4`. Library JSON, settings XML and the book-listing backup matched byte-for-byte; the staged normal APK and JNI library were restored and hash-checked. The interrupted attempt left one newly created zero-byte `narrator-bench-*.epub` at the test timestamp, which was removed; four older benchmark fixtures were preserved. The app was not relaunched after restoration because the renderer had crashed. The earlier attempt's test APK hash was `4e214211635d3e816a5d91fd0c34c0a4eca8977169983806cfa0c0537660923d`; it predates the final synthetic-title guard and must not be treated as a build of the final source.

## Isolated retry

`benchmark-short-stream` implies the existing debug-only `benchmark` feature, whose module rejects builds without debug assertions. It requires both an active benchmark run and a synthetic EPUB titled `Narrator Synthetic Short Stream Probe`; only then does it substitute 1,000 silent PCM frames. It is incompatible with the experimental Phonon pipeline and Leokani priming. Normal builds do not contain this injected path. The test still loads the locally installed Leokani model read-only; it does not assess synthesis quality, timing accuracy or audible output.

From `rust-mobile/apps/android`, build with the documented Android NDK environment using:

```sh
cargo +1.97.1 build --locked --offline --profile benchmark \
  --target aarch64-linux-android --features benchmark-short-stream
```

Back up the existing installed APK, staged JNI library, staged APK, app library and settings before testing. Package the resulting benchmark-profile `libnarrator_android.so` into a **separate debug APK**, save its SHA-256, and immediately restore the staged normal files. Install the separate test APK with `adb install -r` on an isolated API 31+ test device; do not uninstall or wipe the app. The normal benchmark fixture flow creates a temporary library rather than importing into the user's library. Then, from the repository root, run:

```sh
python3 rust-mobile/benchmarks/android-short-stream-integration.py \
  --serial DEVICE_SERIAL --adb /path/to/adb --test-apk-sha256 TEST_APK_SHA256 \
  > /tmp/narrator-short-result.json
```

The runner verifies the installed APK hash, creates a synthetic marker EPUB, logs its unique private filename before writing, and attempts to remove only that fixture and force-stop the app in `finally`. If the device disconnects, use the logged exact filename to finish cleanup; do not remove other fixtures. Afterward reinstall the backed-up normal APK and byte-verify it, the library, book listing and settings. A successful `synthetic_short_drain_complete` event with `started=true`, `submitted_frames=1000`, `drain_completed=true` and no error means the Java drain returned success after its playback-head check reached the submitted count; it does not establish acoustic presentation at the speaker, route latency or phonetic alignment. If the event is missing, report failure rather than inferring it from queued PCM or first-write events. The runner does not compare startup thresholds or establish underrun behavior.
