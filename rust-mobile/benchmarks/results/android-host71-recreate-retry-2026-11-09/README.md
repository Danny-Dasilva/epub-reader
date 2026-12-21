# Host-GPU retry: no boot

A fresh private API 35 x86-64 emulator using host-GPU rendering did not connect to its private ADB server or complete boot before the runner's bounded boot loop ended. Its [emulator log](emulator.log) reported that hardware rendering was unavailable; this does not establish the cause of the boot failure. The APK and test fixture were not installed, so this attempt yields no app or lifecycle result. The private emulator, ADB server, display and AVD were cleaned on exit. The real 1.5 GiB preboot allocation succeeded; no postboot allocation was attempted.

The loop's theoretical maximum is 180 iterations each with up to ten seconds for ADB connect, ten seconds for the boot-property read and two seconds sleep: 3,960 seconds plus setup and cleanup. This attempt completed in about six minutes. The preceding [attempt](../android-host71-recreate-2026-11-09/) booted and opened the reader but its emulator exited before recreation.
