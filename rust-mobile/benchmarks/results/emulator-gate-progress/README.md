# Experimental chapter-boundary progress check

On 2026-11-11, an audio-disabled Android 15 x86-64 emulator with ARM translation
ran APK SHA-256 `9b90663e2af93476edb50773b5d2bf5aed58c7b7877fd39a286e271d4d44b831`
with `experimental-chapter-sleep-gate` enabled, at 720×1604 and 280 dpi. The
synthetic book was `../emulator-background-completion/fixture.epub`; Leokani
and eSpeak came from the workspace's `prototypes/android-binder99-trace` assets.

With chapter sleep armed before playback, the [diagnostic events](events.txt)
recorded the experimental boundary pause. The reader stayed in chapter one and
showed [100% chapter progress and 50% book progress](boundary.png), rather than
the earlier 66% chapter position. After Resume it reached
[the end of chapter two](resumed.png). A separate manual pause while an
unfinished last sentence in chapter two was playing showed
[66% chapter progress](early-pause.png), not completion.

Five standalone progress tests and the experimental Android build passed.
The completion indicator uses the current session's confirmed sentence-boundary
tracker. This audio-disabled check does not establish acoustic accuracy, repeat
or skip behavior across process death, timer races, Bluetooth or physical-phone
behavior. The feature remains disabled by default; normal APK and native
library artifacts were restored and the experimental build was not installed
on the Moto.
