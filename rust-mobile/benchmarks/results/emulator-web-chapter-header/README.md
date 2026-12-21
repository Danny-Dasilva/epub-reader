# Web-style chapter header

The Android reading list now begins with the web reader's centered chapter
number and title. It is an in-flow list row, and sentence and image row
indexes account for the inserted header. The EPUB's own heading remains part
of the book text, as it does in the web reader.

A silent Android 35 emulator with ARM translation and Leokani opened the
two-chapter fixture from `emulator-default-chapter-timer`. It showed
[chapter one](first.png), selected the intended [fourth sentence](sentence-tap.png),
and navigated to the [chapter-two header](second.png). The existing
`android-reader-rows-2026-11-08/leading-image.epub` showed its
[leading image below the header](leading-image.png), selected its
[English sentence](image-sentence.png), and [restored a later saved position](restored.png)
after returning to the library. Playback continued briefly before leaving,
so the restored position is later than the tapped sentence. These are short
smoke checks, not exhaustive scrolling, image, lifecycle or accessibility tests.

The Android release check and build passed with Rust 1.97.1. APK SHA-256
`4d03390a4644f8106ebd33ed0134f6c31433610e0c123a33de8ecb796bfeeaa0`
passed ZIP and v2 signature checks and was installed on the dozing Moto
without clearing data or opening it. Audio, word timing, long chapters, large
fonts, physical-device behavior and complete web parity remain unverified.
