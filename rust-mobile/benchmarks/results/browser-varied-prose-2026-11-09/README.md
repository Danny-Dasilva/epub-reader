# Varied-prose EPUB comparison on a desktop host

On 2026-11-09 UTC, Chromium 145.0.7632.6 ran both EPUB paths on an AMD
Threadripper 7970X Linux workstation. The [synthetic fixture](fixture.epub)
contains 12 chapters, 1,920 generated paragraphs and a mix of plain, bold,
italic and accented text. It is 27,563 bytes compressed and 253,162 bytes
uncompressed. This is more varied than the earlier repeated-paragraph fixture,
but it uses a small vocabulary and deliberately simple EPUB structure. It is
not a representative sample of all books. [The generator](generate.py)
reproduced byte-identical output on this host.

For parser-only timing, the separately bundled current-app TypeScript parser
and freshly built Rust/WASM parser ran in one page with copied, identical
in-memory inputs. Each was warmed once, then measured ten times in alternating
order. The timed interval includes Rust JSON serialization and parsing, but
excludes loading parser code, input copying, persistence and display. Every
observation reported 12 chapters, 5,784 sentences, no images and 222,159
UTF-16 chapter-text code units. Across the two paths and all observations,
chapter-text, sentence-text, normalized formatting-range and block-flag hashes
matched. Other fields, including metadata, table of contents, raw HTML, search
and displayed layout, were not compared.

| Parser-only | Median | Range |
| --- | ---: | ---: |
| Current app parser | 53.3 ms | 42.2–57.4 ms |
| Rust/WASM parser | 18.8 ms | 18.5–21.6 ms |

The [raw parser observations](result.json) include fixture, bundle and WASM
hashes. The TypeScript parser is a separate bundle, not a measurement of the
production Next.js interface. Matching these fields for this fixture does not
establish full EPUB parity or a general speedup.

Five subsequent fresh-browser imports alternated the order of the existing
production web snapshot and the Rust/WASM prototype. Both displayed the same
first sentence, “The northern shore.” The interval starts at file selection
and ends when the first sentence is visible, including the file-input transfer.

| Import boundary | Current app, median (range) | Rust/WASM prototype, median (range) |
| --- | ---: | ---: |
| First visible sentence | 264.8 ms (242.6–356.5) | 105.7 ms (96.4–108.5) |
| Book visible in library selector after save | Not separately measured | 107.2 ms (98.1–110.8) |

The current app saves a compressed parsed book before reader navigation and
initializes additional reader functionality. The prototype may render before
save completes and stores the original EPUB; it also lacks feature parity.
These are different operations, so the timing does not establish an
equivalent-work speedup. Neither experiment measures Android, physical screen
presentation, memory, battery, speech quality, or acoustic timing. Host CPU
and thermal state were uncontrolled; OS and browser caches may have been
warm. Load average before and after the import sequence was 53.22/41.37/33.09
and 47.85/41.28/33.40 respectively. Five trials are not a performance
distribution. The individual JSON records and [trial order](order.txt) are
retained here.

## Build provenance

The Rust crates and workspace files were copied to an isolated source snapshot.
The copied crates matched the workspace before and after the build; the copied
Cargo manifest and lockfile matched after the run. An offline release build
used Rust 1.97.1, the installed `wasm32-unknown-unknown` target and
`wasm-bindgen` 0.2.129. The [source manifest](source-snapshot.sha256) was
recorded after the build and verified afterward. The generated [WASM and
glue](fresh-pkg/) were served from a separate temporary web copy, leaving the
workspace's existing package untouched. Registry dependencies and the
toolchain were not independently hashed, so this is not a hermetic build.
The selected benchmark inputs, prototype files, generated package and build
ID have identical hashes [before](fresh-hashes-before.txt) and
[after](fresh-hashes-after.txt) the import sequence; these manifests were
captured after the parser-only run. The original app snapshot's `src`
matched the workspace before and after the imports, excluding `.tldr`; its
build predates the run, and installed dependencies and symlinked public assets
were not independently pinned. Therefore the source-at-build state and its
identity with a deployed build are not proven. The browser binary was hashed
only after the runs: `481fea1516a1f2b76454664272f12cd9dd1f20117b21e1f1498e08bc7f872c00`.

An earlier run used the pre-existing WASM artifact. Its
[parser output](parser-previous-wasm.json) and [import output](previous-wasm/)
are retained for transparency but are not the values in the tables above.
An initial sandboxed Chromium launch failed before measurement because a local
crash-handler socket was denied; the recorded trials ran outside that sandbox.

To reproduce the parser measurement after building a compatible WASM package:

```sh
BENCH_WEB_ROOT=/path/to/isolated/web BENCH_CHROMIUM_PATH=/path/to/chromium \
  node rust-mobile/benchmarks/compare-browser-parsers.mjs \
  rust-mobile/benchmarks/results/browser-varied-prose-2026-11-09/fixture.epub 10
```

For the import comparison, serve a source-verified current-app production
snapshot on loopback port 3477 and the isolated web copy on port 3478. Run
`run-imports.sh` with a new empty output directory, the fixture path and
`BENCH_CHROMIUM_PATH` set. The script records fresh processes and trial order;
verify the served artifacts independently before comparing results.
