# Same-browser EPUB parser observations

On 2026-11-09, one Linux x86-64 AMD Threadripper 7970X host ran Chromium
145.0.7632.6 headlessly. A disposable page loaded the current app's actual
TypeScript EPUB parser, separately bundled for this experiment, and the Rust
reader's WebAssembly parser. Both received copies of the same in-memory EPUB;
timing covers parser invocation through construction of a JavaScript book,
including Rust's `document_json()` and JSON parsing. Bundle/WASM loading,
copying the input, IndexedDB, navigation, layout and display are excluded.
Each parser was warmed once, then five trials alternated order in the same
browser page. Load, temperature and OS caches were not controlled. These are
not Android, cold-start, user-visible loading, memory or audio measurements.

| Fixture | Parser | Median (range) | Chapters / sentences | Text UTF-16 code units |
| --- | --- | ---: | ---: | ---: |
| Repository sample | Current app | 3.0 ms (2.3–5.4) | 3 / 30 | 1,478 |
| Repository sample | Rust/WASM | 0.3 ms (0.3–0.5) | 3 / 30 | 1,480 |
| Synthetic large | Current app | 173.8 ms (165.8–180.7) | 24 / 11,568 | 1,217,319 |
| Synthetic large | Rust/WASM | 38.4 ms (37.6–41.2) | 24 / 11,568 | 1,217,319 |

**Output parity is not established.** Both extracted-text and sentence-text
hashes differ on both fixtures, despite matching chapter and sentence counts.
An inspection of the repository sample found different synthetic chapter titles
and punctuation normalization: for example, the current parser converts some
colons to commas, while the Rust reader retains them. This explains some but
not necessarily all differences. Matching counts or text lengths alone do not
establish equivalent parsing, formatting, images, search, or narration. Do not
interpret these observations as a user-visible speedup ratio.

[Sample raw results](sample.json), [large raw results](large.json), and the
[exact synthetic large fixture](synthetic-large.epub) are retained. The same
current-source hash, browser bundle hash, and WASM hash were recorded in both
runs; dependencies and the separate production Next.js bundle were not
individually verified. The separately bundled parser is not a timing of the
production app's interface. The host's load average sampled after the runs was
7.00/7.38/13.51; it was not controlled. The script hash was
`bc8233050ad4b9694f6d58cb112bdedcda7a1ccb858b2275b512f658998aa6d2`.

From the repository root, after rebuilding `apps/web/pkg` and installing the
repository dependencies, reproduce with:

```sh
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/benchmarks/compare-browser-parsers.mjs e2e/fixtures/sample.epub 5
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/benchmarks/compare-browser-parsers.mjs rust-mobile/benchmarks/results/browser-parser-comparison-2026-11-09/synthetic-large.epub 5
```

The script prints content hashes by default, not book text. Set
`BENCH_INCLUDE_TEXT=1` only for a fixture whose contents may be disclosed if
investigating output differences. See the earlier matched-text TTS comparison
in `../matched-fresh-build-2026-11-08/README.md`; it uses different models and
does not measure current Android phone playback.
