# Android Leokani unsupported-phoneme warning

The pinned native eSpeak frontend produces `ʕ` and `-` in the phonemes for
`A العربية text appears.`. The pinned Leokani vocabulary lacks both graphemes;
its existing tokenizer silently omits them. A Node `Intl.Segmenter` scan of
phoneme strings in the existing 60-sentence synthetic holdout found no
out-of-vocabulary graphemes; that scan was not a native segmentation test or
a real-book coverage measurement. These observations do not establish how
the mixed-script sentence sounds.

Android now checks the same grapheme vocabulary before Leokani synthesis and
attaches a sentence-scoped warning if anything will be omitted. When word
provenance is also incomplete the warning mentions both possible speech
changes and unavailable highlighting. Synthesis and tokenization remain
unchanged. For long, chunked sentences, every chunk carries the sentence-wide
warning if any phoneme in that sentence is omitted. The `benchmark-leokani-primed`
experiment is a separate non-default diagnostic path and does not use this
warning check.

The reader-tts and reader-audio host suites passed. An explicitly run pinned
real-model/eSpeak test verified that a normal English sentence has no omitted
graphemes, the mixed-script case does, and mixed-script synthesis still
returns finite PCM. It did not listen to or independently transcribe the
generated audio. The warning helper tests cover speech-only, highlight-only,
combined and no-warning outcomes.

A normal-feature ARM64 debug APK compiled offline with Rust 1.97.1 and Android
NDK 27.1/API 26. APK SHA-256 was
`375eaef49209e27ddae9b19289bb4dcba4a31ed68f59e886e19608fdbe0809f4`, and
the installed APK matched before and after. Its extracted JNI SHA-256 matched
the freshly stripped output:
`da7f9e2ae65b107c3149dbb0b610881f1425ee91c0aa3c9ff445022daff32920`.
The asset verifier passed, and selected [source](source-before.sha256) and
original [staged APK/JNI](staged-before.sha256) hashes remained unchanged.

One fresh Android 15 x86-64 emulator used ARM64 translation, a private Xvfb
display and disabled audio. A real 1.5 GiB temporary reservation succeeded
before boot and 1 GiB after. The synthetic [EPUB](fixture.epub) hash was
`f4d019716992ce671a732e384bb0a25dac4fac2aa03ca86c680463138931075e` on
host and guest before and after playback. The disposable app's saved progress
confirmed `A العربية text appears.` was selected immediately before Play,
with Leokani explicitly set in its private test preference. A bounded capture
showed the [combined speech and highlight warning](combined-warning.png); a
[later frame](later-playing.png) showed `Playing.` instead. The later frame
does not independently establish which sentence was active. The [host model
manifest](host-models.sha256) matched complete guest hashes [before](guest-before.sha256)
and [after](guest-after.sha256), using filename-safe `find -exec sha256sum`.
Audio was disabled: this is UI/control evidence, not pronunciation, alignment,
sound quality, playback smoothness, or physical-device validation.

The private emulator, Xvfb display and dedicated ADB server were stopped, and
only this test's AVD/configuration was removed. No physical device or
pre-existing AVD was used.
