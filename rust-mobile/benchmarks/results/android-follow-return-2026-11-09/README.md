# Return to the current sentence with Follow

The Android **Follow** control previously revealed only the containing list
row. If a tall paragraph intersected the viewport while the selected sentence
was off-screen, this could leave the sentence hidden. Follow now also requests
the existing measured sentence reveal. The one-shot callback retains its
existing book, selection, viewport and manual-scroll guards.

The normal-feature ARM64 debug APK was built offline in an isolated Gradle
copy from the current Rust source. Its SHA-256 was
`768e19400ee5fb690c3dc29624a57276e92c90f6c88fc8973660fae9f4f153ee`.
The bundled-asset verifier passed. All 396 selected source hashes and the
workspace staged APK/JNI hashes matched their [pre-build](source-before.sha256)
and [pre-build staged](staged-before.sha256) manifests after packaging; this
selection is not exhaustive dependency provenance. The existing Android
reading-layout host test passed 14 tests, including reveal cancellation and
UTF-8 position checks.

In a fresh Android 15 x86-64 emulator using ARM64 translation, software/host
graphics and disabled audio, the app opened a synthetic [parsed book](fixture.json)
with saved progress at its “Violet” sentence. Its guest hash matched the host
before and after the test. After three manual swipes, the [view](away.png)
showed the start of the long paragraph with **Follow** available. Tapping
Follow brought [“Violet” back into view](follow-real.png), and the control
changed to **Following**. The installed APK hash matched the candidate. An
initial tap used an incorrect vertical coordinate and did not activate the
control; the recorded successful tap used the actual 320×640 screen size.

Before boot, a real 1.5 GiB temporary allocation succeeded; after boot, a real
1 GiB allocation succeeded before staging the APK and fixture. Only this test's
AVD, private display and dedicated ADB server were stopped and removed. No
models or physical devices were used. The test verifies this one stopped-reader
layout and control interaction, not word-boundary accuracy, audible output,
animation, all scrolling races, or physical-device behavior.
