# Android first output submission instrumentation smoke

On 2026-11-08 the debug-instrumented `app-benchmark-output-metric.apk`
(SHA-256 `1232ca2f7098a9b34f69dd5b652a3ff10238302b63ea5e5207782a0e549c8d51`)
was installed with `adb install -r --abi arm64-v8a` on the existing isolated
Android 15 x86_64 AVD using ARM64 translation. No data was cleared. The emulator
used `-no-window -no-audio -no-snapshot -no-boot-anim -gpu host`, Xvfb `:91`,
and host GPU rendering. One trial per voice ran sequentially using the updated
capability-aware `android-device.py`; the raw events are in
[leokani.json](leokani.json) and [phonon.json](phonon.json).

The companion normal debug APK is `app-debug-output-metric.apk`, SHA-256
`1d44385d2e810bbc77083758990b17ed039780e42e8017e683515cd418a4a8d7`.
Both debug-signed APKs passed signature and packaged-asset checks. Only the
instrumented benchmark APK was used in the emulator trials below.

| Voice and fixture | First generated PCM after synthesis start | First output write attempt after synthesis start | Generated PCM to output attempt |
| --- | ---: | ---: | ---: |
| Leokani, `e2e/fixtures/sample.epub` | 1,936 ms | 1,947 ms | 10 ms |
| Phonon, `benchmarks/fixtures/phonon-alphabetic.epub` | 771 ms | 8,708 ms | 7,937 ms |

Phonon's synthesis completed 5,077 ms after synthesis start, and alignment
completed a further 3,618 ms later. Its alignment event reported four
structurally valid ranges. These are **single functional emulator trials** with
different phrases, ARM translation, an uncontrolled host, cached files, and
no audio output; the numbers do not compare voice performance, establish phone
latency, validate acoustic word accuracy, or prove when sound is audible. The
new event occurs before calling AudioTrack's write and therefore records an
attempt to submit samples, not successful playback or speaker output. It
demonstrates why first generated PCM alone does not describe the current
Phonon path, which waits for the full sentence and CTC alignment before output.
