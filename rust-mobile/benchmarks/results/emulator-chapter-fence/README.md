# Experimental chapter-end fence

On 2026-11-11 an audio-disabled Android 15 x86-64 emulator with ARM
translation and a 720×1604 / 280 dpi override ran opt-in chapter-fence builds
on the synthetic [two-chapter EPUB](../emulator-background-completion/fixture.epub)
with Leokani assets. The revised experimental APK had SHA-256
`170940d1cf8c5e8986b47c55252bc0c68f9074970dda33cd5796f3abbc7a08c7` and
passed archive and v2 signature checks.

With chapter sleep armed before playback, an earlier experimental build
[paused in chapter one](early.png) and, after Resume, reached
[the end of chapter two](resumed.png). The revised build also
[paused in chapter one](early2.png); returning to the
[library](cancel-held-ready.png) stopped the playback service. A subsequent
run with no timer [crossed into chapter two and finished](no-timer-finished.png).
The [diagnostic log](fence-log.txt) records a 102,600-frame boundary in each
early-armed run. At the pause, the reader still displayed 66% for chapter one
because its position is the start of the last sentence; this remains a UI
progress gap.

These are a few synthetic, audio-disabled emulator observations. They do not
measure audible leakage, gaps, duplicate or skipped audio, exact pause
position, late arming, timer edits during a write, focus changes, Bluetooth,
real-device behavior, or reliability across repeated runs. In particular,
the fence currently intercepts only a timer already armed when the next
chapter's Begin reaches the output consumer. Later arms fall back to the
existing best-effort timer. The feature is disabled by default and has not
been installed on the Moto. The normal APK and library were restored after
testing; the emulator and temporary voice copies were removed.
