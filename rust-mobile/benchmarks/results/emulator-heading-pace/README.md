# Heading-aware timeline pace

Pace samples now exclude sentences marked as headings, while the chapter clock
still includes their presented audio. The five-second default remains until a
complete non-heading sentence has been submitted. This avoids treating a short
heading as representative of the remaining prose. Books with heading-only or
incorrectly marked content can remain on the default or get less representative
samples; the estimate is still based on generated duration rather than actual
future listening time.

An audio-disabled Android 35 x86-64 emulator with ARM translation at
720 × 1604 and 280 dpi ran APK
`da77d2d29199951b836a5e4fb9b565c390e553f82ee2c137887af851cb6e82d5`
with the local Leokani voice and synthetic EPUB from
`../emulator-chapter-fence-races/`. The first spoken sentence is a marked,
one-word heading. [Early](early.png) and [later](later.png) screenshots kept
the default labeled rough estimate; a [subsequent screenshot](prose.png)
showed an observed pace after prose preparation. A prior build on the same
fixture showed a much shorter estimate after the heading
([prior snapshot](../emulator-remaining-clock/playing.png)); the runs were not
controlled for inference timing. This is one case, not an accuracy benchmark.

Eight host pace/clock tests passed, including heading and chunked-prose
transitions. The Android build, APK archive and v2 signature checks passed.
The update was installed on the dozing Moto without clearing data or launching
it. Audible playback, real-book coverage, headings with atypical markup,
physical-device behavior and full web parity remain unverified.
