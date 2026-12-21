# Inconclusive Phonon highlight attempt: disposable model-data mismatch

A newly created API 35 x86-64 AVD at `/tmp/narrator-phonon41/avd` ran the
normal debug APK SHA-256 `d3c18c7a63136f58378f9c0d8361ad6696689a26944150d57120aaa9aded5812`,
with ARM64 translation, host software graphics, disabled audio, and only a
synthetic book. No earlier AVD or recovery backup was accessed. Its installer-
equivalent unsigned CTC model initially returned the expected on-device SHA-256
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`
after staging. The locally staged Phonon q8 source hash was
`a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`;
its on-device hash was not recorded immediately after staging.

After the reader was opened and Phonon playback started, it displayed an
[unavailable-aligner warning](missing-aligner.png) and then
[invalid-audio status](invalid-audio.png). The [filtered log](log-excerpt.txt)
reported a protobuf parse failure loading the CTC model. The app was
force-stopped. On-device model sizes still reported 95,286,046 bytes for CTC
and 64,512,352 for Phonon, but repeatable SHA-256 hashes no longer matched the
local sources: CTC `e6b88db4f2f996cfcef19a6fe07824782486b544deeba3ab852776607c655ee8`,
Phonon `ae6239d3b33b595ca21cb4a235e42bf956befcbc8a937a8eae10b3387cebd5d0`.
Read-only sampled CTC 1 MiB blocks at offsets 0, 8, 16, 32, 48 and 64 matched
the source; blocks 80 and 90 differed. Phonon sampled blocks 0, 8 and 16
matched; 32, 48 and 60 differed. Guest `/data` reported 8.2 GiB free; host
`/tmp` quota failures occurred around the same period, but cause and timing of
the data mismatch are unknown. Host sources retained their original hashes.

This attempt does not establish a model, playback, alignment, or highlight
regression. In particular, no acoustic or physical-device conclusion can be
drawn from corrupted test assets. No further playback was attempted after the
mismatch was found. The synthetic emulator and display were stopped; only its
uniquely created disposable AVD data was removed. Local staging and logs under
`/tmp/narrator-phonon41` may not persist.
