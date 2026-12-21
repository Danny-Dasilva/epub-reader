# Completion boundary and chapter sleep smoke test

On 2026-11-11, an audio-disabled Android 15 x86-64 emulator with ARM
translation and a 720×1604 / 280 dpi override ran experimental Sky APK
`9e2e5a76ea7f218fb12d53404ce7bcff2dfb41d52dc8c98f8e80f0865fbfd011`.
The synthetic [two-chapter book](../emulator-background-completion/fixture.epub)
and Leokani voice were staged.

The chapter-end timer was [armed in chapter one](armed-ready.png). Playback
paused with the reader already showing [chapter two, sentence 2 of 3](chapter-pause.png);
the [saved record](chapter-paused.json) remained unfinished. This shows a
chapter-timer boundary precision issue in this one run, not a measured audible
overshoot. After Resume, playback finished and the reader showed
[100%](resumed.png); the [saved record](finished.json) marked the final
sentence finished. Host tests cover rejecting unconfirmed, partial, empty and
cancelled final positions.

The emulator test does not establish audible timing, physical-device behavior,
precise pause location, timer reliability across runs or full parity. The
emulator, private ADB server and temporary voice copies were removed.
