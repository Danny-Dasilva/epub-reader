# Playback-speed chooser and compact layout

On 2026-11-11 an audio-disabled Android 15 x86-64 emulator with ARM translation
ran synthetic EPUB checks. An initial build showed all six rates at a
720×1604 / 280 dpi override, selected 0.5× and 2× directly, kept 0.5× after
opening and dismissing the chooser, and retained 2× after restart. At a
560×1604 / 280 dpi override, the old footer clipped its Settings control
([before](narrow-ready.png)).

The final APK, SHA-256
`12232c0e06f883754d0e35383dadd1b19c318f6f32a7eb518a0370858f09e284`,
puts Settings in the reader-control row at the narrow width. Its
[chooser](final-chooser-ready.png) displayed all six presets and selected
[0.75×](final-selected-ready.png). The relocated Settings control opened a
[bounded panel](compact-viewport.png) with the timeline and player visible;
the panel [scrolled](compact-scroll-ready.png) to lower settings. A previous
build showed a 1.25× selection while the synthetic playback session was still
loading ([capture](live-rate.png)); it does not prove an audible mid-sentence
rate change.

One separate observation: after the fixture reached 100% and the app was
restarted, the library and reopened reader showed 80%, corresponding to the
last sentence's starting position. Completion is not persisted separately;
this remains a parity bug. These checks do not establish physical-device
layout, all screen sizes, screen-reader accessibility, audio quality, rate
changes during sustained playback, or full functionality parity. The private
emulator and temporary voice copies were removed afterward.
