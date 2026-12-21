# Experimental cold CTC overlap: translated-emulator comparison

On 2026-11-08, an isolated Android 15 x86-64 `reader-test` emulator used
ARM64 native translation, host GPU rendering and disabled audio. We installed
the serial benchmark APK and the opt-in `benchmark-cold-align-overlap` APK
with `adb install -r --abi arm64-v8a`. No app or emulator data was cleared.
The Phonon fixture `phonon-alphabetic.epub` had SHA-256
`cd70d1caf661d9ae385530e1ef08ce18405a3d85e1d80b259d0edf1799b8ef03`;
each run synthesized `The bright lighthouse shines.`

Each trial used `am start -S`, restarting the app process and its model
caches; operating-system file caches and prior app data were not reset.
The order was randomly shuffled once with seed 20261108: serial, overlap,
overlap, serial, overlap, serial. APK, fixture and harness SHA-256 values
were recorded before and after and match. The raw result files retain every
event, environment snapshot and installed-package hash.

| Mode | Model-load start to first output-write attempt, ms |
| --- | --- |
| Serial | 9,788.4; 9,474.4; 9,431.3 |
| Experimental overlap | 9,085.5; 9,153.0; 9,238.5 |

These are three observations per mode on a shared, uncontrolled host. The
experimental median is 321 ms lower in this small emulator sample; this does
not establish an Android phone, thermal, power, or audible improvement.
`first_output_write_start` is an attempted AudioTrack write, not the time the
listener hears sound. The experimental `model_ready` event precedes CTC load,
so it is intentionally not compared to the serial event. Experimental worker
load durations were 672, 718 and 681 ms. Both paths produced 51,840 PCM
frames and four structurally valid word intervals per run; the four interval
boundaries were identical across these six captures. PCM was not retained or
compared; these observations do not validate acoustic timing or sound quality.

After-inference PSS point snapshots were approximately 609–611 MiB for
serial and 611–613 MiB for overlap. They are not peak memory measurements,
include emulator/translation overhead, and cannot establish phone memory
impact. Model session construction and CTC calls remain non-preemptible; the
experimental path rejects sentences over 20 seconds instead of truncating.
See `apps/android/EXPERIMENTAL-COLD-ALIGN.md` for cancellation, memory and
other caveats. This opt-in feature is **not enabled** in the normal APK.

One additional [Leokani serial smoke](leokani-serial.json) produced 60,000
PCM frames from `e2e/fixtures/sample.epub`. It is a functional check, not a
voice performance or sound-quality comparison.

Reproduce using the two prebuilt debug APKs and a selected isolated emulator:

```sh
export PATH=/path/to/android-sdk/platform-tools:$PATH
export ADB_SERVER_PORT=5048
bash rust-mobile/benchmarks/run-cold-align-emulator.sh emulator-5580 \
  /absolute/path/to/app-benchmark-drain-rowmap.apk \
  /absolute/path/to/app-benchmark-cold-overlap.apk /tmp/new-overlap-result
```

The ordinary APK was SHA-256
`5b82b8b95317eea5886ab926f69f35c36e5155e9cf94838bae0c13fee21fb30a`,
and experimental APK was
`5dd7a8aa6c800202a2ca4a7afb4ddfc5c44acc92627bdc2e83ad146c46ce2916`.
The companion normal development APK `app-debug-drain-rowmap.apk` was
`0cf89ebe39671d7e1cf0efb23e377792a9dfa3510320a9b6b8b35f948dd375ae`;
it was packaged from the same default-feature runtime but not used for these
instrumented trials. All three APKs passed signature and asset checks.
The comparison does not replace physical-phone measurements, sentence-seam
listening, independent word-boundary annotations, or cancellation/failure
instrumentation on real devices.
