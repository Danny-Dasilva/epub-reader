# Experimental chapter-fence timer-edit check

On 2026-11-11, an audio-disabled Android 15 x86-64 emulator with ARM translation
ran opt-in `experimental-chapter-sleep-gate` builds at 720×1604 and 280 dpi.
Leokani and eSpeak assets came from the workspace's
`prototypes/android-binder99-trace` assets. The synthetic `fixture.epub`
(SHA-256 `2e51011218bbb245525136bb4a20eb82f9069d90f8daefd54e906572a378ebc4`)
has a long first chapter and a short second chapter.

With the initial experimental APK SHA-256
`db76d6ad93fd82bfb563e40c71a9842e284818a87b4ff10f7fe3b654a28e3c47`,
an early chapter timer paused at the chapter boundary
([paused](first-after.png)). Setting a five-minute timer while paused caused
the reader to display the next chapter before resume ([bug](rearm-paused.png)).
The [log](before-fix-log.txt) records the experimental hold and pause request.

The revised APK SHA-256
`7c98be31408916c5d8666b77e5fc0e428e8a3526fa9a9669c41b8c8f35c6dcb2`
held the reader in chapter one after the same timer change
([boundary](fixed-boundary.png), [new timer](fixed-rearm.png)); resuming
then reached the end of chapter two ([resumed](fixed-resumed.png)). The
[log](after-fix-log.txt) records the hold and pause request. Twelve standalone
gate-model tests and the experimental Android build passed.

An attempt to disarm during the drain was inconclusive: the log pipeline did
not release its tap until after the boundary pause. This check does not prove
acoustic continuity, exact audible position, late-arm handling, all timer
edits, platform clock failures, focus or route changes, race freedom, or device
behavior. The revised hold has a bounded fallback if pause state becomes
unavailable. The feature remains disabled by default and was not installed on
the Moto. Normal APK and native library artifacts were restored after testing.
