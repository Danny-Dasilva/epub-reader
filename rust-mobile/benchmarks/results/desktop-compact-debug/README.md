# Desktop development build storage

The desktop `dev` and `test` profiles omit debug symbols by default. Full
symbols can be requested with `CARGO_PROFILE_DEV_DEBUG=2` or
`CARGO_PROFILE_TEST_DEBUG=2`. The shared Cargo target was approximately 11 GiB
before cleanup, with 6.3 GiB in `debug`. Rebuildable debug intermediates were
removed while preserving the desktop executable and Android artifacts. After
running the desktop test suite and rebuilding the executable with the new
profiles, `du -sh rust-mobile/target` reported 6.6 GiB, including 2.3 GiB in
`debug`. The executable decreased from approximately 809 MiB to 185 MiB.
These are local filesystem observations, not a controlled clean-build benchmark;
other profiles and artifacts share this target.

The desktop locked offline test suite passed 211 tests with 12 ignored, and the
locked offline desktop build passed. Removing intermediates means future builds
may need to rebuild dependencies. The Android APK was preserved; no device or
audio test was performed for this build-profile change.
