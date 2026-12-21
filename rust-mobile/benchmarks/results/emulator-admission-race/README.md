# Forced chapter-boundary admission race

The diagnostic-only `benchmark-chapter-admission-race` feature waits five
seconds after the experimental fence releases and before the output path
attempts boundary admission. It emits a probe event during that window. This
intentionally perturbs and can interrupt playback; it is not enabled in the
normal build and is not a performance or audio-quality measurement.

An audio-disabled Android 35 x86-64 emulator with ARM translation, 720 × 1604
and 280 dpi ran diagnostic APK
`ea505fe140d8e9fbe31a83fcb218bb4660638a550bbb8d9d28d68db6dbf46253`
with local Leokani/eSpeak assets and the synthetic
[fixture](../emulator-default-chapter-timer/fixture.epub). A log listener
selected the Chapter timer during the probe window. The [selection](selected-during-window.png)
showed the timer armed, and the app [paused at the end of chapter one](after-window.png).
The [event log](resume-log.txt) shows the window at 01:14:53.361, admission
recheck at 01:14:58.362, fence wait and boundary expiry, and next-chapter Begin
after Resume. The reader later showed [book completion](resumed.png).
This is one forced ordering; it does not prove every concurrent timer or platform
race, acoustic timing, or failure/fallback behavior.

A separate late-arm attempt showed the explanatory error directly in the
[settings sheet](late-notice.png); selecting Off [cleared it](notice-cleared.png).
The normal app now also displays timer selection errors in the sheet. In the
normal APK `b5f835b0701512a857af50dd1294f113c45ced7daf67d32c16519afcb575af6d`,
a no-book timer selection showed [an error](normal-notice.png), and Off
[cleared it](normal-notice-cleared.png). Both Android configurations built or
checked; the normal APK passed archive and v2 signature checks and was installed
on the dozing Moto without clearing data or launching it. The diagnostic APK
was not installed on the Moto. The experimental fence remains disabled in the
normal app; audible output, device behavior, lifecycle and fallback paths remain
unverified, and the normal chapter-end overshoot remains open.
