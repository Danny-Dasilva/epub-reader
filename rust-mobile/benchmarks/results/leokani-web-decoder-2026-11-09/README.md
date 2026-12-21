# Leokani browser decoder: precomputed FFT twiddles

The browser decoder repeatedly calculated the same inverse FFT trigonometric
constants for every spectral frame. The updated decoder computes them once at
module load into typed arrays, and also reuses the fixed Hann window. It still
checks model spectra for finite values. This changes only the PCM decoder; it
does not establish word timing, sentence naturalness, or model quality.

On one shared AMD Threadripper 7970X Linux workstation, headless Chromium 145
processed synthetic 300-frame spectra (90,000 PCM samples) in eight alternating
trials after one warm-up per implementation. Baseline median was 30.4 ms
(28.0–34.2 ms); the updated decoder median was 17.15 ms (14.7–20.1 ms).
All sample bits matched between the two implementations in that browser run.
See [raw results](chromium.json). The host was not isolated or thermally
controlled. This is a synthetic decoder microbenchmark, not a mobile, battery,
model-inference, audio-output, or end-to-end playback measurement.

Three fresh Node processes per implementation each ran seven measurements after
two warm-ups, alternating process order. All six output files had the same
PCM SHA-256; the pooled medians were 32.87 ms before and 19.33 ms after. These
are repeated measurements within a small number of processes, not independent
device trials. Individual results are retained alongside this report.

`apps/web/test-leokani-decoder.mjs` compares selected output samples against a
direct inverse DFT and overlap-add calculation, and checks malformed and
non-finite input. Bit identity here is for the tested synthetic input only;
it is not proof that every possible spectrum is equivalent or an acoustic
listening test.

The [baseline source](baseline.mjs) SHA-256 was
`1d68d5fe4697b0ffe87b0095b1e74ea6340eb521a68f90cef1e1a9278068878c`;
the updated `apps/web/leokani-decoder.js` was
`0562f5fd700d960f9288cc88c5729fd3e88c02e302f12e71f77279d6bcd3d45d`.

From `rust-mobile`, run:

```sh
node --test apps/web/test-leokani-decoder.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-leokani-decoder-browser.mjs
node benchmarks/leokani-decoder-microbench.mjs benchmarks/results/leokani-web-decoder-2026-11-09/baseline.mjs
node benchmarks/leokani-decoder-microbench.mjs apps/web/leokani-decoder.js
```
