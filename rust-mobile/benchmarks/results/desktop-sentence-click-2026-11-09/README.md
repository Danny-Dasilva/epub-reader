# Desktop sentence selection while playing

The desktop reader previously stopped playback when a paragraph sentence was
clicked, while its adjacent-sentence controls restarted an active, unpaused
session. Clicks now use the same cancellation, progress and restart path as the
buttons. Clicking while paused or stopped selects the sentence and leaves
playback stopped. A callback from an older book/chapter or with an invalid
sentence index is ignored. Same-sentence clicks during active playback restart
that sentence; clicks do not force a scroll of a row that was already visible.
The desktop reader currently has no sleep timer to transfer.

From `rust-mobile/apps/desktop` on the local Linux x86-64 host, the following
completed with 30 passed, 3 ignored. The ignored tests require explicitly
configured audio/model assets; they were not run for this change.

```sh
PKG_CONFIG_PATH=/tmp/narrator-pkgconfig LIBRARY_PATH=/tmp/narrator-desktop-link \
RUST_FONTCONFIG_DLOPEN=on CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
CARGO_BUILD_JOBS=2 cargo +1.97.1 test --locked --offline --bin narrator-desktop
```

The new unit test covers the playback-intent decision and stale book, chapter,
missing book and invalid sentence guards. Existing tests cover adjacent-sentence
selection and playback-gate cancellation. These unit tests do not exercise GUI
input or real playback; the limited GUI smoke below uses a null sink and does
not establish physical-device latency or acoustic outcome.

## Disposable GUI smoke

A Linux x86-64 debug build ran in a disposable Xvfb display using a synthetic
EPUB library under `/tmp/narrator-desktop44-smoke` and an ALSA null sink. At
1600×900, the reader opened the synthetic book; while Phonon playback was
active, a click on the visible Purple sentence selected it, left the control at
Pause and briefly displayed `Loading voice…`. A later capture showed the
alignment-model warning with Pause still available. After pausing, a click on the
Ruby sentence selected it and displayed Play with `Sentence selected. Press
Play to begin.` See [playing](playing.png), [click while playing](clicked-playing.png),
[after restart](restarted.png), and [click while paused](clicked-paused.png).
These are UI-state samples, not a capture of sound or proof of exact spoken
sentence identity or timing.

At 1024×768 the original single-line toolbar placed Play outside the window
([before](compact-before.png)). The updated toolbar allows items to wrap,
prevents controls from shrinking into clipped labels, and truncates the title
if needed. In this one [compact sample](compact-after.png), the controls were
visible; opening the synthetic book and pressing Play produced the
[Pause control](compact-playing.png). This is not exhaustive testing of all
window sizes, translated labels, accessibility, physical audio or desktop
platforms. The null ALSA sink discards output. The app and virtual display
were stopped, and only the disposable synthetic library was used.
