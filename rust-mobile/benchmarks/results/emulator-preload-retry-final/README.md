# Preload retry after cache eviction

When a retained sentence is evicted, the stopped chapter preloader rewinds its
cursor to prepare that sentence again. Previously, if an already-failed
sentence lay after it, the rewind also made that unrelated failure appear in
the waiting range and scheduled it for another attempt. The scheduler now
excludes failed sentences from its ordinary pass and waiting counts until an
explicit retry or replan makes them eligible again.

The host regression reproduced the incorrect waiting range before the fix;
the final 55-test timeline suite passes, including a failed sentence after an
evicted entry, an explicit retry and a separate explicit replan. The saved
[before](host-before.log) and [after](host-after.log) logs include the test
results. The waiting-range/count property check also ran 20,000 operations.

The normal Android APK `9db752a0d16cf22892839483352da7335154762a0efe221cd8f7da2e060deef6`
passed asset and v2 signature checks. On a silent Android 15 x86-64 emulator
with ARM translation, the [live queue and accessible seek check](test-result.txt)
passed and the crash buffer was empty. That emulator test covers normal
preparation and seek; it does not reproduce the eviction/failure interleaving,
audit PCM queue occupancy independently, or establish physical-device audio
quality. The Moto was not connected.
