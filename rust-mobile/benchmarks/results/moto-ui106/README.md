# Android chapter timeline smoke — 2026-11-11

Fresh isolated benchmark-feature debug build from `rust-mobile/apps/android-ui106`; the native build and offline APK packaging passed, and `rust-mobile/scripts/verify-android-apk.sh` verified its packaged native assets. APK SHA-256 is recorded in `rust-mobile/apps/android-ui106/apk.sha256`. Installed as an update on the Moto G 5G 2025 without clearing app data.

The synthetic lighthouse EPUB was run with Leokani. `leokani.json` reports a completed controller run, synthesis-to-first-output-write 316.75 ms and zero pre-drain underruns. This single observation does not establish audible continuity or highlight accuracy.

The initial screenshot `reader.png` shows the 4-sentence chapter at sentence 4. Taps near the track's left and right ends produced `seek-left.png` (sentence 1) and `seek-right.png` (sentence 4). This verifies two taps in a four-sentence chapter with playback finished; it does not verify long-chapter mapping, drag, accessibility, seeking during playback, or queue/loading states. The screenshot also shows that settings consume substantial vertical space on this device. The displayed percentage counts sentences before the current one, so even after playback finishes it reads 75% on sentence 4 of 4; completion presentation needs improvement.
