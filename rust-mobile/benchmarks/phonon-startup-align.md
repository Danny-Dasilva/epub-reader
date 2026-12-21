# Experimental Phonon startup alignment

The opt-in Android feature `benchmark-phonon-startup-align` extends
`benchmark-phonon-deferred-windowed`; neither feature is enabled by default.
It holds the first PCM before starting AudioTrack for at most ten seconds of
wall time while the first sentence is aligned. If the alignment completes in
time, structurally valid first-sentence word intervals are published at frame
zero before output begins. This deliberately does not require a positive
playback-head reading, which cannot exist before the track starts. These are
model estimates, not independently verified acoustic boundaries.

The worker prepares timing off the timeline lock; a short commit under the
startup gate and timeline lock resolves publication against timeout. On
missing alignment, invalid timing, a stale reservation, or timeout, playback
starts with the existing sentence-level fallback; an alignment that finishes
after timeout uses the existing deferred late-publication rules. Cancellation
is checked during the wait and again before output starts. The deadline counts
wall time even while paused. The policy does not resume playback: the existing
Android playback control retains the pause state when the track is started.
The nominal deadline is not a hard real-time guarantee against scheduler,
mutex, JNI, or platform stalls. The wait holds no timeline or platform lock.

The single bounded alignment slot and bounded PCM queue remain in use. This
policy does not hold subsequent sentences, so a slow CTC worker can still miss
their word timings, and it does not guarantee continuous speech or audible
quality. Ten seconds is an experiment chosen to cover one slow emulator trace,
not a measured production threshold. The trade-off in startup latency, pause,
failure recovery, output continuity and word accuracy must be measured on
physical devices before any default change.

From the repository root, the host gate tests and Android metadata checks are:

```sh
export TMPDIR=/home/danny/Documents/personal/epub-reader/rust-mobile/package81-6eGpq0/tmp
rustc --edition=2021 --test rust-mobile/apps/android/src/startup_align.rs -o "$TMPDIR/startup-align-tests"
"$TMPDIR/startup-align-tests"
python3 rust-mobile/prototypes/android-phonon96-metadata/check.py startup --actual
python3 rust-mobile/prototypes/android-phonon96-metadata/check.py deferred --actual
python3 rust-mobile/prototypes/android-phonon96-metadata/check.py normal --actual
```

The metadata checks use machine-specific cached dependencies and do not link
an APK. Host tests cover completion versus timeout, cancellation, missing
alignment and stale reservations; they do not exercise Android lifecycle,
actual inference or audio. `startup_alignment_wait` records the observed wait
outcome and elapsed time in benchmark logs; it is not an audible-start metric.
