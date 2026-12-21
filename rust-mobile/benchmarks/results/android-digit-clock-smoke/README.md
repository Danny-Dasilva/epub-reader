# Android digit and position-clock build: emulator smoke

On 2026-11-08, debug-instrumented `app-benchmark-digit-clock.apk`, SHA-256
`5e267fcb016a70c3c246c51da7b9403d43028a299ec7284d0cba96b7b1968a65`, was
installed over the prior package with `adb install -r --abi arm64-v8a` on the
isolated Android 15 x86_64 reader-test AVD, with ARM64 translation, Xvfb :92,
host GPU rendering and audio disabled. No app or AVD data was cleared.

The companion normal debug APK `app-debug-digit-clock.apk` has SHA-256
`71fbda65b72d24ed774f7b569edb8898d6d8c7451a79479785f364da42a24f37`.
Both development APKs passed signature and packaged-asset checks; only the
benchmark APK was used for these emulator runs.

The updated `android-device.py` ran one trial per fixture, sequentially:

| Result | Fixture and first narrated sentence | Observed synthesis |
| --- | --- | --- |
| [Leokani](leokani.json) | `e2e/fixtures/sample.epub`, `Chapter 1: The Beginning` | 60,000 PCM samples |
| [Phonon](phonon.json) | `benchmarks/fixtures/phonon-alphabetic.epub`, `The bright lighthouse shines.` | 51,840 samples; four structurally valid ranges |
| [Phonon digits](phonon-digits.json) | [numeric.epub](numeric.epub), `The code is 1 2 3, please.` | 86,400 samples; seven structurally valid ranges |

All runs reported the first output write attempt. The numeric fixture is the
alphabetic EPUB with the first chapter's heading text changed to the stated
phrase; its SHA-256 is
`ddc57e6bbd052d3a23bf124b7e0ff4ebac106856fbe12a960004ee70383ac7f6`.
The harness verifies fixture identity and records the actual synthesis input.
The seven source ranges include distinct ranges for the three displayed digits.

This demonstrates that the model and alignment pipeline returned complete,
structurally valid results for these inputs. It does not establish that the
digits were spoken as expected, that word boundaries are acoustically accurate,
or that the clock exception branch ran. The clock fallback has a deterministic
host test, but neither that test nor this emulator run verifies physical-device
audio behavior. Emulator timings are not phone performance benchmarks.
