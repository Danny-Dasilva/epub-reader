# Background completion and interruption smoke test

On 2026-11-11, an Android 15 x86-64 emulator with ARM translation, audio
disabled and 720×1604 / 280 dpi overrides ran experimental Sky APK
`93d4899a684c2ed849ede044ae839adb7648956568a9764c685b168a669841a1`.
The synthetic [two-chapter EPUB](fixture.epub) and Leokani assets were staged;
background playback was enabled in the emulator's private preferences.

Playback was started in the first chapter and the emulator returned to Home.
The playback service was observed active, and the launcher was foregrounded
when the app-private synthetic [progress record](saved.json) showed the last
sentence of chapter two finished and the book preview at 100%. Returning to the
reader showed [100%](restored.png). The reader activity may have remained
alive, so this does not independently prove service-only persistence after
activity destruction.

Selecting chapter one, starting playback and immediately returning to the
library produced an [unfinished first-chapter record](interrupted.json).
The [later record](interrupted-later.json) was unchanged. This is one short
interruption, not exhaustive race coverage. No audible output was checked;
sleep timers, app process death, physical devices, accessibility, accuracy and
other failure modes remain unverified. The emulator, private ADB server and
temporary voice copies were removed afterward.
