# Word highlighting across sentences with the guard

A disposable Android 35 x86-64 emulator with ARM translation, 1080 × 1920 /
420 dpi and disabled audio ran the default-feature candidate. APK SHA-256:
`36a115a4fa5c835509c0b10ff8ee956bbe5b7f34434764fe2ad6c5c606ebd8dc`.
The fixture is `../emulator-chapter-fence-races/fixture.epub`; local Leokani,
eSpeak and pronunciation assets were staged in the disposable app.

The [silent screen recording](guard-valid.mp4) shows playback progressing.
Representative frames show a word mark in [sentence 2](frame-16.png),
[sentence 3](frame-21.png), and [sentence 4](frame-26.png). The event buffer
contains no crash or ANR events. An initial run omitted pronunciation files and
showed the expected unavailable-highlighting warning; those files were added
before the recorded run.

These observations show that the new sentence-range guard permits word marks
in this fixture. They do not measure acoustic synchronization, audible
sentence continuity, frame latency, other text or physical-device behavior.
