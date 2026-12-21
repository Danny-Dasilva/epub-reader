# Moto timeline layout validation

The experimental Sky-enabled APK `784bf61ccc90655a488fbdca88f680230df177bff1d0b1563e1ab9d74464029f`
was installed on the Moto G 5G 2025 without clearing data. A synthetic
two-chapter EPUB was imported using the document picker. The reader was in
dark theme with the previously selected Auto voice; this was not a Sky voice
or acoustic timing test.

Before the fix, expanding Details pushed the timeline and playback controls
off the screen (`expanded-before.png`). After giving the statistics viewport
a definite height, the track and controls remained visible
(`expanded-after.png`), and a swipe exposed later statistics
(`scrolled-after.png`). A tap near the track's right end selected sentence
3 of 3 and initiated loading (`seek-after.png`). Stopped preparation showed
2/2 prepared and zero queued in this small fixture. These are limited visual
and interaction checks, not an accessibility, full preload, Sky or audible
playback validation.

The external temporary EPUB was removed. A removal confirmation was attempted,
but the phone returned to another foreground app and a read-only check showed
the synthetic book still in the reader library. Remove that test entry through
the reader when it is available again; no other library data was cleared.
