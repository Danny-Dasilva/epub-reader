# Moto chapter-picker smoke — 2026-11-11

The isolated `android-ui109` benchmark-feature debug APK was built offline, passed the packaged asset check, and was installed as an update without clearing app data. The synthetic two-chapter fixture is `two-chapters.epub` (SHA-256 `a6286fbe9c6815c7af9e0d3711557cc2e30de61790bdfd9ef6126c30fd20ab99`). The benchmark controller opened it and completed a Leokani run; see `benchmark.json` for timing and limitations.

After the device's previously documented 16 KB compatibility warning was dismissed for the session, `chapter-list-open.png` showed both chapters and the second marked current. Selecting the first entry produced `chapter-first.png`, showing First Island, chapter 1 of 2, with playback stopped. This confirms one direct selection after playback ended. It does not establish behavior during playback, for image-only chapters, long lists, accessibility services, or persistence after a restart.

The source received two small follow-up corrections after this APK was built: chapter selection now uses a chapter-specific status message, and starting a file picker closes the chapter list. The follow-up source passed the Android metadata type-check but was not installed or exercised in this run.
