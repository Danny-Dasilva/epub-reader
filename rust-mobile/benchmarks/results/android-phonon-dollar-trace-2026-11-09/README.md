# Phonon dollar-sign alignment recovery on a disposable emulator

A synthetic two-sentence passage was run with a current-source Android debug
APK compiled with `benchmark-sentence-trace`. The first sentence was exactly
`A $ B.`; the second was `The bright lighthouse shines.`. The runner verifies
the first text and the second text's SHA-256. The exact [fixture](fixture.epub)
has SHA-256 `86b07360691bb3397abc099b6aa76c728481ca666e5d276137f8fb25af5f7de7`.

The [trace](result.json) reports the first sentence as `unsupported_transcript`,
with an available aligner and zero word ranges. The second reports `ok`, four
words and structurally valid ranges. A bounded 120-frame screen capture shows
an [unavailable-highlighting warning](warning.png), followed by a visible
[highlight on “lighthouse”](lighthouse-highlight.png). This demonstrates
metadata and visible highlighting recovery in this synthetic run; structural
validity does not establish acoustic correctness. Audio was disabled. This is
not evidence of pronunciation, sentence seam quality, visual smoothness,
latency, Android phone performance, or accuracy against human word labels.

The successful run used a fresh Android 15 x86-64 emulator with ARM64
translation, a private Xvfb display, host graphics, and disabled audio. A real
1.5 GiB allocation succeeded before boot and 1 GiB after boot. The debug APK
SHA-256 was `41e16fa7767eb335f9005d3c207a6cf0dea3bfb22db56d268c6576bc43a72d2d`;
the installed APK reported that same hash and the packaged asset verifier
passed. All six Phonon and unsigned CTC model hashes matched the [host
manifest](host-models-relative.sha256) [before](models-before.sha256) and
[after](models-after.sha256). The app confirmed the fixture hash on import;
the runner removed its temporary guest fixture after the trial, so there is
no post-run guest fixture hash.

The Rust build used an isolated source snapshot and Cargo target, Rust 1.97.1,
NDK 27.1.12297006, the `benchmark` profile and `benchmark-sentence-trace`
feature. The [snapshot manifest](snapshot.sha256) was unchanged after build.
The initial snapshot omitted the included Arabic font, causing compilation to
fail; copying the unchanged font assets and retrying with the dependency cache
succeeded. The packaged stripped JNI SHA-256 was
`f176638a7f609505306c54125ce9f7bd32fd920e2a7caac238dc7a6646b69f47`.
The [runner](runner.py) derives from the earlier lazy-align runner, with its
first-sentence identity check changed to this fixture.

A first fresh emulator used headless SwiftShader, installed the verified APK,
and had matching model hashes, but segfaulted during Vulkan device initialization
before a synthesis result. The [failed run](failed-headless-attempt.json) is
retained to avoid treating that attempt as successful. Its cause was not
established. Both emulator data directories, the dedicated ADB server, and the
private display were stopped and removed; no physical device or pre-existing AVD
was targeted.
