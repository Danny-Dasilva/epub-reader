# Android IME viewport candidate (isolated)

The [candidate patch](candidate.patch) makes the existing application-level
IME viewport bridge available in normal builds on Android API 30+. It
calculates overlap between the IME's bottom inset and the content view in
screen coordinates, so a content view already resized above the keyboard is
not reduced a second time. A capacity-one notification coalesces inset updates;
existing animation/focus handling sends the final inset on dismissal. The
player bar is temporarily hidden when a landscape keyboard leaves less than
240 logical pixels; search, Find, Close, and a notice retain the available
space. Android API 26–29 retains existing behavior, including the known
keyboard-overlap problem. This is an application-level bridge, not a GPUI
platform-insets implementation.

A standalone Java geometry test passed for fully overlaid, already resized,
partially resized, hidden, not-yet-laid-out and overflow inputs. The isolated
normal-feature Rust release build and offline debug APK build passed. The
sampled UI test used APK SHA-256
`899480e9486d412b5d97015a3349fa8e7429203605ed0e539caa384f027c0de2` on a
new disposable 320×640 API 35 x86-64 emulator with ARM64 translation, Gboard,
software-rendered host graphics and disabled audio. The APK was built from an
earlier isolated source snapshot; it is not a current-source release.

Portrait search appeared above the keyboard ([image](narrator-ime39-portrait-open2.png)).
In a synthetic imported book, Gboard query `gh` returned 15 matches and opening
a result selected sentence 1 ([reader](narrator-ime39-result-open2.png)). In
landscape with a missing-model notice, search/Find/Close and the notice appeared
above the keyboard ([image](narrator-ime39-v2-landscape.png)); Find restored
the full viewport and displayed results ([image](narrator-ime39-v2-results.png)).
Back restored the viewport with `gh` retained ([image](narrator-ime39-v2-back2.png)).
Rotating back to portrait with the keyboard open retained the input and results
([image](narrator-ime39-v2-portrait-rotate.png)). Home/resume retained the
visible keyboard layout. Android inset logs are in [insets.log](insets.log):
on this emulator the content view was full-height, with 259 px portrait and
214 px landscape IME overlap, and zero after dismissal. A runtime test where
Android actually resizes the underlying content view was not available.

After these checks, Java's `installIfRequested` method was renamed to `install`
and comments updated without changing the logic. The final isolated APK
SHA-256 was `212016067ea4f5bc94fc29db219ab84f3aa30d031a9d30afa3b64182576f4992`;
it installed, launched, and opened the portrait keyboard
([image](narrator-ime39-final-portrait2.png)). The comprehensive landscape
sequence was run before that name-only Java change.

This is one emulator and keyboard, not evidence for physical devices,
API 26–29, floating/split keyboards, multi-window, accessibility, process
recreation, unusual inset animations, frame pacing or acoustic audio behavior.
Do not infer that landscape playback controls remain visible while the IME is
open: the candidate intentionally hides that bar in the tight layout. The new
AVD and its display were stopped and only the new AVD directory removed; no
previous emulator data or backups were accessed. The patch has not been applied
to the shared source. Its intent and scope should be reviewed before promotion.

The candidate patch SHA-256 is
`796461e523add77606196a02060936a899b971c6ce2867c8c28f5ebaeba11ed5`;
[selected candidate source hashes](candidate-source-sha256.txt) were recorded
after testing and do not prove source immutability throughout the build. From
the repository root, `git apply --check` succeeded for the patch. The standalone
geometry test can be rerun after applying it with:

```sh
mkdir -p /tmp/narrator-ime-geometry-test
javac -d /tmp/narrator-ime-geometry-test \
  rust-mobile/apps/android/gradle/app/src/main/java/dev/gpui/mobile/ImeOcclusion.java \
  rust-mobile/apps/android/gradle/app/src/test/java/dev/gpui/mobile/ImeOcclusionTest.java
java -cp /tmp/narrator-ime-geometry-test dev.gpui.mobile.ImeOcclusionTest
```

## Applied source checks and current-source build

After applying the candidate patch to the shared workspace, the plain-Java
`ImeOcclusionTest`, `ImeAnimationGateTest`, and `ImeInsetDeduplicatorTest`
all passed; `ImeViewportProbe.java` and its helpers also compiled against
Android API 36. Android aarch64 type-checks passed with the normal default
features and with `benchmark-sentence-tap,benchmark-ime-viewport` combined,
using Rust 1.97.1, NDK 27.1.12297006, offline locked Cargo, and the benchmark
profile. The optimized normal-feature aarch64 Rust build and a separate offline
debug Gradle package succeeded.

The separate current-source APK at
`/tmp/narrator-ime39-current-apk/gradle/app/build/outputs/apk/debug/app-debug.apk`
has SHA-256
`2b8a377a81681f07c3d10959dc4628fff5a9e1f68d89a243462970535f36bee8`;
its packaged narrator library SHA-256
`dadfb3f25a519bf35b58541e3e08e09b90df42894fc54b4c30aefbbca59a46fd`
matched the freshly built stripped library. Bundled native/font asset checks
passed. [Selected source hashes](current-source-sha256.txt) for 362 Rust,
Java, manifest, font and Cargo files matched before and after; this is not
exhaustive dependency provenance. The staged workspace APK and JNI library
remained at SHA-256 `5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`
and `d5faf045a0b36832ccf945c2a1eae8cd37122d772fd970001f2a77b7f03a8afd`.
This latest APK was not installed or run; the UI checks above used the older
isolated candidate. The temporary APK may not persist.

## Current-source APK smoke

The current-source APK SHA-256
`2b8a377a81681f07c3d10959dc4628fff5a9e1f68d89a243462970535f36bee8`
was subsequently installed on a separate freshly created API 35 x86-64 AVD
with ARM64 translation, host software graphics and disabled audio. The test
imported the same synthetic backup used above and opened its synthetic book
([landscape book](narrator-ime39-current-book.png)). In landscape, the search
input, Find and Close were visible above Gboard
([keyboard](narrator-ime39-current-keyboard.png)). Entering `gh` through Gboard
and tapping Find dismissed the keyboard, restored the viewport and showed 15
matches ([results](narrator-ime39-current-results.png)). Tapping the first
result opened sentence 1 ([reader](narrator-ime39-current-result-open.png)).
This is one no-warning smoke sample, not a measurement of physical-device,
floating-keyboard, API 26–29, animation, accessibility, audio or performance
behavior. The disposable emulator and display were stopped, and only its own
AVD data directory was removed. No previous AVD or backup was accessed.
