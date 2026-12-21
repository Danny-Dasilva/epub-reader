# Settings chapter navigation

An audio-disabled Android 35 emulator at 720 × 1604 and 280 dpi used the
synthetic [twelve-chapter EPUB](chapters.epub). The initial nested scroll area
allowed the chapter list and sheet to move together; the final build uses a
single scroll area. It showed the [start of the list](single-first.png),
navigated to [chapter 1](single-chapter1.png), then showed the [end of the
list and current-chapter marker](single-last.png) and navigated to
[chapter 12](single-chapter12.png). Each selection closed settings and left
the reader stopped. An earlier build also selected chapter 10 after its list
settled, but that is not validation of the final scrolling implementation.

All chapter rows are constructed when the sheet is rendered, so books with
very large tables of contents need performance testing. This check did not
exercise playback interruptions, timers, accessibility, other themes,
orientation changes, or physical-device gestures.

The experimental Sky APK SHA-256
`21436485a347b6f402418a7d1f925d8429ea7109ca3894b184e386443503358e`
passed the Android build, archive check and v2 signature verification. It was
installed on the dozing Moto without clearing data or launching the app.
