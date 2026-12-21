# Missing-voice recovery choices

When Auto has no installed voice, the reader now offers both Install Leokani and Install Sky directly, instead of offering only Sky. Leokani is also available when the Sky feature is disabled. Explicit voice selections remain unchanged. A successful Leokani installation now clears the same obsolete missing-voice playback status that Sky installation clears.

The actions check the current book, chapter, installation revision, voice state and whether an overlay is open. Eighteen playback-status host tests passed; Android ARM64 release and no-default-feature checks and APK asset, packaged-native-library, v2 signature and archive verification passed. The normal APK SHA-256 is `02817454da575d3df98e5a228c80093904140816bfbfc25303371ad3723e0a97`.

On an offline disposable Android 15 x86-64 emulator with ARM translation, both choices appeared on one row at 320 dp and exposed enabled, clickable 44 dp nodes ([screen](reader.png), [test output](test-result.txt)). The instrumentation retained both nodes, opened Settings, and invoked them; Android reported both actions accepted, while the test observed no active Cancel download control. The host tests separately cover the covered-action guard. The crash buffer was empty. This does not prove that Android rejected the events, or that no short-lived offline installation attempt occurred; it does not test actual downloads, cancellation, playback, spoken TalkBack, touch or Moto behavior.

The [runner](run.py) uses the sample EPUB, disables emulator Wi-Fi and data, and creates a private ADB server and disposable AVD. Build the test JAR with [build-test.sh](build-test.sh).
