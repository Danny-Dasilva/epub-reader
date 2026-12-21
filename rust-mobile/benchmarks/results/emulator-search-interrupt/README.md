# Search selection during active and paused playback

On 2026-11-11, an audio-disabled Android 15 x86-64 emulator with ARM translation
ran APK SHA-256 `863942c1c6fbc3c03c96ac2507d2250a89db045a21e9544423e5c497bcbbf59b`
at 720×1604 and 280 dpi. Leokani and eSpeak came from the workspace's
`prototypes/android-binder99-trace` assets. The synthetic two-chapter EPUB was
`../emulator-chapter-fence-races/fixture.epub`, SHA-256
`2e51011218bbb245525136bb4a20eb82f9069d90f8daefd54e906572a378ebc4`.

While chapter one was [playing](active-before.png), searching `A gentle` showed
a [chapter-two result while playback remained active](active-result.png).
Selecting it opened chapter two and [started a new session](active-selected.png),
which [reached completion](active-after.png). After returning to chapter one,
playback was [paused](paused-before.png); the same search showed the
[result while paused](paused-result.png). Selecting it opened chapter two and
[started playback](paused-selected.png), which also [finished](paused-after.png).

These are UI observations in one run, with no audible output. They do not prove
the transition is free of clicks, stale PCM, timing drift or races; they also do
not cover sleep timers, physical-device performance, accessibility or full parity.
