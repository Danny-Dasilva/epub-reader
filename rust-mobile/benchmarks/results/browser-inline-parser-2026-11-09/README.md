# Same-browser parser check with inline images

The current app's separately bundled TypeScript parser and the Rust WebAssembly parser read the same [synthetic EPUB](fixture.epub) in one headless Chromium 145 page on a Linux Threadripper 7970X host. After one warm-up per parser, five timed trials alternated order. The measured operation includes construction of the JavaScript book and Rust JSON serialization/parsing, but excludes loading the parser, IndexedDB, layout, display, and input copying. Host load, cache and thermal conditions were not controlled.

| Parser | Median | Range |
| --- | ---: | ---: |
| Current app | 2.0 ms | 1.6–4.1 ms |
| Rust/WASM | 0.2 ms | 0.1–0.3 ms |

Both returned one chapter, four sentences and two image entries; chapter-text and sentence-text hashes match in all trials. This establishes text and count parity only for this tiny 1,788-byte synthetic fixture. It does not establish image-byte, formatting, metadata or full output parity, and it is not a cold-start, large-book, Android or user-visible loading benchmark. See the [other fixtures](../browser-parser-comparison-2026-11-09/) where text hashes did not match, the [raw results](result.json), and the separate [Android image smoke test](../android-inline-image-2026-11-09/).
