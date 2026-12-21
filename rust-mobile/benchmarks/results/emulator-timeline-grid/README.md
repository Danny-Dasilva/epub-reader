# Chapter statistics layout

A disposable Android 15 x86-64 emulator with ARM translation and silent output ran the debug APK with SHA-256 `e9695911089d6ea6400ccd9e068fa99b472e0879406075cb8b37b264ff680478`. A synthetic 24-sentence book was opened at 360 × 640 pixels and 160 dpi, then Details was tapped. No voice was installed.

[The capture](details.png) shows chapter and book remaining time, sentence and book progress, page and chapter time in a compact two-column group. Further preparation and queue statistics remain in the scrollable panel; the playback controls remain visible. The earlier [capture](details-before-label.png) prompted shortening the time label to avoid wrapping at this size.

After resizing to 320 × 568, [the compact capture](details-small.png) shows the complete percentage and sentence count. Changing Android's system font scale to 1.5 previously returned the reader to the launcher; the updated activity stayed open and increased book text. [The reading capture](reader-large-system-text.png) shows the first line and transport after closing Details. A [slider accessibility action test](font-change-slider-test.txt) moved its value 1 → 2 → 1. Interface text and rem-based spacing are capped at 1.25× to preserve room on compact screens, so system scaling is not fully honored for controls. The enlarged status area is limited and scrollable; the missing-voice notice initially fills it above the statistics.

These are stopped-state checks of one live font-scale change. They do not validate playback, queue counts, spoken TalkBack traversal, cold start with a nondefault scale, other viewport sizes, or physical-device behavior. The emulator used its own ADB server and was removed after the test.
