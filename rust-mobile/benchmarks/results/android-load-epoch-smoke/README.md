# Android load epoch smoke

APK SHA-256: `77d9831df07c9682e22eabe7cfcab5ae9d3cce0ee5cf982eeb1fe08108f99747`.
The companion normal debug APK `app-debug-load-epoch.apk` was
`6928de321ea3c4913ab0505b45601aa29ccb2a33f6c7fd1fb3178719e8d79463`.
Both development APKs passed signature and packaged-asset checks; only the
instrumented benchmark APK was used in these emulator checks.

On Android 15 x86_64 emulator-5580 with arm64 translation, the Leokani and Phonon benchmark runs completed. Phonon emitted four structurally valid alignment ranges for “The bright lighthouse shines.” The library button returned from the reader to the existing synthetic book listing (library.png). Installation preserved app data.

A synthetic 24-chapter, 24,000-paragraph in-flight load probe was attempted twice; neither attempt observed an import_start event, so no Library tap was made during that load and these runs do not validate the stale-load UI race. The separate deterministic load-epoch host tests exercise stale completion invalidation.

This emulator has audio disabled. These functional checks do not establish audible audio quality, semantic word timing accuracy, real-device performance, or smoothness.
