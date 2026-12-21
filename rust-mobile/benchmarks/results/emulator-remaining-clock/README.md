# Remaining-time and chapter-clock check

The remaining estimate subtracts presented time in the current sentence, capped
so an unusually long sentence does not consume the estimate for future
sentences. Until completion is confirmed it retains at least one second. The
estimated chapter total is at least the displayed position plus estimated
remaining time, even if a new pace sample lowers the modeled total. These are
still estimates from generated audio duration, not measured future listening
time; rate changes, pauses, synthesis gaps and unusually short or long
sentences can affect accuracy.

A disposable audio-disabled Android 35 x86-64 emulator with ARM translation and
720 × 1604 / 280 dpi played the synthetic EPUB from
`../emulator-chapter-fence-races/` with local Leokani and eSpeak assets. Initial
APK `c84bf970e33ecce730e650a0082975fa059e81f7b255e3c5e6dfd573540d43f6`
showed [playing](playing.png), [later playing](playing-later.png),
[paused](paused.png), [paused later](paused-later.png) and [resumed](resumed.png)
values. The pause snapshots retained the same displayed chapter time and
remaining estimate. The pace model changed between playing snapshots, so they
do not isolate the effect of elapsed-time subtraction.

That run exposed a missing finish-time label during countdown. A corrected APK
`d0b5c45ea548be3d1ed75bccf160bc4850de597d3f1f1b62c45b483a123a63f1`
showed a projection in [two successive playback snapshots](final-playing.png)
([later](final-playing-later.png)). This does not prove continuous absence of
flicker. Seven host clock and estimate tests, the Android build, APK archive
and v2-signature checks passed. The final APK was installed on the dozing Moto
without clearing data or launching it. Audible timing, performance, long pauses,
route changes, physical-device behavior and full parity remain unverified.
