# Parsed-book cache feasibility, 2026-11-08

This is an **in-memory Linux x86-64 host microbenchmark**, not an Android or
end-to-end reader measurement. It rotates operation order and validates the
entire serialized book after each operation; input bytes and allocations are
already in memory. It excludes storage I/O, hashing, cache validation, first
render, model loading, peak memory, and battery impact. The host was shared and
uncontrolled, with only five trials per fixture. It does not justify claiming
an app-level speedup.

| Fixture | EPUB | Parsed JSON | Fast gzip JSON | EPUB parse median | JSON decode median | gzip + JSON decode median |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Small | 2,905 B | 11,119 B | 2,461 B | 0.090 ms | 0.019 ms | 0.037 ms |
| Synthetic large | 26,684 B | 6,176,592 B | 308,509 B | 22.485 ms | 5.692 ms | 10.313 ms |

On the synthetic large book, one-time serialization and compression took
6.08 and 3.50 ms. Its 3,840 repetitive paragraphs compress unusually well in
the original EPUB; the parsed representation duplicates text/metadata and
should not be assumed representative of real books. Compression/cache work
could contend with audio startup and use significant memory on a phone. The
current app therefore continues to store the original EPUB and reparse it;
no persistent parsed cache has been enabled from these host results alone.

`small.json` and `large.json` contain every run. Fixture SHA-256 values are
`95852307fe00567b0ddb1b7cfea0c574490cb0fdb94028ad2b5f6eccdc05a583` and
`840668bef2a14ef54a4a780cf1fe902b9095724db28e8c059442ffaca9740183`;
the benchmark binary hash was `82a1ff2c642bd0f04443d2ded3bb8cbf9fca19a76718247722315a1f405da3e0`.
The `reader-epub/src/lib.rs` hash was
`599336b81e76d182eedf0280ab1291caebdc5eedf452cee553d101c168be9035`;
the worktree was uncommitted and hashes are a post-build snapshot.

Reproduce by generating the large fixture with
`python3 rust-mobile/benchmarks/generate-large-epub.py /tmp/narrator-synthetic-large.epub`,
building `cargo build --release --manifest-path rust-mobile/benchmarks/cache-study/Cargo.toml`,
and running the resulting binary with a fixture path and trial count. A useful
next decision requires representative physical-device measurements including
disk use, corruption/invalidation handling, loading-to-render, and peak memory.
