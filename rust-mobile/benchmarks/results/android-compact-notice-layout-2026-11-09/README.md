# Compact Android notice layout

The playback and installer notice containers now resist flex shrinking and use
height-bounded vertical scrolling. This is intended to reserve the wrapped
notice height between the reader and controls while keeping longer text
reachable. The normal-feature ARM64 debug candidate built offline and passed
asset verification; its SHA-256 was
`dc387dc5027008e9f6fe61ee494886802e3bf068f289011b977661aacae1f049`.

A new disposable API 35 x86-64 emulator used ARM translation, software host
graphics, and disabled audio. No previous AVD or user data was used. At
320×640, density 160, a synthetic imported book and staged Phonon model with
no aligner produced the same three-line global warning shown in the previous
[overlap observation](../android-warning-appearance-playback-2026-11-09/).
The notice lines and settings labels appear visually separate in the sampled
[26px Sepia screenshot](narrator-status38-large-warning.png). There is a
clipped fragment of the last reader line immediately above the warning; no
instrumented bounds or pixel-level attribution was captured, so this does not
prove all glyph overlap is eliminated. The settings were scrolled to and the
appearance action tapped; playback was paused and a [reader swipe](narrator-status38-scroll.png)
advanced from sentence 10 to sentence 13.

A [synthetic malformed EPUB](fixture-long-error.epub), SHA-256
`a57ed9885be663a118045b66ceb271070d4724fe1c6664f68bb229978d0471f7`,
produced a deliberately long missing-entry error. Its bounded [initial notice](narrator-status38-long-notice.png)
was scrolled to reveal the [final line](narrator-status38-long-scrolled.png),
while the bottom controls remained visible. The Open control was used to start
that file-picker flow. This is one long error, not exhaustive accessibility or
all-content testing; the separate installer notice was not exercised.

At a 640×320 viewport, the reader had little visible space with optional
settings open ([screen](narrator-status38-landscape.png)); hiding them exposed
reader text and kept the warning visible ([screen](narrator-status38-landscape-hidden.png)).
With landscape search focused, Android's on-screen keyboard [covered the search
field and warning](narrator-status38-ime-open.png). The normal app does not use
the benchmark-only IME viewport experiment, so this existing IME issue remains
unresolved. The test does not establish physical-device behavior, TalkBack,
full warning accessibility, playback sound quality, or acoustic word accuracy.

The emulator and display were stopped and only this test's AVD directory was
removed. The fixture, app data, and downloaded model in that AVD were synthetic
or separately staged; earlier AVDs and recovery backups were not accessed.
