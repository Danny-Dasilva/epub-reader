# ASCII search-index memory observation

The reader no longer stores a second copy of each ASCII sentence in its search
index. ASCII lowercasing preserves byte offsets, so results can use the index
offsets directly; non-ASCII sentences retain their original text for offset
mapping. The existing ASCII overlap, Unicode expansion and Greek sigma tests
pass. This is not full Unicode case folding.

Three interleaved baseline/candidate process pairs used the same 30,000-sentence
synthetic ASCII corpus and benchmark source on a shared x86-64 Linux host with
Rust 1.97.1. The baseline was reconstructed exactly from the preceding search
source (SHA-256 `e6927b3553e78b6467bed5a3d3a92182ba19f38f5b9937b50978f7d8d61fb80e`).
Both variants used the same dependency lockfile and current EPUB parser. The
RSS increase between the benchmark's before/after index snapshots was 8,232
KiB in each baseline run and 5,904 KiB in each candidate run. All runs reported
0 absent, 1 late and 50 capped common-query matches. The individual raw JSON
files include build and search timings, but the host was shared and neither CPU
load nor allocator conditions were controlled, so the small timing differences
are not evidence of a speedup.

These are process snapshots, not peak memory, and the all-ASCII synthetic corpus
is not representative of every book. Actual Android memory, frame time and
search responsiveness were not measured. Counts alone do not prove identical
match ranges; the existing correctness tests exercise offsets and overlap.

Candidate search source SHA-256:
`9e588cd64514a030ed1eb131adcc7402229ad5aecbfd7d5f02c2eae49e578841`.
Baseline and candidate benchmark binary SHA-256 values were
`f0f58ab5f26d4bc7c1914d1deb653de5f6aed9cb62d2386c283e8d7034e11432`
and `5c6612cdb813cf3b467814b76bf234b54b43a5b9753fb62904ad0d9ec2fa1cb6`.
The common benchmark source is `../../search-bench/src/main.rs`.
