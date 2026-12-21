# Leokani grapheme guard: Android emulator smoke

On 2026-11-08 the debug-instrumented `app-benchmark-grapheme.apk`, SHA-256
`5e0e89a69ce0565a3badbdd9e2fcbc3971516c76a921a949ef3889bf41192885`, was
installed using `adb install -r --abi arm64-v8a` on the existing isolated
Android 15 x86-64 `reader-test` emulator. ARM64 native translation and host
GPU rendering were used; audio output was disabled. No app or emulator data
was cleared. The companion normal debug APK `app-debug-grapheme.apk` was
`8d853998ba96ed11eb326ed3669c5fa638cc9d7a5936fa2cbe364387731b6e20`;
only the instrumented APK was used in these tests.

One native trial per fixture completed through `android-device.py`:

| Result | First narrated sentence | PCM frames | Observation |
| --- | --- | ---: | --- |
| [Leokani](leokani.json) | Chapter 1: The Beginning | 60,000 | first output-write attempt recorded |
| [Phonon](phonon.json) | The bright lighthouse shines. | 51,840 | four structurally valid display ranges |
| [Leokani decomposed text](decomposed.json) | Café next. | 36,600 | first output-write attempt recorded |

The [decomposed fixture](decomposed.epub), SHA-256
`0a4baa56d3742e9a6002b13d6855ca37a89415f17f4e55de73633eb99f30746e`,
is the alphabetic fixture with its first heading replaced by `Cafe` followed
by U+0301, then ` next.`. The actual synthesis event retained that decomposed
input. A later [screen](screen.png) showed the heading rendered, a warning
that some words could not be highlighted, and a later ASCII word highlighted.
The screen was captured after the first phrase; it does not identify which
mapping caused the warning or prove the grapheme guard was exercised. The
isolated Rust regression deliberately supplies a mapping ending inside the
combining grapheme, verifies it is omitted, and verifies a valid neighboring
word remains mapped.

The emulator checks do not measure physical-phone performance, audible output,
speaker synchronization, or acoustic highlight accuracy. The model-specific
word-range instrumentation is not emitted by this Leokani benchmark path.
