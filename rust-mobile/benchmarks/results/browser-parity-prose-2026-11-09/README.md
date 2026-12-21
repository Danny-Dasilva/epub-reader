# Matched-text EPUB parser comparison

On 2026-11-09 UTC, a Linux x86-64 AMD Threadripper 7970X workstation ran Chromium 145.0.7632.6 headlessly. One browser page loaded the current app's separately bundled TypeScript parser and the Rust/WebAssembly parser. After a warm-up for each, ten trials alternated parser order using copies of the same [synthetic EPUB](fixture.epub). The measured interval is parser invocation through construction of a JavaScript book, including Rust JSON serialization and parsing. It excludes parser and WASM loading, input copying, storage, layout, display and audio.

| Parser | Median | Range |
| --- | ---: | ---: |
| Current app | 47.7 ms | 39.8–55.6 ms |
| Rust/WASM | 20.65 ms | 19.9–21.4 ms |

The 7,173-byte ZIP contains 12 chapters with 1,440 highly repetitive synthetic paragraphs, including bold text and a non-ASCII word. Both parsers returned 12 chapters, 4,344 sentences, zero images and 302,596 UTF-16 code units of chapter text. All trials had matching hashes for the per-chapter text, sentence text, per-sentence formatting types/ranges, and per-sentence block type, level and boundary flags. Before hashing, Rust UTF-8 formatting offsets are converted to UTF-16 offsets within their sentence; invalid byte boundaries fail the test. Parity hashing runs outside the timed interval and between trials.

These matches cover only those fields on this deliberately constrained, unusually compressible fixture. Metadata, IDs, TOC, raw HTML, sentence chapter offsets, preprocessing, search, displayed layout and images were not compared. They do not establish full output parity or a user-visible speedup; the [broader earlier fixtures](../browser-parser-comparison-2026-11-09/) produced different text. The TypeScript parser was not the production Next.js bundle. Dependency versions were not independently hashed. The Rust WASM build was already present; its source hashes were recorded after the run only and do not prove a hermetic build. Host load and temperature were uncontrolled, browser and OS caches could be warm, and this is not Android performance, memory, battery or quality evidence. Load average immediately before and after was 7.88/14.33/16.38.

The [raw results](result.json) include each observation, browser version, fixture hash, bundled TypeScript parser hash, source hash and WASM hash. [Before](hashes-before.txt) and [after](hashes-after.txt) hashes match for the fixture, benchmark and generator scripts, WASM and glue. The Chromium binary and Rust sources were hashed only after the run. Regenerating the fixture from the checked-in generator produced byte-identical output on this host.

From the repository root, with dependencies and WASM built:

```sh
python3 rust-mobile/benchmarks/generate-parity-prose-epub.py /tmp/parity-prose.epub
BENCH_CHROMIUM_PATH=/path/to/chromium node rust-mobile/benchmarks/compare-browser-parsers.mjs /tmp/parity-prose.epub 10
```
