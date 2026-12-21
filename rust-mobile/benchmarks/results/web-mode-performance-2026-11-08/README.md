# Web playback modes: exploratory host comparison

On 2026-11-08, six fresh headless Chromium 145.0.7632.6 processes on Linux
7.0.0 x86-64 (AMD Threadripper 7970X, Node 24.14.1) ran the same one-sentence
text, `The lighthouse shines brightly.`, through the local Phonon Q8 model.
Three runs used the default streaming path and three used experimental word
alignment. Their order was default, word, word, default, word, default. The
same single sentence was passed in one request in both modes; this deliberately
does not test the prosody difference for multi-sentence chapters. The browser
was forced to one CPU inference thread. Each process used a fresh browser
context and local HTTP server; file-system caches and host activity were not
controlled. The output device was not heard.

| Observation | Default | Experimental words |
| --- | --- | --- |
| Start to first `AudioBuffer.copyToChannel` call, ms | 612.6, 604.5, 593.7 | 3,697.9, 3,758.6, 3,777.7 |
| Start to first segment callback, ms | 637.9, 632.4, 619.0 | 3,723.3, 3,784.0, 3,803.0 |
| Sampled maximum summed Chromium-process PSS, KiB | 711,441; 710,743; 725,636 | 1,357,055; 1,327,630; 1,384,068 |

Start is recorded after the benchmark page imports the playback modules and
immediately before `SpeechPlayer.play`. The first copy is a buffer submission
operation: the default path copies a short generated chunk, while the
experimental path waits for the full sentence and CTC alignment and copies
the full sentence. The callback uses Web Audio's rendering clock and timer
polling. Neither event measures sound at speakers, Bluetooth output, or
acoustic word accuracy. Each run scheduled 55,680 samples; experimental runs
observed four valid word callbacks, but PCM bytes were not captured or compared.

PSS figures sum `/proc/<pid>/smaps_rollup` for processes reported by Chromium's
`SystemInfo.getProcessInfo` at roughly 150 ms intervals. All listed reads
succeeded, but a process may exist between samples or be omitted by CDP, and
short-lived peaks can be missed. The figures include browser/UI/runtime/model
memory, not just incremental model allocation; PSS sampling also perturbs the
workload. See per-trial JSON for baselines, process lists, all snapshots and
playback observations. These uncontrolled host results do not establish a
phone latency, peak memory, battery, listening quality, or a general product
speedup. The experimental mode remains off by default.

`hashes-before.json` and `hashes-after.json` match for the listed application,
runtime and model assets; browser/model filesystem caches can still be warm.
After these runs, the benchmark script's summary was corrected to return null
instead of zero when *every* PSS sample is unavailable. Every PSS sample in
this run was available, so this does not change these results. The reconstructed
run-time script SHA-256 is `2e9c6d07038d70ffca09918f9ef59676ed9ab6177f36a96ffa96349c0833a69b`;
the current script SHA-256 is `742334495363bc6c880e42ac33d46a9ff3ed013465b3c7c633feb89868d5814e`.
The independent comparison with the existing app is documented separately in
`../android-webview-probe-2026-11-08/README.md` and uses different boundaries.

To reproduce with staged web CTC and Phonon assets from the repository root:

```sh
BENCH_CHROMIUM_PATH=/path/to/chromium \
node rust-mobile/benchmarks/web-mode-performance/bench.mjs /tmp/new-web-mode-results
```

The script refuses to overwrite the output directory. Linux `/proc` access is
required for PSS; unavailable processes are recorded as missing rather than
treated as zero. It uses local models and serves only on loopback.
