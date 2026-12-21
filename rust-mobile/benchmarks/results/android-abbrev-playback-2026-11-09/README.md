# Embedded abbreviation emulator smoke: incomplete

A new disposable Android API 35 x86-64 emulator was created with software
graphics and disabled audio. Its ADB loopback connection remained offline through
bounded 20-second and 40-second waits after startup, so the smoke was stopped.
The APK was not installed and the synthetic EPUB and models were not staged on
the emulator. No playback, warning, highlighting, pronunciation, or performance
result was obtained. The emulator process and dedicated ADB server were stopped;
only the uniquely created AVD was removed. No earlier AVD or backup was touched.
The dedicated ADB server briefly discovered a wireless device via mDNS; no
command targeted that device.

The [fixture](fixture.epub) has SHA-256
`b51ed0cccb970d99cbeb21ff961b4aad526e525ce5df5272e564a04d9596f8f8`
and contains `Use e.g. apples.` and `Use i.e. oranges.` with ordinary following
sentences. The candidate APK SHA-256 remained
`50f083c8cbdd3e2b27b94f15eefdc9d2ecedb5c0ea4edceb0a9c801e393a64d0`.
The local [model seed manifest](model-manifest.sha256) matched after the attempt;
the seed's Leokani files matched the workspace originals. No guest asset hashes
exist because staging never occurred.

A 1.5 GiB real-write reservation initially failed with a quota error despite
reported filesystem space. After removing this task's completed isolated Cargo
target, a 1.5 GiB reservation succeeded before the emulator was started. This
does not establish that quota would have remained sufficient during playback.
