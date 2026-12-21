# Same-browser EPUB parser parity matrix

On 2026-11-09 UTC, one Linux x86-64 Threadripper 7970X host ran the current
web app's TypeScript EPUB parser and a freshly built Rust/WASM parser in
Chromium 145.0.7632.6. For each fixture, both received the same in-memory EPUB,
were warmed once, and then ran five times each in alternating order. Timing
starts at parser invocation and ends when the JavaScript book is returned;
Rust's interval includes `document_json()` and JSON parsing. Input copying,
code loading, persistence, interface rendering and display are excluded. The
TypeScript parser was bundled separately, not measured inside the production
Next.js UI. These are not Android or end-to-end import measurements.

The comparison now hashes, outside the timed interval, chapter text, sentence
text, normalized formatting ranges and block flags; image `src`, `alt` and
sentence position; book title, author and cover; chapter ID, href and title;
and TOC href, label and child structure. Exact image `src` string equality is
not a decoded-pixel comparison. Book and TOC IDs, raw HTML, sentence chapter
offsets, preprocessing, search, displayed layout and other behavior were not
compared. All five runs per parser had stable hashes for these fields.

| Synthetic fixture | Current chapters / sentences / images | Rust/WASM chapters / sentences / images | Observed differences in compared fields |
| --- | --- | --- | --- |
| [Varied prose](../browser-varied-prose-2026-11-09/fixture.epub) | 12 / 5,784 / 0 | 12 / 5,784 / 0 | None |
| [Repository sample](../../../../e2e/fixtures/sample.epub) | 3 / 30 / 0 | 3 / 30 / 0 | Chapter text, sentence text, chapter metadata |
| [Sample with image](../../../../e2e/fixtures/sample-image.epub) | 1 / 8 / 1 | 1 / 8 / 1 | Chapter text, sentence text, chapter metadata; compared image fields matched |
| [EPUB 2 nested](../../../crates/reader-epub/tests/fixtures/epub2-nested.epub) | 0 / 0 / 0 | 2 / 4 / 2 | Chapter content, formatting, block, image and chapter metadata fields |
| [EPUB 3 nested](../../../crates/reader-epub/tests/fixtures/epub3-nested.epub) | 0 / 0 / 0 | 2 / 4 / 2 | Chapter content, formatting, block, image and chapter metadata fields |
| [Ruby import](../android-ruby71-import-2026-11-09/fixture.epub) | 0 / 0 / 0 | 1 / 2 / 0 | Chapter content, formatting, block, image and chapter metadata fields |

The zero-chapter observations are the returned parser outputs for these small
fixtures. The current parser explicitly skips chapters whose extracted plain
text has fewer than 50 UTF-16 code units ([source](../../../../src/lib/epub/parser.ts)),
and these fixture chapters contain short text or only an image. That rule is a
plausible explanation, but this benchmark did not instrument the exact skip
decision or test how the production UI handles the resulting book. Matching hashes for image fields with
zero images do not prove image support. Metadata and TOC hashes matched for all
six fixtures, but TOC IDs were excluded. For fixtures with differing chapter
counts, an image-fields hash difference can merely reflect the differing
number of chapter arrays. All fixtures are synthetic, and this matrix is not a
representative real-book corpus.

Only the varied-prose fixture matched all fields listed above. On that narrow
fixture, parser-only median (range) was **53.4 ms (45.6–58.2)** for the current
app's separately bundled parser and **19.3 ms (19.1–20.1)** for Rust/WASM.
These timings do not establish full output equivalence or an equivalent-work
user-visible speedup. Other fixtures produced materially different outputs,
so their timings should not be interpreted as equivalent-work comparisons.
Host load and temperature were uncontrolled, caches could be warm, and five
trials are not a performance distribution.

Raw records are [varied](varied.json), [sample](sample.json),
[sample-image](sample-image.json), [EPUB 2](epub2-nested.json),
[EPUB 3](epub3-nested.json), and [ruby](ruby.json). Fixture, selected parser
source, generated WASM/glue and browser hashes were checked before and after
the run in [inputs-before.json](inputs-before.json); all matched afterward.
The current Rust crates and workspace manifests were copied into an isolated
snapshot, matched the workspace before and after trials, and were built offline
with Rust 1.97.1 and wasm-bindgen 0.2.129. The [Rust source manifest](rust-source-sha256.json)
and generated [WASM/glue](pkg/) are retained. Compiler, registry dependencies,
JavaScript dependencies, and the full TypeScript dependency graph were not
independently hashed, so the build is not hermetic. Host load averages were
3.14/4.13/4.97 before and 3.13/4.11/4.96 after; thermal conditions were not
recorded. An initial sandboxed Chromium probe failed before measurement when
its crash-handler socket was denied; the recorded comparisons ran outside the
sandbox.

The [runner](run.py) refuses to overwrite its JSON outputs. To reproduce,
copy it and the generated `pkg/` to a new results directory at the same depth,
build a fresh matching source snapshot as above, then set
`BENCH_SOURCE_SNAPSHOT` to that snapshot and `BENCH_CHROMIUM_PATH` to the
browser executable before running `python3 run.py` from the repository root.
It uses the named fixture paths and checks selected hashes but does not build
the WASM package. See the [benchmark guide](../../README.md) for the separate
import-to-visible and speech measurements.
