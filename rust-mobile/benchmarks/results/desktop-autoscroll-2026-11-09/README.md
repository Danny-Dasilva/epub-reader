# Desktop narration auto-scroll

Desktop playback now reveals the active paragraph as narration enters it. The
session-only **Auto-scroll** control can disable this while the reader scrolls
within the chapter; changing chapters still changes the displayed chapter.
The list can reveal only a whole paragraph, so a paragraph taller than the
viewport may still leave the current sentence off-screen. Automatic following
within one such paragraph is not provided. No scrolling animation is added.

The desktop test suite passed on Linux with 35 tests passed and 3 ignored. The
ignored native-audio model tests require explicitly configured assets and were
not part of this test. The new unit test checks sentence-to-reading-block
mapping using an existing EPUB fixture; it does not exercise a GUI.

```sh
cd rust-mobile/apps/desktop
PKG_CONFIG_PATH=/tmp/narrator-pkgconfig LIBRARY_PATH=/tmp/narrator-desktop-link \
  cargo +1.97.1 test --offline
```

An additional Linux debug GUI smoke used a private Xvfb display, a copied
disposable library with the synthetic [30-paragraph fixture](fixture.epub),
Phonon, a local ONNX Runtime and an ALSA null sink. While playback continued,
auto-scroll was turned off and the view was manually scrolled away from the
current sentence ([off](off-away.png)); turning the control back on brought
the current paragraph into view ([on](on-reveal.png)). In a separate run, the
reader selected paragraph 15 at the bottom of the viewport and started playback
with auto-scroll on. No mouse or scrolling input occurred after pressing Play.
In a bounded one-frame-per-second capture, paragraph 16 was clipped below the
viewport while the [end of paragraph 15](transition-before.png) was active;
after playback advanced, the [active paragraph 16](transition-after.png) was
fully visible and the view had moved. The fixture includes digits and produced
an alignment warning, and the null sink discards the audio. This check does not
validate smoothness, speaker output, alignment accuracy, or behavior on other
desktop platforms.

The source file SHA-256 after the smoke was
`6b08a2d16d072aa66141181856d8803a00a26c2f5100417582e7c86ff1c421db`;
the fixture SHA-256 was
`ac991fcd5468dd047b66c19f946df14e5d798f0b068cf3a64c4e733d04891449`.
An initial GUI run omitted the ONNX Runtime path and ended with a producer
failure; the configured retry above succeeded. The application and its private
display were stopped after capture. No existing user library was changed.
