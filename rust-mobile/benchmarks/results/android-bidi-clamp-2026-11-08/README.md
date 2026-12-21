# Joint bidi clamp and crossfade emulator smoke

These checks used an isolated Android 15 x86_64 Google APIs emulator with ARM64
translation, KVM, host graphics and audio output disabled. They are not physical
Android performance, audible output, word-boundary accuracy, or animation
smoothness measurements.

The installed debug-signed benchmark APK was
`app-benchmark-crossfade-partial.apk`, SHA-256
`ef43cd0fa61d2170ec02cf9a31655ce92553db6ce6d2c6142d96f26ba942714e`.
The alignment model was the unsigned model SHA-256
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`.
Models were copied to the app's private storage using `run-as`.

One initial Leokani attempt used a shell-created external-files directory that
the app could not read. The app reported permission denied in
[the screenshot](staging-permission.png), and the attempt was interrupted;
the empty `leokani-staging-interrupted.json` is not a benchmark result. This
was an emulator staging setup failure, not evidence about a normally installed
voice. After app-private restaging, [Leokani](leokani.json) completed EPUB
import and generated 60,000 PCM samples. [Phonon](phonon.json) completed EPUB
import, generated 51,840 PCM samples, and returned four structurally valid
word ranges. A separate [Phonon repeat](phonon-repeat.json) also completed.

A bounded series of uncalibrated `adb exec-out screencap` images captured the
reader displaying highlights on four successive words of the alphabetic
fixture. [The contact sheet](highlight-contact.png) shows `The`, `bright`,
`lighthouse`, and `shines`; the [raw frames and host-relative capture
times](frames/capture.json) are retained. Screenshots arrived roughly 0.27–0.43
seconds apart, not at display frame rate. They cannot verify the brief
crossfade, acoustic synchronization, absence of stale highlights between
frames, or device frame performance. No Arabic speech alignment was tested.
The capture process is saved as [capture-highlights.py](capture-highlights.py);
its fixed crop and color threshold are specific to this fixture and emulator.

The fitting-line-cap RTL change was independently tested with real Cosmic on
the host: 21 visual/wrapping tests passed, including row/glyph equivalence
where a cap fits the full text, both cache orders and the overflowing-cap
fallback. The APK smoke itself does not exercise that fitting-cap case.
