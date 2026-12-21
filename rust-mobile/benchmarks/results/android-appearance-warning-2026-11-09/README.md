# Appearance confirmation and alignment warnings

Applying imported appearance during playback previously set the shared status
to `Applied imported appearance.`. The playback warning owner preserved that
unrelated status indefinitely, so it could hide the current and subsequent
unavailable-highlighting warnings. No automatic clear existed in that path.

The exact success notice can now be replaced by an active alignment warning.
If no warning applies, it remains visible for two seconds of watcher time
and then returns to the sampled Playing, Paused, or Loading state. Other
notices and errors keep their prior ownership rules. Stopped playback has no
watcher and retains the confirmation until another action changes it.

Eight host tests passed, including active/future warning replacement,
confirmation duration and all three sampled playback states, and protection
of unrelated errors. The desktop suite, which shares this status module,
passed 29 tests with 3 native-output tests ignored. Android aarch64 type-checks
passed for the default feature set and `benchmark-sentence-tap`, using Rust
1.97.1 and the benchmark profile. At the time of those checks no APK was built or installed for this
change. The duration is measured from the first watcher observation of the
confirmation; a real device may schedule that observation later. No physical
playback, audible audio, or word-boundary accuracy was tested.

## Isolated normal-feature APK

A subsequent offline optimized aarch64 Rust build and separate debug Gradle
package produced `/tmp/narrator-warning37-apk/gradle/app/build/outputs/apk/debug/app-debug.apk`
with SHA-256
`5684b4d66319d3bdc0de003b19d6bc9ca68c243644a7c1eda2f527de1000039e`.
Its narrator library SHA-256 is
`61cf10529ea7fe59cb63f65ff52f0f118f331ff570071f8d48eee606200b6d80`,
matching the freshly built stripped library. The APK asset verifier passed.
A selected manifest of 329 Rust and crate files plus five additional Android
files (manifests, Java source, and staged artifacts) matched before and after build/packaging;
this is not exhaustive dependency provenance. The existing workspace APK and
staged JNI remain unchanged. The candidate was not installed or run, and
`/tmp` artifacts may not persist.
