# Current Android APK emulator smoke

On the existing API 35 x86-64 `reader-test` emulator, started without wiping,
the isolated normal-feature candidate APK SHA-256
`87efa0aeba46869db0323d6cb7da1fd363cc4405b7a385804b7280a4e4cb647e`
installed over the test app, launched, showed the library, and opened the
existing `Test Book for Playwright` at its saved chapter. The app process
remained present through the reader capture. See [library](library.png) and
[reader](reader.png). The emulator used software rendering and disabled audio.

Before installation the original APK and all `files/` and `shared_prefs/`
contents were backed up, and each regular file was hashed. After the test the
original APK was reinstalled and pulled: it matched its backup byte for byte
(SHA-256 `5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`).
The sorted per-file hashes before and after the test matched, so no app data
restoration was needed. The emulator was not wiped.

This limited smoke verifies installation, rendering and opening one preexisting
book on one emulator. It does not test playback, word timing, highlighting,
latency, real-device behavior, or audio quality.
