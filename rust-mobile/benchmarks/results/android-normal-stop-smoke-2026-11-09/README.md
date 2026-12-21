# Normal Android Play, Stop, and Play smoke

On a fresh Android 15 x86-64 emulator with ARM64 translation and audio output
disabled, the normal, non-instrumented APK SHA-256
`b46ad3b10a2feed5e15f6709def4d748567e7d9544cc961eaf87ef2e683ab3e0`
was installed and its installed bytes matched the APK. The app opened a
synthetic 24-sentence book and began playback. Its [Media3 session](first-play-session.txt)
reported PLAYING at 12,015 ms.

The Android `cmd media_session dispatch stop` command sent the Stop media key
to the active app session. The [session state](after-stop-session.txt) changed
to NONE and the [reader](stopped.png) displayed “Playback stopped.” A subsequent
Play created a new session, reported PLAYING, and advanced from
[4 ms](fresh-play-session.txt) to [9,013 ms](fresh-play-later-session.txt).
Android also reported the [playback service](service.txt) as foreground with a
media notification. The media key and observed state are not a direct
instrumented observation of the `handleStop` method.

The synthetic [book](fixture.json) and its initial [library entry](library.json)
matched their hashes on installation; the book hash was unchanged afterward.
All 386 Leokani and eSpeak model/data files matched the [host manifest](host-model.sha256)
both [before](guest-model-before.sha256) and [after](guest-model-after.sha256).
The APK passed the asset and diagnostic-marker checks recorded in the separate
[normal build evidence](../android-production-stop-build-2026-11-09/README.md).

This is one normal-feature emulator smoke, separate from the artificially
forced registration race. It does not establish how a physical device sounds,
word timing or highlight quality, Bluetooth behavior, or performance. The
[runner](run.py) prepares the disposable AVD, installs the APK and stages files;
the playback interactions and state captures were performed separately. The
private AVD, ADB server, display and disk reservations were removed afterward.
