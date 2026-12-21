# Deferred Phonon aligner: translated-emulator experiment

On 2026-11-09 an existing Android 15 x86-64 emulator ran the ARM64 debug
benchmark APKs using native translation, software graphics and disabled audio.
The matched fixture begins with `Chapter 1.` followed by `The bright lighthouse
shines.`. The harness checked the first text verbatim and the second text hash.
The Phonon and CTC assets were present. The APKs differed in the default-off
`benchmark-lazy-align` feature; both enabled sentence/output tracing and the
same per-sentence PCM hashing. APKs passed the staged-asset verifier.

The observed order was baseline, lazy, lazy, baseline, one process restart per
trial. OS/file caches and host load were not controlled. The first baseline
encountered a much colder environment; no statistically reliable speedup or
phone performance conclusion follows from these four observations. Model-ready
boundaries differ: the baseline has already loaded the aligner; the lazy build
has not. The following start-to-first-write measurements are attempts to submit
PCM, **not audible sound**:

| Order | Mode | Model-load start to first output-write attempt | Synthesis start to first generated PCM chunk |
| --- | --- | ---: | ---: |
| 1 | Baseline | 9,423.6 ms | 679.2 ms |
| 2 | Lazy | 4,186.3 ms | 712.5 ms |
| 3 | Lazy | 4,527.9 ms | 720.0 ms |
| 4 | Baseline | 5,131.1 ms | 691.2 ms |

Baseline first-sentence alignment reported `unsupported_transcript`; lazy
reported `deferred_unsupported_transcript` with `available=false`. The second
sentence reported `ok`, four structurally valid word ranges, and 51,840 PCM
frames in all four trials. Structural validity does not prove acoustic accuracy.
Code associates the deferred sentence with the existing sentence-highlight
warning, but this run did not visually verify the warning.

First-sentence PCM hashes matched within each consecutive pair but varied
between pairs (`ec2a9f…`, then `c05019…`). The first baseline second-sentence
hash (`26ded2…`) differed from the other three (`18e85b…`), including the
second baseline. This establishes same-build hash variability in this setup;
its cause is unknown and exact PCM equivalence is **not established**. Sample
counts and text match do not establish equal waveforms or sound quality.

Two further lazy-build runs temporarily moved the real CTC model aside, first
with no replacement file and then with a zero-byte file. In each case the first
sentence was deferred and the second reported `unavailable`, `available=false`,
zero words. The benchmark events do not prove that the missing/corrupt-model
warning was visibly displayed. The original model was restored, the original
APK was reinstalled and byte-compared, and a sorted hash manifest of every
regular file under `files/` and `shared_prefs/` matched the pre-test backup.
No app or emulator data was cleared. The emulator and temporary display were
stopped afterward.

Cancellation/replacement during loading was not tested. The debug benchmark
receiver ignores a new `run` command while playback or loading is active; a
purpose-built cancellation probe or controlled UI action is needed. Also test
warning display, heading rewrite, physical devices and independent human
alignment labels before considering promotion.

Raw event/timing data: [baseline 1](narrator-lazy33-baseline-result.json),
[lazy 1](narrator-lazy33-candidate-result.json),
[lazy 2](narrator-lazy33-candidate-repeat-result.json),
[baseline 2](narrator-lazy33-baseline-repeat-result.json),
[missing model](narrator-lazy33-missing-result.json), and
[zero-byte model](narrator-lazy33-corrupt-result.json). The fixture, modified
runner and restoration scripts are alongside this report. The runner validates
the fixture and text identities and retains the temporary debug run events;
review script paths and pre-existing emulator backup before reuse. The baseline
APK SHA-256 was `72994854bb2d9ea7dfad2842fcfbbf0508b187d25abb64742ecde5909f0071f0`;
the lazy APK SHA-256 was `72cad7735b92ca23e70f3039cc574fc8ff32733a8958fb9bf92051e455a044f3`;
the fixture SHA-256 was `65bf944eb1426bd8f5ef6b4725ef574c69d9c221eac80c4b5405b48351c652ea`.
