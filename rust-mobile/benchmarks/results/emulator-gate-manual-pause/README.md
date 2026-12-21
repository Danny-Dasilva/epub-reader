# Manual pause and timer edit during chapter fence

An isolated Android 35 x86-64 emulator with ARM translation, audio disabled,
and 720 × 1604 / 280 dpi ran experimental Sky plus chapter-fence APK
`c7afe78336c2b5a576a5c3f1bc72afdb130b774d1ca6821e336eb8fbb620a3c8`.
It used the synthetic two-chapter EPUB from `emulator-chapter-fence-races` and
the workspace Leokani/eSpeak assets. The chapter-end timer was armed before
playback. A listener waited for the fence event, tapped Pause, waited until the
fence observed the pause, and switched the timer off.

The [pre-resume log](before-resume.log) records the hold, observed pause,
timer change and `edit_held`, with no next-chapter Begin. Settings showed the
timer [off](edited-paused-sheet.png); the reader remained in [First, paused](before-resume.png).
After Resume, the [log](after-resume.log) records `edit_released` immediately
before the next-chapter Begin; the reader later reached [book completion](later.png).
Twelve host tests of the separate gate model passed, and the experimental
Android build succeeded. The normal APK and native library were restored and
the experimental APK was not installed on the Moto.

This is one audio-disabled run after the pause was already observed. It does
not establish behavior when a timer edit races an in-flight pause request,
when pause state is unavailable, or when a timer is rearmed while held. Late
arms still fall back to the normal timer; the runtime also has bounded
fallbacks for stalled or unavailable platform state. Audible output, frame
accuracy, route changes, lifecycle, device behavior and repeat/skip quality
remain unverified. The feature remains disabled by default.
