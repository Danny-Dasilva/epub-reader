# Experimental alignment startup: exploratory host comparison

Four fresh headless Chromium 145 processes on Linux x86-64 (AMD Threadripper
7970X) played `The lighthouse shines brightly.` with one CPU inference thread
and local Phonon Q8 and CTC models. Trial order was serial, overlap, overlap,
serial. The serial trials replace `WordAlignmentClient.prepare` with a no-op,
so CTC initialization occurs on the first alignment request; overlap trials
use the normal preparation path. All other code and assets were the same.

| Observation | Serial | Overlap |
| --- | --- | --- |
| First `AudioBuffer.copyToChannel`, ms | 3,693.7; 3,695.8 | 3,003.0; 2,991.7 |
| First word callback, ms | 3,894.6; 3,897.0 | 3,204.1; 3,192.8 |
| Sampled max Chromium PSS, KiB | 1,108,964; 1,212,311 | 1,132,549; 1,190,308 |

The timer begins just before playback, after module imports. Each trial
scheduled 55,680 audio samples and observed four word callbacks. PCM bytes,
speaker output, acoustic boundaries, listening quality, battery use, and
Android performance were not measured. Two trials per mode on an uncontrolled
host cannot establish general performance or a memory difference. The local
filesystem cache and host load were not controlled. PSS samples sum Chromium
processes reported by CDP approximately every 150 ms; transient or unreported
processes can be missed. Input hashes before and after the four trials match;
the web core was rebuilt after these measurements.

Reproduce with staged assets and a Playwright Chromium installation:

```sh
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/benchmarks/web-startup-comparison/bench.mjs /tmp/new-startup-results
```

The output directory must not already exist. The benchmark serves files on
loopback and reads Linux `/proc` for PSS.
