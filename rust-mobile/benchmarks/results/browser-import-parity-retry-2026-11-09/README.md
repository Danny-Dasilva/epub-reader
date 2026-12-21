# Matched-fixture web import observations

On 2026-11-09 UTC, headless Chromium 145 on one Linux x86-64 AMD Threadripper 7970X imported the same 12-chapter synthetic EPUB into the existing Next.js app and the Rust/WASM web prototype. Each of five trials per app used a new browser process and fresh context; trial order alternated as recorded in `order.txt`. Both displayed the same first sentence, “The northern shore.” The [separate parser comparison](../browser-parity-prose-2026-11-09/) found matching chapter and sentence text, normalized formatting and block hashes for this fixture; other fields and complete app output were not established equivalent.

| Boundary | Current app, ms | Rust/WASM prototype, ms |
| --- | ---: | ---: |
| File selection to first visible sentence, median (range) | 234.2 (220.7–249.5) | 96.0 (93.9–96.6) |
| File selection to persisted book appearing in library selector, median (range) | Not separately measured | 97.2 (94.9–97.8) |

These are **different workflows and output contracts**. The current app saves a compressed parsed book before navigating to its reader and initializes additional reader functionality; the prototype can render before its save finishes and stores the original EPUB and progress. The prototype does not have full feature parity. File transfer and DOM rendering are included. This is not an equivalent-work speedup, parser-only comparison, cold-device startup, Android result, memory, battery, speech or perceptual-quality measurement. The input is unusually compressible synthetic prose, not representative of all books. OS caches were potentially warm; CPU and thermal conditions were not controlled. Load averages were 33.52/24.72/20.03 before and 28.39/24.01/19.87 after; shared-host contention may affect results.

The Next.js app was served from an existing production snapshot whose `src` and recorded root config hashes matched the current workspace immediately before and after the run. The snapshot build predates this run; its installed dependencies and symlinked public assets were not independently pinned, so this does not prove identity with a deployed build or all source-at-build state. The served Next `server` and `static` tree hashes matched before and after. Selected prototype assets, the fixture, benchmark scripts and snapshot build ID also matched before and after; the selected asset list is not an exhaustive hash of every prototype dependency. Chromium was hashed only after the run. See the hash manifests and raw per-trial JSON files in this directory. An earlier attempt was interrupted on a build-hashing preflight error; its partial results were discarded.

Reproduce with a separately built and source-verified current-app snapshot served on port 3467 and the Rust web prototype served on port 3468. From the repository root, run each command once per trial, alternating their order; this starts a fresh browser each time:

```sh
BENCH_URL=http://127.0.0.1:3467 BENCH_CHROMIUM_PATH=/path/to/chromium BENCH_IMPORT_ONLY=1 \
  node rust-mobile/benchmarks/web-baseline.mjs rust-mobile/benchmarks/results/browser-parity-prose-2026-11-09/fixture.epub 1
BENCH_URL=http://127.0.0.1:3468 BENCH_CHROMIUM_PATH=/path/to/chromium \
  node rust-mobile/benchmarks/wasm-web-baseline.mjs rust-mobile/benchmarks/results/browser-parity-prose-2026-11-09/fixture.epub 1
```
