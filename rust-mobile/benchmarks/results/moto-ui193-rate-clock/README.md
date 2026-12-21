# Rate-aware chapter clock

On 2026-11-11, the default Android app was built with the existing Cargo target and packaged with the offline Gradle cache. APK SHA-256 `7dc0da7f206e02f8cbf00faa9e1795db940f11a9e93c784a5fcbf063fd1482e4`; ZIP and signature verification passed. Five host pace tests cover rate changes, subsecond accumulation, regressing positions, invalid inputs and chapter changes.

The chapter clock now adds presented-frame deltas at the observed playback speed instead of applying the latest speed to the entire sentence. It continues collecting clock history while the details panel is closed without requesting a redraw solely for the hidden clock. Earlier-sentence time remains an estimate; the precise rate-change instant between samples and initial partial-sentence history remain approximate.

After checking that the reader had no active playback service, the APK was installed on the Moto without clearing data or bringing the reader to the foreground. The installed base APK hash matched. The phone was displaying another app, so playback, visual rendering, panel reopening and speed changes were not exercised on device. Acoustic timing and complete app parity remain unverified.
