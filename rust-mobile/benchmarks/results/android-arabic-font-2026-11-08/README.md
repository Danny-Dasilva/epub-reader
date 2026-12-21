# Android Arabic font fallback: build and emulator smoke

## Final formatted-source rebuild

The artifacts below in the Android Gradle output directory supersede the
pre-format builds documented later in this file. Both are debug-signed, passed
APK signature and asset verification, and use the same font and license.

| Artifact | SHA-256 | Native library SHA-256 |
| --- | --- | --- |
| `app-debug-arabic-font.apk` | `56eb76db28acca8d254eac9801dbf536f7998071a1d2058e696e9556fbbfa1b1` | `69a43f26765487560c01d0e0ce9179986533def7252ef0c13d421a87811d93c0` |
| `app-benchmark-arabic-font.apk` | `6817d0bd9767dfdb30e93636c01270adbb246fbfea521e8fc49ecc8c0456fae5` | `c590ededf5c7730d42be2265fec60b46be5306d2ff1cc976fa510757ac60affd` |

The final normal APK installed and opened an EPUB on the isolated emulator;
see [final normal smoke](final-normal-smoke.png). The final benchmark APK was
installed for the [Leokani](leokani-final.json) and [Phonon](phonon-final.json)
functional runs. The source `lib.rs` SHA-256 after formatting was
`84ec643cf9bfc795ad744e7da2d24afb618db5de651c13320f8820edb7a33888`.
These results do not establish audible quality or physical-device performance.
After packaging, workspace formatting reordered two imports inside the
`#[cfg(test)]` module of `apps/android/src/model_cache.rs`. The APKs predate
that test-only source formatting; no runtime code was changed by it.

## Earlier pre-format builds

Built 2026-11-08 with Rust 1.97.1, Android NDK 27.1.12297006 and the API 26
ARM64 linker. Both artifacts are debug-signed; the normal Rust library uses the
release profile and the benchmark library uses the optimized, debug-assertion
benchmark profile. They are not production releases.

| Artifact | SHA-256 |
| --- | --- |
| `app-debug-arabic-font.apk` | `07981cc437085f5ea2a7446b41b1dab1bc1f752ed6a68c600f9444bf54b2b3d8` |
| `app-benchmark-arabic-font.apk` | `11388d2cbd259e9cb3e2b768d3c10d7da1537b363e0b6010d46a543a868375c1b3` |

Both APK signatures verified. `scripts/verify-android-apk.sh` confirmed staged
ORT/eSpeak assets, the exact embedded Noto font bytes and its packaged license.
The narrator native library extracted from each APK matched the corresponding
Rust build; their SHA-256 values were `c86d1a0d7d22ed3c9dd1532223ee7bf4276a563e44e0bcc5e6fcd2deb060eb50`
and `4d599900c988d82ab750a84d12c4a3f558f501056507f4f7bc88a5bbf1680edf`.
The normal JNI staging and `app-debug.apk` were restored after packaging.

Post-build source hashes: Android `Cargo.toml` `fcbd76326539e51e32d6266b63d6c91e2bd6f51fbb28be44a74313ac04bf37e3`,
`Cargo.lock` `f5979497af3253d24011b29190e5ecbf499c417cf8a5f2da610679d818774c42`,
`src/lib.rs` `55b62b9c63b792767b3d9ae4791a05188206cc2a1d0c409f8f7f804d84e92939`,
vendored WGPU `cosmic_text_system.rs` `38ec7b6a4f735539b5a10bba583802a3db00c299ae64eceebdfaa1eed8cc0bd7`,
and font `8c67eaa2f0086872628fc3f7f760386f83c8be5c5e9a1ba3a38891237b2ac7cb`.
The workspace was not independently frozen or committed; these hashes are not
proof that every source file was unchanged throughout the build.

An isolated Android 15 x86_64 Google APIs emulator used ARM64 translation,
KVM, host graphics and disabled audio. After installing the benchmark APK with
`--abi arm64-v8a`, `android-device.py` completed the synthetic EPUB/Leokani
smoke in [leokani.json](leokani.json) and the alphabetic EPUB/Phonon smoke in
[phonon.json](phonon.json). Leokani generated 60,000 PCM frames. Phonon returned
four structurally valid source/sample word ranges. These runs do not establish
audible quality, word-boundary accuracy, or physical-phone performance.

The exact benchmark APK also opened a synthetic EPUB containing `alpha سلام
عالم end`; the [screenshot](production-arabic-text.png) shows Arabic glyphs
rendered alongside Latin. The on-screen warning correctly reports unsupported
spoken text: the English TTS/alignment models do not demonstrate Arabic speech
or highlighting. This screenshot does not prove correct mixed-bidi wrapping,
word highlighting, other scripts, device fonts, accessibility or frame cost.
The same pre-format APK rendered [mixed Latin, Arabic and Chinese text](production-mixed-scripts.png)
on this emulator; this is a glyph smoke, not a comprehensive script test.
Earlier isolated highlight-patch screenshots used a synthetic selection and
are separately described in `../../../prototypes/highlight/rtl-experiment/README.md`.

On the development host, four real-font regression tests passed: Arabic-only
cmap resolution, Latin-primary/Arabic-fallback selection, retaining a primary
face that already covers Arabic, and Latin behavior with a missing optional
fallback. See `../../../apps/android/assets/fonts/README.md` for the test
command, bundled-font provenance, and startup-timing limitations.
