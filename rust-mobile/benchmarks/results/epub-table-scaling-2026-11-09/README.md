# EPUB table scaling smoke

An uncontrolled x86-64 shared-host run used the release `epub-bench` on the
retained synthetic EPUBs. Each chapter contains a heading and a table with two
short text cells per row. Three consecutive imports per file produced:

| Fixture | Sentences | Import times (ms) | SHA-256 |
| --- | ---: | --- | --- |
| [500 rows](rows-500.epub) | 502 | 1.122, 0.855, 0.631 | `b003403788ac118e9b9e3072d5b834a9725960faccca7530029f6c7b09de4be2` |
| [2,000 rows](rows-2000.epub) | 2,002 | 5.233, 3.497, 2.358 | `85048ad72820be10b2bc9f8f9986e577a8df37ca51db0c136ecf344c8071d5e4` |
| [8,000 rows](rows-8000.epub) | 8,002 | 29.426, 24.718, 19.987 | `b7ccf625323c7ae77b868f4c455a7129cab8b28373806843f882237c1fa851dd` |

The observed 8,000-row time grew faster than the row count in this small
sample. No baseline, controlled host load, physical Android measurements,
memory profile, or real-book distribution was collected; the result warrants
profiling rather than a speedup claim. The `reader-epub/src/lib.rs` SHA-256
at build was `903ee16425a8af2d31a154f739e05aa12c2a82c25e3643d3c03d7897e82a0466`.

From `rust-mobile/`, build with `cargo +1.97.1 build --locked --offline
--release -p reader-epub --bin epub-bench`, then run
`target/release/epub-bench benchmarks/results/epub-table-scaling-2026-11-09/rows-8000.epub 3`.
The EPUBs contain synthetic data and do not represent complete table-layout or
accessibility testing.
