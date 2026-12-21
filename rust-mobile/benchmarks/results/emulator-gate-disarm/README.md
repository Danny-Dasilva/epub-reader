# Experimental chapter-fence disarm check

On 2026-11-11, an audio-disabled Android 15 x86-64 emulator with ARM translation
ran an opt-in `experimental-chapter-sleep-gate` APK, SHA-256
`33a972ae466fdc5b89ab9fb5223f60c8010260c66db2b437d87048e176fd9351`,
at 720×1604 and 280 dpi. The synthetic two-chapter EPUB was
`../emulator-chapter-fence-races/fixture.epub`, and the Leokani and eSpeak
assets were staged from `prototypes/android-binder99-trace` in the workspace.

The chapter timer was armed before playback. A direct log listener sent an Off
tap after it received the fence-wait event; the ADB input call completed in
32 ms. The [diagnostic events](events.txt) show the hold at 22:18:30.492 and
the timer-change release at 22:18:30.513, with no logged boundary-pause event.
The reader subsequently showed [chapter two completed with the timer off](after-disarm.png).

This is one audio-disabled run. The log timestamps describe application events,
not acoustic output; they do not establish absence of gaps, accurate boundary
sound, late-arm behavior, other edit races, or behavior on the Moto. The
feature remains disabled by default. The normal APK and native library were
restored after the experiment, which was not installed on the phone.
