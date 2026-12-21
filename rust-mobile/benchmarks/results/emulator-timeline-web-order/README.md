# Timeline track order and playback check

An isolated Android 35 emulator with ARM translation, 720 × 1604 / 280 dpi,
audio disabled and the existing Leokani model opened the synthetic EPUB from
`emulator-default-chapter-timer`. The [stopped preparation state](preparing.png)
showed the segmented track above the count and loading information, like the
web layout. [Playback](playing.png) displayed chapter progress, retained and
handoff counts. The [paused expanded view](paused-expanded.png) showed the
full player, and tapping the relocated track selected the fourth sentence and
started playback ([capture](seek-active.png)). These are individual smoke
checks, not an exhaustive interaction or timing test.

Correction: the lower controls are present in the [capture while details were
expanded during playback](expanded-during-playback.png) and in the [prior APK
capture](prior-expanded.png). An earlier review incorrectly reported them
missing because the image viewer did not show the bottom of the images.
Inspecting the original image's lower portion confirmed the full row. This
does not establish behavior at other viewport sizes or during every transition.

The Android release check and build passed with Rust 1.97.1. APK SHA-256
`0aa8b1231b673fb16e8017bb7ad3c3a3a9b2ec6e31f6462a8a6256b9a1fbb5c4`
passed ZIP and v2 signature checks and was installed on the dozing Moto
without clearing data or opening the app. Emulator audio was disabled; this
does not validate acoustic continuity, word timing, physical-device behavior,
or full web parity.
