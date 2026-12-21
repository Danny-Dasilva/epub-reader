# Android heading and quotation hierarchy

The Android reading layout now retains each EPUB block's heading level and
uses the web reader's heading-size hierarchy. Blockquotes use muted italic text
and a left rule. Sentence text, source byte offsets, formatting ranges and
navigation targets remain separate from the decorative rule.

Two host layout tests passed, checking heading levels, block separation and
sentence ranges. The normal APK SHA-256
`736c8e65c961ce1f3620e1d1501f4f77e80fb7fafb658df381cafe8f09bdaa73`
built and passed packaged-asset verification. On a disposable silent Android
15 x86-64 emulator with ARM translation at 320 × 640, a synthetic book showed
distinct h1/h3 sizes and the [italic quotation and rule](after-test.png). The
chapter track keyboard test moved 1 → 2 → 3 → 2 → 1 and reported its explicit
pass marker and `OK (1 test)`; the sampled crash buffer was empty.

No voice model was installed in this layout check. It does not assess audible
playback, word highlighting, all typography sizes, screen-reader speech or the
physical Moto, which was not connected. The runner uses the synthetic fixture
in `../emulator-heading-levels/` and expects the keyboard test jar at
`/tmp/narrator-slider-key/test.jar`.
