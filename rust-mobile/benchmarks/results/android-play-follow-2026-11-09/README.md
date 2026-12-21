# Reveal the selected sentence when playback starts

When a stopped reader had been manually scrolled away from its selected
sentence, Play enabled Follow but did not itself reveal that sentence. For an
unaligned first sentence, no word callback or sentence change necessarily
arrived to move the view. Starting playback now uses the same guarded,
measured reveal as the Follow control. A change to an alignment warning also
requests a new reveal while following without word timing, because wrapped
status text can reduce the reading viewport after the first reveal. Existing
book, sentence, viewport and manual-scroll guards remain in effect.

The 15 Android reading-layout host tests passed. A normal-feature ARM64 debug
APK was built offline using Rust 1.97.1, NDK 27.1.12297006, API 26 clang and
an isolated Gradle project. Its SHA-256 is
`7db982bcc8c2a534452d06e0d66d4384b80b1f9ab318791b58c764226b61321f`;
the installed APK matched. The bundled asset verifier passed, and the packaged
JNI matched the built library, SHA-256
`168754b878523c2af114bd9bdded1a8084f8a89cc46f962ccce1226e6d459154`.
The Android UI source SHA-256 was
`2cd8012af14e8456aa769c6678d1065d062b0e3a6d014692df9e331aa459676d`;
these hashes are not an exhaustive source/dependency manifest. The first build
attempt used API 24 clang and failed to link nativewindow; API 26 succeeded.

In a fresh disposable Android 15 x86-64 emulator with ARM64 translation,
host graphics and disabled audio, the baseline startup55 APK opened the
synthetic [long-paragraph book](../android-follow-return-2026-11-09/fixture.json)
at its saved “Violet” sentence. Two manual swipes moved the view to
[Blue–Golden](baseline-away.png); after Play, the app displayed Following and
an unavailable-highlighting warning but still showed [Blue–Golden](baseline-playing.png).
The same emulator then installed the fixed candidate and restored the same
saved fixture. Two swipes moved [away from Violet](final-away.png); after Play,
the first line of [Violet was visible above the warning](final-03.png), captured
approximately 1.44 seconds after the tap. The audio was disabled, and the
visible first line is not an acoustic timing or smoothness measurement.

An intermediate candidate revealed the sentence initially but still [obscured
it when the warning changed the viewport](intermediate-warning-hidden.png). The final candidate also handles a
global warning that can appear before the first presented segment. Manual
scroll cancellation is covered by existing host tests; a separate manual
scroll attempted after this short fixture finished playback does not establish
the during-playback behavior.

The fixture SHA-256 was
`4a5afcb23b0aeb522dc71a5ff3c79606edcc1221b579b176a4933b094f680a68`.
The guest fixture and all four Phonon model hashes matched their host values
before and after the run. Real 1.5 GiB pre-boot and 1 GiB post-boot temporary
allocations succeeded. The private emulator, display and ADB server were
stopped, and only this test's disposable AVD was removed. This does not
validate physical-phone behavior, audio output, or word-boundary accuracy.
