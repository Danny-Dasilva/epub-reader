# File-read lock contention: host study

On 2026-11-08 a shared Linux x86-64 Threadripper 7970X host compared the
previous index-lock scope (held during a file read) with opening under the lock
and releasing it before reading. The standalone harness uses one actual 32 MiB
temporary file and an independent mutex to isolate the lock-scope effect; it
does not call the library or parse an EPUB. A reader opens the file while
holding the mutex and synchronizes with a second thread, which measures the
time to acquire that same mutex. In the `held` case, the reader retains the
mutex throughout `read_to_end`; in `released` it drops the mutex before the
read. Five trials alternate order. Raw nanoseconds are in `runs.csv`.

The held case took 17.86–20.13 ms to acquire the mutex; the released case
took 40–160 ns in this synchronized run. These intentionally force a
contention scenario and use a warm host file cache, a synthetic 32 MiB file,
and an uncontrolled shared host. They do not measure progress serialization,
fsync, EPUB parsing, application UI, peak memory, or Android performance.
The library unit test independently checks that a real progress save can
complete while an opened book reader is still pending.

Harness source SHA-256 `1cceacf6c0477c382b7b27f57810240ef7a63871b3ddadecbc5fbe1c2bd5c0ed`;
library source before formatting `db7b2991edeac5c05c91935aa3027232cc7f97bfd107f7a8c0104edb8f833a38`;
binary `61dc34edee2aa3d353cdc2bcbe8ef3d25bcceb7736a58040746afa20d7153ff5`.

```sh
rustc +1.97.1 --edition 2024 -O rust-mobile/benchmarks/library-read-contention.rs -o /tmp/library-read-contention
/tmp/library-read-contention
```
