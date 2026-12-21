# Sentence-to-row lookup: host microbenchmark

On 2026-11-08 the actual Android row planner processed a generated, highly
repetitive one-chapter EPUB with 1,000 paragraphs, 3,002 sentences and 1,001
visible rows. The program parsed and built rows before timing, then compared
the prior repeated sentence-offset/row scans with a one-time lookup table.
It checks the full vector of row indices for exact equality before and during
five trials, alternating execution order. The fixture, layout source and
binary hashes are in `hashes.txt`; all times are in `runs.json`.

The full sequence of repeated scans took 2.73–2.74 ms on the shared Linux
x86-64 Threadripper host; precomputing the full map took 0.0069–0.0079 ms.
The new reader then indexes this table for each sentence. This excludes EPUB
parsing, row construction, scrolling, GPU work, audio and storage; the fixture
is synthetic and the host was uncontrolled. These numbers do not establish an
Android end-to-end speedup or smoothness. Images, hidden duplicate headings and
empty text are separately checked against the prior lookup in the Android
layout regression tests.

```sh
python3 rust-mobile/benchmarks/generate-large-epub.py /tmp/row-long.epub --chapters 1 --paragraphs 1000
cargo +1.97.1 build --release --offline --manifest-path rust-mobile/benchmarks/cache-study/Cargo.toml --bin row-map
rust-mobile/benchmarks/cache-study/target/release/row-map /tmp/row-long.epub
```
