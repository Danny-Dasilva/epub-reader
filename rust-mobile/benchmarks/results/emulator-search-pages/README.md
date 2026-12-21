# Search and progress page-label smoke test

On 2026-11-11, an audio-disabled Android 15 x86-64 emulator with ARM translation
ran APK SHA-256 `cbaeb6ec7e452e86b91410f2cca2165eaf054d45f9480545d31184d482cbfe03`
at 720×1604 and 280 dpi, with no speech model installed. The synthetic
`fixture.epub` (SHA-256
`3e576503bfe96124ce9e26d6bf99978c786a3aad978f893ce6e94dffa0b6347d`)
contains more than 250 words followed by a sentence containing “Zebra”.

The reader started at [Page 1/2](reader-start.png). A live search for `zebra`
showed [Chapter 1, Page 2](search.png), and selecting it moved to the matching
sentence and displayed [Page 2/2](reader-selected.png). The progress track and
playback controls remained visible in both reader screenshots.

The first emulator had no usable ADB port because the requested port was already
in use. It was stopped and the same disposable AVD was started on a confirmed
free port. This test covers one screen size, a synthetic book and stopped
navigation; it does not establish audible playback, accessibility, larger text,
other layouts, physical-device behavior or full app parity.
