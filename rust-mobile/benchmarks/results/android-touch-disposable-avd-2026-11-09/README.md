# Disposable emulator touch attempt

A separate, uniquely named Android 15 x86-64 AVD was created entirely under
`/tmp/narrator-touch35-fresh/avd`; it did not reuse the previous test AVD or
its app data. The fixture-only diagnostic APK built and passed asset checks,
with SHA-256 `5206d15adb239e80846b66f70fe43cc3d774b330bfb7e7d9aa6ab737aa1e6144`.
It adds an artificial reader scroll on raw touch start for one exact synthetic
fixture; it is not evidence of actual automatic-follow behavior.

The disposable emulator initially reported boot complete but then went offline
before APK installation. Its log included a host rendering warning and repeated
libunwind diagnostics; the cause of disconnection was not established. A
software-renderer retry exited without diagnostic output. Temporary-storage
quota was also exhausted around this time, but its role in the disconnect is
unknown. No APK was installed, fixture staged, or touch event sent, so there is
no guard result.

The disposable emulator and its virtual display were stopped, and only its
new AVD data directory was removed. The earlier emulator and its recovery
backups were not accessed. Diagnostic logs and APK remain in temporary storage
and may not persist.
