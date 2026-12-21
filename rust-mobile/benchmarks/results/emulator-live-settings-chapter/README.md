# Live settings and search navigation check

An isolated Android 35 x86-64 emulator with ARM translation, 720 × 1604 / 280
dpi screen overrides and audio disabled used the synthetic two-chapter EPUB
from `emulator-chapter-fence-races`. It ran the installed experimental Sky APK
`f8e848092b2e745c5e6cd963a291a1e7994940cb415a04f475cf0e709f0f9e91`
with the workspace Leokani model
`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`
and eSpeak data staged into the disposable emulator.

Stopped chapter preparation showed [prepared, retained, queued and preparing
counts](stopped.png). During playback the [timeline and highlight](playing.png)
showed live queue and handoff counts. A timed sequence captured [active
playback](timed-playing.png), opened the [settings chapter list](timed-sheet.png),
and selected the [second chapter](timed-selected.png); a later screenshot
still showed it [stopped](later.png). This covers one interruption, not all
races or timer states.

An attempted change to suppress the heading's orange state was reverted after
inspection: the visually displayed heading is the real spoken heading; the
skipped duplicate is a hidden synthetic sentence. The subsequent search check
ran the temporary APK `5d8bf2eb9a78a0334e294d9bafbbc8ae8b596a8594964342f2e62b479ca4f02c`,
which contained that now-reverted visual-only change. During [active playback](search-playing.png),
search found a [second-chapter result](search-cross-result.png); selecting it
opened that [sentence](search-cross-selected.png) and the app later displayed
[playback finished](search-cross-later.png). The prior APK and native library
were restored after the experiment.

These observations do not establish audible continuity, word-timing accuracy,
route changes, sleep timers, accessibility, physical-phone performance, or
complete UI parity. No APK was installed on the Moto during this check.
