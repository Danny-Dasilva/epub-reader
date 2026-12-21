# Chapter-preparation waiting-range scan

`ChapterPreload::waiting_ranges` now merges its three already-sorted sets directly instead of allocating a temporary `BTreeSet` on each inventory snapshot. The resulting ranges and priorities are unchanged. Twenty scheduler tests passed; the randomized test checked exact sentence membership across 20,000 transitions, including replans, failures and eviction.

The [reproducible host benchmark](run-ab.py) compiles the previous tree-union implementation and the current implementation from the same source. On this x86-64 host, 100 synthetic scans after a trim yielded these median times:

| Scenario | Sentences | Before | After |
| --- | ---: | ---: | ---: |
| All failed | 1,000 | 7.65 µs | 2.80 µs |
| All failed | 10,000 | 75.82 µs | 27.77 µs |
| All failed | 50,000 | 383.73 µs | 139.63 µs |
| Mixed retained, failed and waiting | 1,000 | 7.42 µs | 6.08 µs |
| Mixed retained, failed and waiting | 10,000 | 71.34 µs | 32.72 µs |
| Mixed retained, failed and waiting | 50,000 | 506.89 µs | 289.94 µs |

See [before](before.txt) and [after](after.txt) for p95 values. These are sequential, uncontrolled host measurements of one function and synthetic large inventories. They do not measure phone latency, allocation counts, UI frame time, real-world prevalence, or audio quality. The output range vector still scales with the number of separated waiting ranges.

The normal Android release and debug-signed APK passed staged-asset and v2-signature checks (SHA-256 `226a39efe42a08824d7e9008a69cf062cfea80b63a21763b618a6bcc9ab31266`). A [silent emulator regression](../emulator-preload-waiting-merge/README.md) checked live preparation, queue status and seek. The Moto was not connected; the shared Rust target remained 4.4 GiB.
