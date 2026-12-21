# Web inline formatting sweep

The web reader previously scanned every formatting span for every span boundary
while constructing a chapter's DOM. It now sorts start/end events once and
tracks active bold, italic, and underline counts. Every original formatting
boundary is retained, including boundaries for unknown styles. Nested and
coincident styles produce the same ordered spans, and text is still inserted
with `textContent`; this adds no HTML interpretation. Inputs with noninteger
offsets keep the previous rendering path. UTF-8 decode errors still fall back
to displaying the complete sentence as plain text.

`node --test rust-mobile/apps/web/test-format-runs.mjs` passed deterministic
comparisons to the old algorithm for 3,000 generated valid interval sets,
nested/coincident/unknown styles, empty input, and combining, RTL, and emoji
byte boundaries. Two disposable Chromium checks passed: the existing reader
import/search test, and a new test that imports the synthetic Android formatter
fixture and checks exact nested bold+italic and underline DOM spans. The fresh
offline-shell and stored-book reload test also passed. The service-worker cache
name was bumped from v35 to v36 to include `format-runs.js`; this does not test
upgrading a previously installed v35 worker.

The following are single host microbenchmarks of the planning functions only,
not DOM rendering, EPUB loading, mobile frame rate, or audio. Node v24.14.1
ran on one shared Linux x86-64 AMD Ryzen Threadripper 7970X, with host load and
JIT/thermal state uncontrolled. Each case used disjoint synthetic runs, three
warmups and eight alternating measurements; the table shows medians:

| Format runs | Previous planner | Sweep planner |
| ---: | ---: | ---: |
| 10 | 0.017 ms | 0.011 ms |
| 100 | 0.185 ms | 0.081 ms |
| 1,000 | 11.198 ms | 0.253 ms |
| 5,000 | 52.548 ms | 0.330 ms |

Both paths create an output object per resulting segment; the sweep also creates
two temporary event arrays per formatting span and sorts them. Transient memory
is O(n), was not measured, and may matter for very large or mobile documents.
Changing a chapter still constructs all its DOM nodes; this is not a virtualized
reader or an end-to-end speedup claim. Raw runs are in [results.json](results.json).

From the repository root, with a locally installed Playwright Chromium:

```sh
node --test rust-mobile/apps/web/test-format-runs.mjs
BENCH_CHROMIUM_PATH=/path/to/chrome node rust-mobile/apps/web/test-web.mjs
BENCH_CHROMIUM_PATH=/path/to/chrome node rust-mobile/apps/web/test-format-render-browser.mjs
BENCH_CHROMIUM_PATH=/path/to/chrome node rust-mobile/apps/web/test-offline.mjs
node rust-mobile/benchmarks/results/web-format-runs-2026-11-09/benchmark.mjs
```

The nested test uses the synthetic public fixture at
`android-format-plan-2026-11-09/smoke/fixture.epub`, SHA-256
`c012ab0a94c07c4e9fcecb98d2df33780f55c1119181ec0b6737455de6302fb2`.
Browser checks were run outside the restricted network sandbox for Chromium's
local sockets. They did not exercise actual audio, touch, physical hardware,
or every EPUB formatting combination.
