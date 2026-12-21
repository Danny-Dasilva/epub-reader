# Image-row lookup, host microbenchmark

On 2026-11-08, a shared Linux x86-64 Threadripper 7970X host compared the
previous nested image lookup with stable sorted lookup on one synthetic
chapter: 5,000 sentences and 2,500 image references, including some beyond the
last sentence. Before measuring, the program checks that both produce the same
complete ordered image IDs. Five trials alternate method order. `runs.csv`
records each time in nanoseconds.

The nested lookup took 5.27–5.61 ms and sorted lookup 0.025–0.035 ms in this
isolated run. This measures lookup only, using already allocated in-memory
data. It excludes sorting fixture generation, EPUB parsing, actual row text
assembly, image decoding, GPU rendering, storage and audio. It uses an extreme
synthetic image count and an uncontrolled shared host, so it does not establish
an Android app or EPUB loading speedup. The Android layout regression test
separately checks mixed image order and preserved text offsets.

Source SHA-256 `948cd9e42f63813752de0c06524753d0a4423249632ab44ad09e1f98a1543117`;
Android layout source `6a0e3ecb2903936ed42362fac4cf665eea6f7a653c8d38adfb7531e4c4235f28`;
binary `1d273ee182b051e27afd95ad7a7a9e625ad0605949266c4c2f95691398ad5b3c`.

```sh
rustc +1.97.1 --edition 2024 -O rust-mobile/benchmarks/row-image-lookup.rs -o /tmp/row-image-lookup
/tmp/row-image-lookup
```
