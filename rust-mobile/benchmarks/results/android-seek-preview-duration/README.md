# Android seek preview and readability

The signed debug APK ran in a silent Android 15 emulator with ARM translation at 320 × 640. Local Leokani prepared and retained all 24 sentences of the [synthetic chapter](../emulator-submitted-prefix/book.json). The slider reported approximately 27 seconds left at 1× and 14 seconds at 2× from the start. A held drag to sentence 13 at 2× reported `Seek 13 of 24 · Audio retained. After seek · Book left ~7s`. The screen showed the same time estimate, and the crash buffer was empty. [Speed test](estimate-result.txt) · [Held-drag test](preview-result.txt) · [Seek screenshot](preview.png)

The original web timeline displays the target sentence and its preparation state on pointer hover. Android uses a held drag and also previews the estimated time remaining from the target. At this viewport width the visible text truncates `Audio retained` to `Audio r…` beside Details, while the accessibility description contains the full state. [Original timeline](../../../../src/components/Timeline.tsx#L62)

| Sampled color pair | Contrast |
| --- | ---: |
| Primary text `#e5e5e5` on background `#0a0a0a` | 15.72:1 |
| Secondary text `#a3a3a3` on background `#0a0a0a` | 7.85:1 |
| Details `#a855f7` on background `#0a0a0a` | 5.00:1 |
| Purple marker `#a855f7` over orange prepared track `#d9661d` | 1.11:1 |

Ratios use WCAG relative luminance for representative solid colors sampled from the seek screenshot. The purple marker extends above and below the track, where it also borders the dark background. This was a spot check of one screen. TalkBack, auditory quality and physical-device interaction were outside this run. Local ADB listed zero devices.

The [emulator runner](../android-cached-duration-estimate/run.py) used `NARRATOR_DURATION_TEST=preview` and the [UI Automator test](../../android-timeline-description/TimelineDescriptionTest.java). The ARM64 build, no-default-features check and staged asset verification passed. [APK checksum](apk.sha256) · [Asset check](assets-check.log) · [Minimal build](minimal-check.log)
