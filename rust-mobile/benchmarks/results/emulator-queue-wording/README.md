# Queue status wording

A disposable Android 35 x86-64 software emulator with ARM translation and audio disabled ran APK `eb53a71db10837d3a21571122047d64abb5d57ee1206357d25e5d85a82c75c3d`. It used local Leokani and eSpeak assets and the synthetic parsed book from `../android-follow-return-2026-11-09`.

The stopped reader displayed [two sentences to prepare and one preparing](stopped.png). Playback began and the [summary showed a queued count](playing.png). After a seek to the start, the expanded [details](details-bottom.png) showed four fully generated and four word-timed sentences in the playback queue, while the summary showed four queued. The process remained alive and the sampled events contained no reader crash or ANR. The sent-to-player count was zero in the captured details; its nonzero presentation was not observed. The values are live snapshots and queued/sent counts can overlap or include partial audio.

This is a short silent emulator check, not a test of audible sentence transitions, word-boundary accuracy, long chapters, cancellation, screen readers, or physical-device performance. The APK was not installed on the Moto.
