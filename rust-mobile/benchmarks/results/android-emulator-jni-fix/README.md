# Isolated Android emulator functional checks

These runs use the Android 15 x86_64 Google APIs emulator with ARM64 native
translation, KVM and a virtual display/host renderer. They are **not phone
benchmarks**: translation, renderer, host load, emulator audio and synthetic
fixtures make timings unsuitable for a device performance comparison. No sound
was captured or listened to and no human word-boundary labels were used.

The Android JNI ExceptionCheck patch allowed the optimized reader to render
its library screen; see `../../jni-control/README.md` for the A/B control and
limits. A separate emulator software-renderer run crashed in the emulator
process with SPIR-V errors; a subsequent virtual-display host-renderer run
remained usable. The first harness run also exposed a wrong hard-coded launcher
and a lost control command after force-stop. The runner now resolves the
installed launcher and waits for per-process native readiness.

| Result | Fixture | Instrumented APK SHA-256 | Observation |
| --- | --- | --- | --- |
| `leokani-full.json` | `e2e/fixtures/sample.epub`, SHA-256 `95852307fe00567b0ddb1b7cfea0c574490cb0fdb94028ad2b5f6eccdc05a583` | `f64e422a7b51379e2a6703be6ea4a1e0c703720e54b8902d6dc22f15f231f34c` | EPUB rendered and Leokani generated 58,200 frames at 24 kHz. |
| `phonon-candidate.json` | same sample | same | Phonon generated 59,520 frames; this older benchmark did not wait for alignment. |
| `phonon-alignment-complete.json` | `../../fixtures/phonon-alphabetic.epub`, SHA-256 `cd70d1caf661d9ae385530e1ef08ce18405a3d85e1d80b259d0edf1799b8ef03` | `31634c3da827af9306093b711693048e2b57fd9d09d84799088d08e77cf4e5e2` | Candidate aligner ran and returned four nonempty, in-range word intervals after PCM generation. |
| `phonon-absent-aligner.json` | same alphabetic fixture | same | Phonon generated PCM with alignment explicitly unavailable; zero word ranges were reported, and the screen warned that highlighting was unavailable. |
| `leokani-unsigned-final.json` and `phonon-unsigned-final.json` | sample and alphabetic fixture respectively | `7ff01a5a70429859823e1656277a30154533202c79aa905be5d95fc5ff5bb4fd` | Updated benchmark build generated Leokani PCM and Phonon PCM with four structurally valid candidate-alignment words. This artifact predates the subsequent EPUB punctuation fix. |
| `leokani-epub-fix.json` and `phonon-epub-fix.json` | sample and alphabetic fixture respectively | `4b8a76f59db43533d7f4b0262f1fb414423ba7814b6550274de1f618630d28b0` | Final heading-fix benchmark generated Leokani PCM and Phonon PCM with four structurally valid alignment words. The Phonon input now preserves the heading's single period. |
| `leokani-sentence-navigation.json` and `phonon-sentence-navigation.json` | sample and alphabetic fixture respectively | `e12daa2e56e546e66a915db1e7cf2b5f1e518b6ae212881e358b3450b20671ff` | Updated sentence-navigation build imported and rendered each fixture, generated Leokani and Phonon PCM, and reported four structurally valid Phonon word ranges. This is a synthesis smoke test; it does not exercise the previous/next UI controls. |
| `leokani-alignment-status.json` and `phonon-alignment-status.json` | sample and alphabetic fixture respectively | `39c3eb84e3e90630ae9987f9acf746f0bc3a09ff05a880b517cd8875ff8962d6` | The alignment/status benchmark build rendered both fixtures and generated Leokani and Phonon PCM; Phonon reported four independently range-checked word intervals. The reader displayed `Playing.` after Phonon output began. These are translated-emulator checks, not acoustic validation. |

`bench-events-alignment.log` retains actual events for the first alphabetic
candidate and absent-aligner runs, including byte and sample offsets. The
updated runner additionally waits for `alignment_complete` and records it in
`phonon-alignment-complete.json`. Structurally valid ranges are not evidence of
accurate acoustic or speaker timing.

Models were staged only in the isolated emulator. The derived Leokani ONNX
graph SHA-256 was `de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`;
Phonon Q8 weights were `a7d9aad2cd6dc66473f24a08bc6d2939030ef4d751ef82349361fbef3272dbae`.
The candidate unsigned-quantized wav2vec2 ONNX SHA-256 was
`cd5040c147381580ed73258143dd8e0c28e800a09e74ee42ee2b3e8cb4d760a3`.
The previously staged signed-int8 model failed ONNX Runtime 1.23.2 load with
an unavailable `ConvInteger(10)` implementation for the feature-extractor
convolution. That failure occurred under translation and does not prove a
physical ARM device fails the same way.

The first alphabetic fixture was derived from the repository's synthetic
`sample.epub` by replacing its first chapter's heading with `The bright
lighthouse shines.`; the reader presented `The bright lighthouse shines..`
as its first synthesized sentence. The double punctuation is an observed
parser behavior in the earlier build, not a correction applied to that captured
event. The later `phonon-epub-fix.json` captures the corrected single period.
