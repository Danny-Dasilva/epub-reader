# Unaligned following into an oversized paragraph

The Android reader previously asked GPUI to reveal a new paragraph row when
narration advanced to it. GPUI's row-level reveal can scroll toward the bottom
of a row taller than the viewport. Without a current word range, there was no
word follower to correct the position, so the beginning of the paragraph could
be left above the viewport. The reader now brings the new row into layout and
requests its existing guarded, measured sentence reveal when no word is
available. The same measured path remains in use within a row; user-scroll,
book, sentence and viewport guards are unchanged.

Fifteen host reading-layout tests passed, including the updated follow policy
and existing reveal cancellation/geometry tests. A normal-feature ARM64 debug
APK was built with Rust 1.97.1, NDK 27.1.12297006 API 26 and isolated offline
Gradle packaging. Its SHA-256 was
`49c4f355a58862f6a2b76156424e3ff1ccfd1dd243d802b7f7a7ad2d0422ec04`;
the installed APK matched, and the bundled asset verifier passed. The prior
APK used for the baseline was
`7db982bcc8c2a534452d06e0d66d4384b80b1f9ab318791b58c764226b61321f`.
The UI and follow-policy source SHA-256 values were respectively
`afcbc102a67499f1d9e4ad212ec8bb4dff393bd00f8d9769a50f096c91902a5d` and
`def6efafa2531807b861670a53a72d7b65eb917ff7659748d67f47336286987b`.

One fresh Android 15 x86-64 emulator with ARM64 translation and disabled
audio ran both APKs. The synthetic [book](fixture.json) has a short first
paragraph beginning “Amber” followed by an oversized paragraph beginning
“Blue”. Phonon was selected with no alignment model. No touch input was sent
after Play in each bounded capture. With the prior APK, the view changed from
[the opening paragraphs](baseline-00.png) to [the bottom of the oversized
paragraph](baseline-10.png). After restoring the same synthetic starting
position and installing the candidate, the corresponding capture changed from
[the opening paragraphs](candidate-00.png) to [the beginning of the oversized
paragraph](candidate-12.png). Frames were sampled approximately once per
second; asynchronous saved progress did not independently identify the active
sentence at these exact frames, so the visual sequence does not establish
word-level or acoustic timing.

The four model files and fixture matched the [host hashes](host-model-fixture.sha256)
both before and after playback. Actual 1.5 GiB and 1 GiB temporary allocations
succeeded before and after boot respectively. The disposable AVD, private
display and dedicated ADB server were stopped; only this test's AVD directory
was removed. This synthetic visual check does not validate audible output,
smoothness, manual-scroll behavior during playback, or physical-phone
performance.
