# Default Sky installation smoke test

A disposable Android 35 x86-64 emulator with ARM translation and audio
disabled ran the normal default-feature candidate. APK SHA-256:
`41558f5e9b84b23896e97550660bf2d433e01887a7795a2a425fd7a4d504c32d`.
The test book was `../emulator-sky-live/fixture.epub`.

Sky was selected in settings and installed using the app's **Install Sky**
action. The installed duration and decoder graphs matched the pinned hashes
`24a79171f37c63123de067b87eb223dcc0d79dfa9ece5a05f4fe43a2de023af7`
and `f812a3cc4af764a5c84dcc5660673bdbb5a0a8365e523466af67b2113c8c5526`.
The app reported the voice ready. No word-timing model was installed; stopped
preparation requested that download, and playback reported that word
highlighting was unavailable. The silent playback screen advanced from
sentence 1 of 4 to 2 of 4 and showed preparation and queue information.
The event buffer captured after starting playback contained no crash or ANR.

This is one manual smoke test, not a full playback run. Audio was disabled,
and no CTC model was downloaded or installed. It does not prove acoustic
quality, word alignment, full chapter preparation, physical-device
performance, or web parity. No data on the Moto was changed.
