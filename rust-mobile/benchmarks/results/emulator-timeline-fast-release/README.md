# Fast synthetic drag and release

Using the same opt-in diagnostic APK as the [native-input trace](../emulator-timeline-input-trace/README.md), a disposable silent Android 15 emulator opened a 24-sentence fixture and injected down at x=80, move at x=230, and release at x=230 with no deliberate waits between commands. The track spanned x=20–300.

The [trace](touch.log) recorded an overshot move at x=268.86, followed by a native release at x=230. The timeline mapped release to zero-based index 18 (sentence 19). Three seconds later the [capture](after-release.png) showed playback at sentence 20/24; the crash buffer was empty. This single run supports correct release handling for that synthetic gesture, but does not independently establish exactly which audio played, repeatability, behavior on real touch hardware, or all gesture speeds and routes.

The [script](run.py) requires the diagnostic APK and staged SDK, fixture and models described in the preceding trace. It creates and removes its own AVD and private ADB server. The normal APK was not replaced during this run.
