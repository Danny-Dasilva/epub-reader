# Deferred-drain ADB transport investigation

On 2026-11-09, one private API 35 x86-64 emulator with ARM64 translation,
SwiftShader and disabled audio ran a diagnostic retry of the earlier
[deferred-drain probe](../android-deferred-drain79-2026-11-09/README.md).
It used the same test-only APK and synthetic fixture, a private ADB server
with transport tracing, and an unfiltered stream of guest log buffers. The
APK, fixture and six staged Phonon/CTC files matched their host hashes. Real
1.5 GiB preboot and 1 GiB postboot allocations succeeded.

The test ended before synthesis. The [benchmark result](attempt1/benchmark.json)
reports an ADB transport closure during the initial capability broadcast.
The [private ADB server trace](attempt1/adb-server-trace.txt) shows the shell
request opening at 16:34:46.893 and both emulator transports terminating with
read failure at 16:34:47.817. The server remained alive, while the
[failure observations](attempt1/failure-observations.txt) recorded the
emulator child process exit code **-11** (SIGSEGV) and both private emulator
transports offline. The emulator's [last output](attempt1/emulator.log)
contains SwiftShader SPIR-V diagnostics, but there is no crash stack or other
evidence establishing why the emulator segfaulted. An earlier capability
broadcast had completed in [guest logcat](attempt1/logcat-all.txt).

These observations explain why the controller lost transport in this run;
they do not establish that the broadcast caused the emulator crash, explain
the failures of earlier attempts, or establish an app defect. The test did
not reach queue closure, alignment publication, drain, or audible playback.
It provides no timing-quality, performance, or physical-device evidence.
No further retry was made without a better-supported change to the test setup.

The diagnostic APK SHA-256 was
`e0e5bacf994e5b228b4b368f84be80e4d5b41907305d34f9bec03c3b01fbeb5a`;
the fixture SHA-256 was
`9c411f09306b4faf09abffe3fdbde3ae049f77200106670f7b292700cca7aa0d`.
The [runner](run-emulator.py) SHA-256 was
`194332c7f6d7e7b2a06c05ddf59c18707f9af9b3c5ba9385de0a815c5598da01`,
and the benchmark controller was
`06eacc2754cb8d75687cf10ecea9545e26bb39ef7aa1e981d5d518d741af313b`.
Model manifests, benchmark JSON, ADB trace, guest logcat, emulator output and
failure observations are retained under `attempt1/`. These hashes do not prove
a hermetic build. The runner terminated and removed only its own private
emulator, ADB server, display and workspace scratch; prior AVDs and model
assets were not modified.
