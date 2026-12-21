# Experimental chapter-boundary checkpoint and restart

On 2026-11-11 an audio-disabled Android 15 x86-64 emulator with ARM translation
ran APK SHA-256 `712967b5085235d9cbed7b6ae12de67696137ff8e00c1dfe659648f33773b3da`
with `experimental-chapter-sleep-gate` enabled, at 720×1604 and 280 dpi. The
synthetic EPUB was `../emulator-background-completion/fixture.epub`; Leokani
and eSpeak came from the workspace's `prototypes/android-binder99-trace` assets.

With chapter sleep armed, the reader paused at [100% of chapter one](paused.png).
The synthetic [library record](boundary-library.json) showed sentence 3 as
finished and the book preview at 50%. After `am force-stop` and app restart,
the [library](restarted-library.png) retained that position. Resume displayed
[playback in chapter two](resume-playing.png). The [event log](events.txt)
records the experimental fence events. Twenty standalone checkpoint tests,
six navigation tests and the experimental Android build passed.

This is one forced-stop, audio-disabled run. The screenshots do not prove
absence of repeated or missing audio, crash durability during a write, timing
accuracy, other chapter structures, timer races, or physical-device behavior.
The feature remains disabled by default; the normal APK and native library
were restored and the experimental build was not installed on the Moto.
