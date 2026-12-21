# Following unaligned narration within a paragraph

When narration advanced to a new sentence in the same oversized paragraph,
the reader relied on the active-word follower to scroll. If alignment was
unavailable, there was no word callback, so the current sentence could remain
off-screen. The reader now requests the existing measured sentence reveal for
that transition when no word is available. Other-row transitions still reveal
the row; active-word following remains unchanged. A later [cross-row fix](../android-cross-row-follow-2026-11-09/README.md)
also requests a measured sentence reveal when an oversized new row is entered
without word timing. The existing request checks
book, sentence, viewport and user-scroll state before applying its scroll.

`cargo test --locked --offline -p reader-epub --test android_reading_layout`
passed 15 tests, including the new follow-decision test and the existing reveal
cancellation and UTF-8 offset tests. This is host-level evidence and does not
exercise the complete UI callback or concurrent Android playback.

The normal-feature ARM64 Rust library built with Rust 1.97.1 and NDK
27.1.12297006. A separate offline Gradle build produced the debug APK
`rust-mobile/target-autofollow54/gradle/app/build/outputs/apk/debug/app-debug.apk`
with SHA-256 `aabf5b8ee998ac183c30f7a32ff5736028205175c414affa7602a38e026172bc`.
The APK verifier passed for the packaged speech assets and Arabic font. The
packaged JNI library matched the freshly stripped binary, SHA-256
`68f73e55d77b54391a5a053f7ea7581ff5f20c3fdcca95f584440630cb350a84`.
An Android 15 x86-64 disposable emulator with ARM64 translation, host graphics
and audio disabled then ran this APK. A real 1.5 GiB allocation succeeded
before boot and 1 GiB after boot. The installed APK hash matched the build.
The [synthetic book](../android-follow-return-2026-11-09/fixture.json)
(SHA-256 `4a5afcb23b0aeb522dc71a5ff3c79606edcc1221b579b176a4933b094f680a68`)
contains 24 sentences in one long paragraph; the saved starting position was
sentence 10, “Kind.” Phonon was selected, with no aligner installed.

After opening the book and pressing Play, no further touch or scroll input was
sent. The UI reported that word highlighting was unavailable. A bounded
capture showed the view move from [Kind and Lavender](003.png) to
[Misty and Nimble](016.png). Later, a [screenshot](00.png) showed “Silver”
in view and an immediately subsequent guest library read recorded
[sentence 18](00.json); another [screenshot](12.png) showed “Umber” at the
bottom and its subsequent library read recorded [sentence 20](12.json).
The persisted progress is sampled asynchronously and may lag presentation;
it is not an acoustic timestamp. The fixture and all four Phonon model files
matched their host SHA-256 hashes before and after playback. The initial
screen tap used an incorrect y coordinate before the correct 320×640 coordinate
was used to start playback.

The test app, private emulator, private display and dedicated ADB server were
stopped, and only this test's AVD data was removed. This supports visual
following during one synthetic unaligned playback, not precise timing,
animation smoothness, audible quality, or physical-device performance.
