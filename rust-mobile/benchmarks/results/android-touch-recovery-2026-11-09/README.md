# Emulator touch retry stopped for data recovery

A no-wipe restart of the existing API 35 emulator initially showed the reader
package missing from the package manager. The previously backed-up original
APK was reinstalled to recover package access. Its SHA-256 matched
`5ce0da8b053faa816ff8d85a028609be56bf4976c91fd772fc03236a4d6b6f1d`.

Before installing any diagnostic APK or injecting touch events, a full
`files/` and `shared_prefs/` tar was compared with the prior verified backup.
The same 456 paths were present, but two benchmark EPUB files and two preference
files were zero bytes where the prior backup held data. The cause and time of
truncation are unknown. The pre-recovery tar is preserved locally as
`/tmp/narrator-touch35-backup/data.tar` for investigation; temporary artifacts
may not persist.

Testing stopped. The full prior verified backup was restored, and a freshly
captured full tar matched it byte-for-byte with SHA-256
`1b1225dfdefa81fced012f9818036b660d600864e08a48c60bedf0855484cd9b`.
The restored original APK was pulled and again matched the hash above. The
emulator and isolated display were stopped. No diagnostic APK was installed,
no synthetic fixture was staged, and no touch event was injected during this
retry. The underlying no-wipe restart/package or storage issue remains
unexplained; do not infer touch-guard correctness from this attempt.
