# Timeline estimated finish

The expanded Android timeline now projects a local finish time from its
existing book-remaining estimate while playing. Android formats the time with
the device's 12/24-hour preference. A background task refreshes on a changed
estimate or after five seconds; the UI accepts results only for the current
session and estimate. It clears the projection on pause state changes. At the time of this check the estimate counted the current sentence in full.
A later update subtracts presented time in that sentence; see
`../emulator-remaining-clock/README.md`. The projection assumes uninterrupted
playback and is not a promise of completion time.

A disposable Android 35 x86-64 emulator with ARM translation, 720 × 1604 / 280
dpi and audio disabled played the synthetic EPUB from
`../emulator-chapter-fence-races/` with locally staged Leokani and eSpeak data.
An initial APK (`abc283ab801c1338b4a895611e6e95675788f81ea7fb264fbc3b94e7985c4dda`)
showed [24-hour](details-playing.png) and [12-hour](details-12hour.png) clock
formatting and [hid the estimate on pause](details-paused.png). A subsequent
source inspection identified a stale-value risk after pause; the corrected APK
(`937288f193e13e738be8136a0687f33ad63a50781ddfa0ab181355afd1fde95f`)
showed the estimate [playing](final-playing.png), hid it [paused](final-paused.png),
and showed a projection again [after resume](final-resumed.png).

The Android release build and final APK archive and v2 signature checks passed.
The final APK was installed on the dozing Moto without clearing data or
launching the app. The emulator checks do not establish timing accuracy,
long-pause races, time-zone changes, daylight-saving transitions, unusual
locale behavior, accessibility, audible playback or physical-device behavior.
