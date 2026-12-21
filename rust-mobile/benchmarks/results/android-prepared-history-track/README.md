# Android preparation history on the chapter track

The chapter timeline uses a slate segment labelled “Prepared earlier” for completed preparation without currently ready audio. Ready and aligned audio, ongoing work, failures and the cache inventory check take precedence over history. The chapter's existing preparation history supplies compact ranges to the track and seek preview.

A disposable Android 15 emulator at 320 × 640 ran the ARM64 diagnostic APK with the reduced 256 KiB memory cache and a local Leokani voice. The [stopped test](diagnostic/stopped-result.txt) observed 24 sentences prepared and 15 retained. An injected held drag over the evicted range reported slider value 15 and [“Seek 15 of 24 · Prepared earlier”](diagnostic/preview-result.txt). The [preview screenshot](diagnostic/preview.png) shows the slate section between two retained sections and the same wording on screen. The crash buffer was empty. This check exercised a silent emulator and one synthetic book.

All 82 timeline host tests and five theme tests passed. The host cases check cache eviction, ranges across word boundaries in the preparation bitmap, and priority when playback and history overlap. The [diagnostic runner](run.py) requires the diagnostic APK and timeline test JAR at the paths in the script.

The standard ARM64 APK passed the build, archive and signature checks. The no-default-feature check also passed. The [APK hash](default/apk.sha256) identifies the standard package. The Moto was absent from ADB.
