# Moto timeline details before playback

On 2026-11-11, APK SHA-256 `60878538834fa83dd53c70e2ea43a9bb46eace82523de621c27a88e7fa25ee76` was installed on the Moto G 5G 2025 without clearing data. The APK passed ZIP, signature and 16 KiB ELF-alignment checks; the device uses 4 KiB pages. The Android metadata check and three focused pace-estimation tests passed.

Using a synthetic 26-sentence chapter, `stopped.png` shows that Details is available after selecting a chapter while stopped, and `details.png` shows the expanded played count, approximate chapter time and session preparation counts. The fixture had already played in the benchmark, so the displayed prepared counts were not an empty-session check. Tapping the timeline started playback and `seek.png` shows sentence 15, a changed approximate chapter position and live handoff counts. These are point-in-time UI observations; the time is a sentence-count estimate, not a measured playback clock. The test does not establish chapter-wide preload parity, acoustic quality, word-boundary accuracy, accessibility, or layout across screen sizes.

Afterward the app was returned to the library and restarted to clear the benchmark's temporary voice choice. Stored settings remained Auto voice, dark theme, 1.25× playback and 1.00× generation speed.
