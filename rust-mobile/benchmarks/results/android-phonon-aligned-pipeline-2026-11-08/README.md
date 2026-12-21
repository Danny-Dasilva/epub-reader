# Phonon overlap with an aligned sentence: emulator experiment

On 2026-11-08, Android 15 x86-64 emulator-5580 ran arm64 builds using native
translation and no audio output. The same derived EPUB fixture (SHA-256
`a66dce62a7445b084e1a7cf825e8f596b84a838addc2e80f0ace156179f6c6eb`)
was used for all four trials. Order was overlap, serial, serial, overlap;
each trial restarted the app process. OS/model caches were not cleared. Host
load and thermals were uncontrolled: a host inference study overlapped the
first overlap run, and a release build overlapped the first serial run.

| Mode | First write from model-load start, ms | First write to pre-drain snapshot, ms | Underruns |
| --- | ---: | ---: | ---: |
| Overlap | 11,895; 10,737 | 22,972; 21,501 | 2; 2 |
| Serial | 9,310; 9,240 | 26,567; 26,349 | 4; 4 |

All four snapshots report an active session and no producer or output failure.
Both builds recorded first-sentence PCM of 51,840 frames at 24 kHz for
`The bright lighthouse shines.` All reported the same four structurally valid
source/sample ranges, retained in the JSON files. The first-sentence f32 PCM
hashes were identical across the two overlap trials but different in each
serial trial; matching ranges therefore do not prove matching waveforms or
acoustic word accuracy. Later sentence PCM was not hashed. The experimental
worker aligns each sentence's actual PCM before submitting it.

The serial APK SHA-256 was
`5060327e06e547aef4f682a228c9f825728e44c7876cd432bc2980e796b253ea`, and the
overlap APK SHA-256 was
`4541e277fccc3732cef6b83e572655b552144d035ae76b91ac3b0b21789a123d`.
The fixture was derived from `fixtures/phonon-alphabetic.epub`, replacing the
first chapter with its alphabetic heading and chapters two and three with the
same short paragraph; the original package and navigation metadata remain.
Raw trials are [pipeline-a.json](pipeline-a.json), [serial.json](serial.json),
and [pipeline-b.json](pipeline-b.json). Each used `android-device.py --serial
emulator-5580 --mode native --model phonon --wait-for-underruns` with the
appropriate installed APK; `serial.json` contains two fresh-process trials.

The observation suggests further evaluation, not a reliable device speedup:
two runs per condition, uncontrolled host interference, translated execution,
different generated waveforms and differing first-write latency prevent that
conclusion. Counts are not durations and the measured window ends before final
drain. The run does not measure audible output, sentence naturalness, acoustic
timing, peak memory, temperature or battery use. Benchmark hashing adds work.
The overlap feature is disabled in the normal build.
