# Android seek readability

The Android 15 emulator ran the signed ARM64 debug APK at 320 × 640 dp with system text size set to 175%. Local Leokani prepared and retained all 24 sentences. The paused slider reported approximately 27 seconds remaining at 1× and 14 seconds at 2×. A held drag to sentence 13 at 2× previewed approximately 7 seconds remaining and exposed the same target, preparation state and estimate to accessibility. The crash buffer was empty. [Speed test](estimate-result.txt) · [Held-drag test](preview-result.txt)

The [updated screenshot](preview.png) shows `Seek 13 of 24`, `Audio retained` and `After seek · Book left ~7s` in full. The preparation state was truncated in the [previous screenshot](../android-seek-preview-duration/preview.png), taken with the same fixture, dimensions and text setting.

The purple marker has both a light outline and a dark inner stripe. At the center row of the prepared track, the updated screenshot shows orange `#d9661d`, light outline `#e5e5e5`, dark stripe `#0a0a0a`, and purple center `#a855f7` in that order. The outline and stripe are adjacent colors and have 15.72:1 contrast. The better-contrasting of the two edge colors against any defined track state has a minimum contrast of 4.32:1 in dark, 4.16:1 in sepia and 4.82:1 in light. The latter values are palette calculations. The emulator capture used the dark theme. [Palette tests](theme-result.txt)

The existing [emulator runner](../android-cached-duration-estimate/run.py) ran with `NARRATOR_DURATION_TEST=preview`. The archive, signature, Android assets and no-default-features check all passed. The local ADB server listed zero devices, so the test used a silent emulator. [APK checksum](apk.sha256) · [Asset check](assets-check.log) · [Minimal build](minimal-check.log)
