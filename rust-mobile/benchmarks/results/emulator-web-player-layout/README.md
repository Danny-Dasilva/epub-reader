# Reader header and player layout

An audio-disabled Android 35 emulator with ARM translation opened the
synthetic two-chapter EPUB from `emulator-default-chapter-timer`. At 720 ×
1604 / 280 dpi, the [reader](reader.png) displayed the library, title and
search header and seven player controls. Settings opened from the player;
its [chapter list](chapters.png) selected the [second chapter](selected.png).
The speed selector opened. A 560 × 1248 / 280 dpi override showed the
[320 dp player](narrow.png) with all seven controls visible.

The Android release check and build passed with Rust 1.97.1. APK SHA-256
`eda9d522c671f301538c54b94ed26fead2fb6c8314f475ea092522326036bab9`
passed ZIP and v2 signature checks and was installed on the dozing Moto
without clearing data or opening the app. This was a layout and navigation
smoke test with no voice model or audio. It does not establish physical-device
layout, accessibility, playback, timing, or complete web parity. The Android
timeline and extra sentence/follow controls still differ from the web.
