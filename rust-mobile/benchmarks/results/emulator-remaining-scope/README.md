# Compact remaining-time scope

The Android status beneath the chapter track now labels the existing remaining-time estimate as “Book left” or “Narration left,” using the same traversal-aware scope as expanded details. “Narration” is used when later supplementary chapters contribute to displayed book progress but are skipped by automatic speech. This changes the label only; the estimate remains approximate.

A disposable Android 15 x86-64 emulator with ARM translation and audio disabled ran APK SHA-256 `e7e618bf6b96c3f7fde3b3ce226665e4be66cdb852ccce913ceb3c90bc0be745` at 320 × 640 and 160 dpi. A stopped 120-sentence synthetic book showed [Book left](book.png); after a supplementary non-linear chapter was added, the [same reader](narration.png) showed Narration left. The corresponding accessibility summaries in `book.xml` and `narration.xml` contain those labels. The crash buffer was empty. The first attempt captured the visible book label but dumped the accessibility root before its children were available. The passing rerun waits for the reader tree before checking it.

Seven host reading-progress tests passed, including scope classification. The Android release library and APK built offline; staged asset checks, ZIP integrity and v2 signature verification passed. The Moto was absent. These stopped-state synthetic checks do not validate live playback, spoken TalkBack, timing accuracy, other screen sizes or physical-device behavior. The status wrapped to two lines in both captures; transport and track remained visible.

Run `python3 run.py` with the local SDK and emulator assets used in the script. It creates and removes a private workspace-backed AVD and stops its private ADB server.
