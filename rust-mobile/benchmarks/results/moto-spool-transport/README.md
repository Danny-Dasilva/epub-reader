# Moto spooled PCM transport check

On 2026-11-11, a standalone ARM64 Rust test harness was compiled from the
spooled-prefetch and PCM-transport sources, using the existing UI135 Android
dependency snapshot. It was copied to a previously unused `/data/local/tmp`
path on the connected Moto G 5G 2025, and its SHA-256 was checked on the device
before execution: `829a688b5ba7ca1102ba5da028d2cdcb23d848cb9fcd1d5b82da705d08102e0f`.
The phone reported Android 17, API 37, `aarch64` and a 4,096-byte page size.

Run with `TMPDIR=/data/local/tmp`, the harness reported **67 passed, 0 failed**
in 0.17 seconds. The suite includes an 80-sentence synthetic queue through the
real PCM channel, bit-exact delivery, bounded spool storage, corruption and
memory fallback, and cancellation with blocked output. The harness used its own
unlinked temporary files. Its single staged executable was removed afterward;
the app and its data were not changed by this check.

An additional explicitly ignored synthetic probe used a separately compiled,
unoptimized test executable (SHA-256
`756ee12f4f58098bbd074d8148a5d23daf769978aa8453f4babb750c258adae2`). It
queued 40 generated arrays of 120,000 samples each (19,200,000 bytes total),
then read and checked them through the PCM transport. One run reported 307 ms
to construct and queue the arrays and 908 ms to read, copy and check them; it
passed and the staged executable was removed. These figures include test-code
work and can be affected by kernel caching, device state and scheduling. They
are not flash-throughput, synthesis, real-time playback or comparative app
performance measurements.

The second executable was subsequently copied to a new, explicitly named file
in the installed debug app's private cache and run using `run-as` with
`TMPDIR=cache`. Its checksum matched the host copy. The normal suite reported
67 passed and one intentionally ignored; the ignored 19.2 MB probe was then run
separately and passed, reporting 305 ms to construct and queue and 926 ms to
read, copy and check. This checks spool file creation, unlinking and I/O under
the app UID in its private cache. The one test executable created there was
removed afterward. The run-as process is not the app process, and the timings
have the same limitations as the shell-directory probe above.

The phone was locked. None of these checks launched the app or tested playback,
highlighting, audio quality, 16 KiB pages, sustained storage, memory or battery.
They did not exercise the Java/JNI bridge or app lifecycle.
