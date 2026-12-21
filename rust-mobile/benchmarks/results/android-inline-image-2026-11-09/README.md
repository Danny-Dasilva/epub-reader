# Android inline EPUB image smoke test

On emulator-5580, the debug APK with SHA-256 `fe653621fd2666c9ed1c957659cb5aced770cedba64f697b1f232ae67f6883ea` opened a synthetic EPUB with SHA-256 `519341a43d3185d78b0e2aa910bda21ab2d68ffd0c846a3ee9009bd39f818759`. The [screenshot](inline.png) shows the embedded base64 PNG rendered beneath “Inline image follows.” This tests a synthetic image on an emulator, not physical-device memory usage or all supported image types. The fixture also contains a relative archive image; its rendering was not verified by this screenshot.

The emulator's existing library JSON was backed up before the temporary test entry, restored afterward, and checked byte-for-byte against the backup. The temporary EPUB was removed and the app relaunched.
