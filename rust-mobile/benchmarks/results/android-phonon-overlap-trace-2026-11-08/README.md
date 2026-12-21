# Phonon aligned-sentence overlap: traced emulator comparison

On 2026-11-08, an Android 15 x86-64 emulator with ARM64 translation and audio
output disabled ran four fresh-process benchmark trials in serial, pipeline,
pipeline, serial order. All used the same five-sentence fixture as the earlier
[pipeline experiment](../android-phonon-aligned-pipeline-2026-11-08/README.md)
(SHA-256 `a66dce62a7445b084e1a7cf825e8f596b84a838addc2e80f0ace156179f6c6eb`).
The normal app configuration was not changed. OS and model caches were not
cleared; host load, thermals, and device energy were not controlled. The runs
used optimized assertion-enabled benchmark builds with per-sentence logging.

| Trial | Mode | Run ID | Model-load start to first output write (ms) | First write to pre-drain snapshot (ms) | Underruns |
| --- | --- | --- | ---: | ---: | ---: |
| 1 | Serial | `ef56dcb0-f385-42c1-a41b-3075cca3e2c4` | 10,474 | 27,423 | 4 |
| 2 | Pipeline | `d34f97af-bd9a-4f9a-8ed3-bccd9baa1d36` | 13,850 | 26,198 | 2 |
| 3 | Pipeline | `0b0efc4a-4301-45c4-984f-5c512440f927` | 11,327 | 23,475 | 2 |
| 4 | Serial | `5ce9ed58-8136-4ecc-856c-e6a7bd88107b` | 10,369 | 28,928 | 4 |

The new explicit sentence IDs establish actual overlap: alignment of sentence 0
overlapped the next synthesis by 7,615 and 4,962 ms in the pipeline trials;
for sentence 2, overlap was 5,068 and 5,406 ms. Corresponding serial overlap was
zero. Measured alignment intervals for those alphabetic sentences were
3,751–4,099 ms in the serial trials and 4,962–7,615 ms in the pipeline trials,
consistent with possible contention but insufficient to establish its cause.
The intervening numeric headings produced zero valid aligned words and their
sub-millisecond alignment intervals are not meaningful CTC performance tests.
All first sentences had four structurally valid aligned ranges. First-sentence
PCM hashes differed between the serial runs and the pipeline runs; matching
range counts do not prove equal waveforms or acoustic accuracy.

`*-analysis.json` files are derived from the corresponding run-ID-filtered
`*.jsonl` and retain incomplete events as missing. `alignment_work_ms` includes
instrumentation and work between the observed events;
`post_synthesis_to_alignment_ms` includes text preparation, handoff, worker
waiting and logging. The intersection is timing between instrumentation calls,
not CPU utilization. Logs and PCM hashing perturb timing.

The apparent underrun and elapsed-time differences warrant testing but do not
establish a phone speedup, audible gap count or duration, sound quality, word
accuracy, battery usage, or safe production defaults. Each condition has only
two trials, the audio-disabled emulator is translated, and the measured window
ends before final drain. Test the same builds and fixtures repeatedly on
representative phones, use independently annotated exact audio and listening,
and measure resource use and all output routes before promoting the pipeline.

The serial APK SHA-256 was
`d212aad538cdf1c39616589b1131c65e7aa9774b8b87a51a21b1141baeee8f92`;
the pipeline APK was
`9bab776dd530c64fc9e868ee724fe885ededc6a831ca1c0ddb5dea860bbbb6ea`.
Each trial used the `android-device.py` native Phonon mode with
`--trials 1 --wait-for-underruns` and the cited fixture. The debug APK, staged
JNI library, and emulator's original installed APK and rotation settings were
restored after the run and their hashes/settings verified.
