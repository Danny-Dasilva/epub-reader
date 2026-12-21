# Leading-image reader smoke

The debug-signed `app-benchmark-leading-images.apk`, SHA-256
`6c9537f1ee60717c060b8f236091a65b0cce6d62bab2e1c1f5874bd3c82eb152`, ran on an
isolated Android 15 x86_64 emulator using ARM64 translation, KVM, host graphics
and disabled audio. These are functional checks, not physical-device
performance, audible quality, or acoustic timing measurements.

[Leokani](leokani.json) imported its EPUB and generated 60,000 PCM samples.
[Phonon](phonon.json) generated 51,840 PCM samples and four structurally valid
source/sample word ranges. The unsigned aligner model SHA-256 was
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`.

The separate [leading-image EPUB](../android-reader-rows-2026-11-08/leading-image.epub)
(SHA-256 `917d9ca282d38b1caf7930d8918bde83e638d610aa5b37bcd0df656ec739e3a1`)
places a synthetic blue/yellow image before the real `Coast` heading. The
[early reader screenshot](leading-image-early.png) shows that image above one
visible heading. The [fixture benchmark](leading-image.json) completed
synthesis for `Coast` (30,720 PCM samples, one structurally valid range).
The screenshot was taken during voice loading, before the model completed; it
does not validate later scrolling or highlight timing. The fixture generator
is included; zip timestamps and local font versions may change its byte hash.
