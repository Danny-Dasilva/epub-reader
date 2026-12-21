# Experimental bounded Phonon alignment lookahead

`benchmark-phonon-lookahead-align` is an opt-in diagnostic feature. It includes the existing first-sentence `benchmark-phonon-startup-align` policy; normal playback and the existing deferred feature remain at their previous default one-slot setting.

The deferred gate can hold **two** distinct reservations. This allows one CTC request to run while at most one following request waits in the existing one-element worker channel. Requests beyond that capacity, repeated keys, unavailable workers and failed nonblocking enqueue retain the sentence-level fallback; PCM is not held for the second request. Original `Arc` reservation identities fence late registration and release, including for a repeated sentence key. The startup pre-roll can still publish the first word timings before output starts. Later aligned timings remain subject to the session and output clock checks and are discarded when their frame interval has already passed.

After CTC finishes, the lookahead experiment allows at most 12 seconds for the corresponding queued Begin event to register; the existing one-slot feature still allows two seconds. The longer window can reduce premature rejection while PCM is queued. It does not guarantee registration: paused output, long sentences, backpressure, scheduler or JNI stalls can exceed the deadline, producing sentence-level fallback. It also cannot make CTC faster than speech or guarantee future word availability. The startup wait remains a maximum nominal ten seconds, with the documented cancellation and failure behavior in [the startup policy](phonon-startup-align.md).

Each eligible alignment job may hold a cloned 60-second 24 kHz float buffer, up to 5,760,000 PCM bytes; two jobs may hold up to 11,520,000 such bytes, plus transcription, sentence strings, original producer PCM, output queue, model/aligner allocations and other overhead. The full pipeline is not memory capped, and exact allocation behavior and low-end device pressure are unmeasured. The queued/running CTC work can contend with synthesis; no inference, latency, audible continuity or accuracy improvement has been established.

## Verification

From the repository root on this machine:

```sh
export TMPDIR=/home/danny/Documents/personal/epub-reader/rust-mobile/package81-6eGpq0/tmp
rustup run 1.97.1 rustc --edition=2021 --test rust-mobile/apps/android/src/deferred_align_gate.rs -o "$TMPDIR/phonon101-gate"
"$TMPDIR/phonon101-gate" --test-threads=1
rustup run 1.97.1 rustc --edition=2021 --test rust-mobile/prototypes/android-phonon101-lookahead/composition_tests.rs -o "$TMPDIR/phonon101-composition"
"$TMPDIR/phonon101-composition" --test-threads=1
python3 rust-mobile/prototypes/android-phonon96-metadata/check-lookahead101.py lookahead --actual
python3 rust-mobile/prototypes/android-phonon96-metadata/check-lookahead101.py deferred --actual
python3 rust-mobile/prototypes/android-phonon96-metadata/check-lookahead101.py normal --actual
```

The standalone gate passed 16 tests, the composition passed 24 tests including copied module tests, and the actual Flume-backed PCM queue suite passed 37 tests using the cached host Flume dependency. The queue test checks two sequential Begin/PCM pairs retain their separate reservations. The composition test exercises first-pre-roll and an independent second reservation; it does not run actual inference or the Android output loop. The Android checks are metadata-only using existing machine-specific dependency caches: no dependency rebuild, library link, APK, device runtime, audio capture or acoustic reference is involved. The 12-second timeout and two-slot capacity are experimental choices and require device measurement before production use.
