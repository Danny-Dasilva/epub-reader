# Experimental chapter restart target trace

On 2026-11-11, an audio-disabled Android 15 x86-64 emulator with ARM translation
ran APK SHA-256 `63f083b29af950c8e4139632a9dd0f5aa49e09c936f003f69dd809dc98fcb229`
with `experimental-chapter-sleep-gate` enabled, at 720×1604 and 280 dpi. The
synthetic EPUB was `../emulator-background-completion/fixture.epub`; Leokani
and eSpeak came from `prototypes/android-binder99-trace` workspace assets.

The reader paused at the [first-chapter boundary](boundary.png), and the
synthetic [library record](boundary-library.json) marked chapter `one`,
sentence index 2, finished. After an emulator app force-stop and Resume, the
[diagnostic event](resume-events.txt) recorded `from_chapter=0`,
`from_sentence=2`, `to_chapter=1`, `to_sentence=1`. Index 0 in that next
chapter is the skipped synthetic duplicate heading; index 1 is its first
spoken sentence. The reader subsequently showed [book completion](resumed.png).

The experiment also keeps a confirmed current-sentence completion when a
periodic checkpoint runs after resume, and skips checkpointing if the timeline
lock cannot be read. Twenty standalone checkpoint tests and the experimental
Android build passed, but this run did not force that particular periodic-save
race. The target trace does not prove what audio was emitted, or rule out gaps,
duplicates, timer races or physical-device failures. The feature stays disabled
by default; the normal APK and native library were restored and the experiment
was not installed on the Moto.
