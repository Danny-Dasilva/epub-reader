# Compact timeline height

On a disposable Android 15 emulator at 640 × 1280 pixels and 320 dpi, a
synthetic EPUB was opened with no voice installed. Before this change,
expanding the timeline statistics with the missing-voice notice left little
space for the reading area (`before.png`).

The updated build bounds the compact chapter panel and makes its contents one
scroll area. Expanding details left more space above the panel (`after.png`);
swiping showed additional counts (`scrolled.png`), and swiping back exposed
the controls again. The install action installed Sky (`install.png`), the
details collapsed (`collapsed.png`), and a timeline tap selected sentence 4
and started loading playback (`seek.png`). Audio was disabled. These checks
do not verify audible output, timing, touch-drag seeking, screen readers,
larger font sizes, landscape, or a physical phone. Scrolling details also
scrolls the track out of view. A long separate installation notice can still
crowd the reading area until dismissed.

The Android release library and Gradle debug APK built successfully; the APK
asset verifier passed. SHA-256:
`6ebbb7687fa3c3f884d6d1d21fef7cad07e1bd9dfb4d339e2ef956c1c4f684e9`.
