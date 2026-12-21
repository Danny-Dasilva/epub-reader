# Reader layout check — Moto, 2026-11-11

The isolated `android-ui119` APK uses the current Android reader source with the existing benchmark feature; it was built offline, passed the staged asset verification, and was installed without clearing app data. The synthetic EPUB was opened with Leokani. The normal 15/30-minute sleep timer remains unchanged.

`reader.png` shows settings collapsed, more space for book text, chapter progress and the primary playback action. `settings.png` shows the expanded settings panel. After closing settings, a tap on the timeline moved the reader from sentence 9 to sentence 20 (`seek.png`); tapping the primary playback button paused it (`paused.png`). The benchmark controller reported a complete single trial, but this layout check does not establish audio quality, highlight timing accuracy, accessibility, or performance across screen sizes. The app was returned to the library after testing.

The Android native-library compatibility warning was dismissed for this session only. More visual and accessibility work and full functionality parity remain before assigning a UX score.
