# Phonon sentence overlap: translated-emulator exploratory comparison

On 2026-11-08, the same short EPUB fixture (SHA-256
`03d42463f078892838381f1e64710cee7608fff31c52a56ba4554b4e80a2193f`)
was run once per build on an Android 15 x86-64 emulator using ARM64 translation
with audio disabled. The candidate ran first, then the serial build; model and
OS caches, host load, and thermal conditions were not controlled. Both used
the same benchmark-only first-sentence PCM hashing and the pre-drain underrun
snapshot. The candidate had `phonon_pipeline: true`; the baseline had false.

| Build | First write from model-load start | First write to pre-drain snapshot | AudioTrack underrun delta |
| --- | ---: | ---: | ---: |
| Overlap | 4,803 ms | 28,187 ms | 3 |
| Serial | 4,846 ms | 31,593 ms | 5 |

Both sessions were alive with no producer or output error at the snapshot.
The first synthesized sentence in both was the same chapter heading, 38,400
samples at 24 kHz; its little-endian f32 PCM SHA-256 was
`c05019b9c20163ca9f18d9122c2d401e89592d219ff4e8874dc799d17b355ce6`
for both runs. Only the first sentence was hashed: no claim of identical later
waveforms is made. This heading had no structurally valid word ranges; the
result does not validate acoustic alignment. The experimental pipeline passes
each actual PCM vector to CTC before forwarding it in order.

These are single sequential runs, not a statistical comparison or a phone
measurement. Underrun counts are neither gap duration nor listening quality,
may include startup, and end before the final drain. Hashing adds benchmark
work; the snapshot duration is not pure inference time. The 20-second PCM,
source and metadata limits apply only to the benchmark candidate, and model,
allocator, queue and platform allocations are outside those limits. The
candidate remains disabled in the normal build pending physical-device
throughput, memory, thermal, battery, audio-seam and alignment evaluation.

The candidate APK SHA-256 was
`4541e277fccc3732cef6b83e572655b552144d035ae76b91ac3b0b21789a123d`;
the serial APK was
`5060327e06e547aef4f682a228c9f825728e44c7876cd432bc2980e796b253ea`.
Raw results are [pipeline.json](pipeline.json) and [serial.json](serial.json).
Both were run using `android-device.py --serial emulator-5580 --mode native
--model phonon --trials 1 --timeout 180 --wait-for-underruns` with the fixture
at `benchmarks/results/android-underrun-smoke-2026-11-08/fixture.epub` and the
matching APK installed before each run.
