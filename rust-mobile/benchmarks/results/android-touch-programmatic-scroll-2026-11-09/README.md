# Raw touch across a programmatic reader scroll

On a fresh disposable Android 15 x86-64 AVD, ARM64 translation and software
host rendering, a debug-only `benchmark-sentence-tap` APK opened the synthetic
[24-sentence fixture](fixture.json). The normal app was not installed or
modified. The isolated diagnostic added a callback for the exact fixture title:
a raw touch start snapshots the sentence, then calls the reader's existing
`list_state.scroll_by(px(180.))` and requests a redraw. This is an **artificial
in-app scroll**, not a test of real playback-driven auto-follow. The diagnostic
changes are recorded in [diagnostic.patch](diagnostic.patch); they are not in
the workspace app source. The APK passed staged-asset verification and its
SHA-256 was `5206d15adb239e80846b66f70fe43cc3d774b330bfb7e7d9aa6ab737aa1e6144`.

In the [first attempt](attempt1-result.json), a touch at (350,550) began on
the second sentence and the diagnostic scroll moved the text. The same touch
reached release and was recognized as a tap, but release landed in whitespace
and no guard decision was logged. That attempt is **inconclusive**. Its
[log](attempt1.log) places the scroll marker before the raw-start log because
the diagnostic callback runs inside start dispatch; the initial runner expected
the opposite order. The runner was corrected to accept the marker from either
part of the recorded start dispatch.

After reopening the same fixture at its initial saved sentence, a second touch
at (350,670) began on the third sentence. [Before](before.png) and
[after](after.png) show the reader moving and different text at that coordinate.
The [log](touch-probe.log) records a snapshot, diagnostic scroll, raw Started,
raw Ended, and recognized tap all for `TouchId(4)`, followed by the explicit
guard `decision=reject`. Saved sentence remained 0. The [result](result.json)
records the run; the hold lasted 327 ms. This is one observed rejection after
an injected in-app scroll. It does not establish behavior for natural
word-follow scrolling, other layouts, accessibility, multiple pointers,
long-press, physical phones, or audio/highlight timing. Keep tapping gated.

The fixture SHA-256 is
`246a43532287513c5275c6116ce4c8fd8a5e50f1fa3533c7134e896f7b054b10`;
the copied [runner](runner.py) SHA-256 is
`7f733aeed1c939da3a6b6f9d810682bc0a93c0580c3d9063f74a759e1f3f9baa`;
the diagnostic patch SHA-256 is
`0b328f7fad0d7ce679850f0af4b902b89f3a9e8869dcfb97417bb6724e7ac415`.
The APK was built from an instrumented prototype overlay with Rust 1.97.1,
`--profile benchmark --features benchmark-sentence-tap`, NDK 27.1.12297006,
and an isolated offline debug Gradle project. The patch records the extra
fixture-only scroll callback atop that earlier instrumented overlay; rebuilding
requires that overlay and its touch probe logs, not only the patch. The runner
requires a separately prepared fixture and verifies APK hash, fixture ID,
matching raw touch IDs, a recognized tap, a snapshot, the scroll marker, the
expected decision and persisted sentence.

The disposable AVD and its virtual display were stopped; only that new AVD data
directory was removed. The earlier user-data AVD and recovery backups were not
opened or modified. No audio model or physical device was used.
