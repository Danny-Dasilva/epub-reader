# Long Phonon output: translated-emulator exploratory pair

On 2026-11-09, one Android 15 x86-64 emulator used ARM64 translation, host
software graphics and disabled audio. Two isolated, asset-verified debug APKs
were run in order: baseline, then `benchmark-phonon-long-stream`. Both enabled
benchmark output tracing. They used the same [synthetic fixture](../phonon-alignable-long-2026-11-09/fixture.epub): a single sentence of 39 repetitions of `9876`. The
runner checked this exact synthesis text and required more than 480,000 output
frames. The text normalizer produced 156 spoken words in the baseline. This is
a deliberately repetitive stress fixture, not representative narration.

| Observation | Baseline | Long-stream candidate |
| --- | ---: | ---: |
| Generated mono PCM at 24 kHz | 954,240 frames (39.76 s) | 954,240 frames (39.76 s) |
| Synthesis start to first output-write attempt | 85,297.35 ms | 45,557.78 ms |
| Synthesis start to generation-complete event | 85,282.94 ms | 87,641.08 ms |
| Model-load start to first output-write attempt | 86,914.58 ms | 46,621.96 ms |

The candidate submitted its first piece while generation was still in progress;
the baseline submitted after generation and its alignment attempt. Both
reported zero highlighted words: baseline reported `alignment_error` for the
long PCM, while the candidate explicitly reported `long_stream_unaligned`.
The generated f32 little-endian PCM SHA-256 matched in **this pair**:
`1a955b13a565550e3c34b8b799890471e361edbca979314ef5ffb3023ac374d5`.
This is a hash of generated samples, not a capture from AudioTrack or the
speaker. Prior repeated runs showed that Phonon PCM hashes can vary, so it does
not establish exact equivalence across runs or devices.

This is one sequential pair, with cache warmth, shared-host load and thermal
conditions uncontrolled; the baseline ran first. Hashing and debug tracing
perturb timing. Output-write attempt is not an audible onset, and the candidate
can block on its bounded queue while generation continues. The numbers do not
establish a general speedup, gap-free playback, sound quality, memory/battery
cost, physical-phone behavior or word accuracy. The long-stream feature remains
default-off. Cancellation, late model/invalid-sample failures, warning display,
and actual playback of all queued samples were not tested here.

The APK hashes were baseline
`acf0f20835b6ce341a999d77460878c64c323489e06aff17ff147635e9162c57`
and candidate
`3fec085172c2013c9f5e60748ce500e81f70fefa84355c2bc58d4b2dba4b6a4e`.
Both APKs passed the staged eSpeak, ONNX Runtime, voice-data and font verifier.
The fixture SHA-256 was
`d7c260e2572a0ef3a804fed723dd46cfb2d09f5c2be6a342cdfc9dd00e396f10`.
Source hashes captured after the builds were `audio.rs`
`720ea48cb14850e865def45a21be31278b95404107b584d975ca3a4d564f70d1`,
`phonon_long_stream.rs`
`b8e85a27c7d0dfe9eebac48cd24888547f5019c0ae03b8bbdd0a43696551e522`, and
Android `Cargo.toml`
`c5384de13c14166d697f0297c6ae1077c61d1a1939b4d34fc271550671b4bae6`;
these after-build hashes do not by themselves prove a frozen build snapshot.

The emulator was started without wiping. Before installing the trials, its
original APK and complete app-files/preferences tar were backed up. Afterward
the original APK was reinstalled and byte-compared (SHA-256
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`), and
all 407 regular-file hashes matched the pretrial manifest. The emulator and
virtual display were stopped. The backups remain in `/tmp/narrator-long34-backup`;
temporary artifacts may not persist.

Raw results: [baseline](narrator-long34-baseline-result.json),
[candidate](narrator-long34-candidate-result.json). The captured runner and
restoration script are retained alongside them as implementation evidence;
their absolute paths and existing emulator prerequisites must be reviewed
before reuse. The runner verifies the exact utterance and actual output length.
