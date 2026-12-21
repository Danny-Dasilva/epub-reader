# Settings sheet emulator check

The Android build with experimental Sky enabled (APK SHA-256
`10d6b436f632118bafe74f8caec00e785942358a31dc6ccfdbb36b65252d297c`)
was exercised on an isolated Android 35 emulator with audio disabled, a
720 × 1604 display override, and a synthetic two-chapter EPUB.

- The [library sheet](corrected-open.png) has the elevated dark surface,
  backdrop, handle and Voice first. Turning auto-scroll on left the sheet
  open and showed its position choices ([screenshot](follow-on.png)).
- The sheet scrolled to the lower options ([screenshot](scrolled.png)), and
  tapping the backdrop closed it ([screenshot](closed.png)).
- In the reader, a tap at the covered timeline and a subsequent covered drag
  left the position at sentence 10 of 10 ([before](before-block.png),
  [after tap](after-block.png), [after drag](after-drag.png)). The first
  build had erroneously sought through the sheet; the final build adds a
  guard to the timeline's window-level handler and cancels an existing drag
  when the sheet opens. Sentence tapping is also guarded while it is open.

The sheet's close control scrolls out of view with the content; the backdrop
remains available. Android Back, accessibility, orientation changes, small
screens, active playback, and touch behavior on the physical Moto were not
tested. No audible output or word timing was evaluated. The Android build,
APK archive and v2 signature checks passed. The APK was installed on the
dozing Moto without clearing data; it was not launched there.
