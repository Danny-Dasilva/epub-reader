# Android grouped highlight and handoff build: emulator smoke

On 2026-11-08, the benchmark APK `app-benchmark-handoff.apk`, SHA-256
`b294d0a0fdecaca47fc1c1f84a0bd14580e4f15a7857161874998898be611fe1`, was
installed with `adb install -r --abi arm64-v8a` on the isolated Android 15
x86_64 reader-test emulator, with ARM64 native translation, host GPU rendering,
and no audio output. No emulator or app data was cleared.

The companion normal debug APK `app-debug-handoff.apk` has SHA-256
`92411038f9cd815e136e3af70e5e367fb430a533d1dbbe39a35c3e6ded3d6a0d`.
Both development APKs passed signature and packaged-asset checks. These runs
used only the instrumented benchmark APK.

One native trial per fixture ran sequentially through the capability-aware
`android-device.py` harness:

| Result | First narrated sentence | PCM frames | Display intervals |
| --- | --- | ---: | ---: |
| [Leokani](leokani.json) | Chapter 1: The Beginning | 60,000 | Not counted by this event |
| [Phonon](phonon.json) | The bright lighthouse shines. | 51,840 | 4 |
| [Phonon grouped digits](grouped.json) | Ring +44 20 7946 0958. | 144,000 | 6 |

The [grouped fixture](grouped.epub), SHA-256
`ee0926de6d05a9a639d2d0f9a316c96204263fea1ce61e80a84d2ebb3aac3ff2`, is
the earlier numeric fixture with its first heading replaced by the specified
sentence. The harness recorded the exact synthesis input and reported valid,
ordered source and sample intervals for all six display ranges. These ranges
include separate `+` and `44` ranges; individual spoken digits inside each
group share a single display interval. Each trial reported its first output
write attempt.

These tests show successful import, inference and structurally valid grouped
intervals in this build. They do not induce synthesis or output failure, prove
that the digits were spoken as expected, validate acoustic boundaries, or
measure actual audible continuity or physical-device performance. Timings in
the raw translated-emulator results are not phone benchmarks.
