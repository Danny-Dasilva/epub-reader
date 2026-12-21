# Retained alignment inventory

On 2026-11-11, the default Android app built and packaged using the existing Cargo target and offline Gradle cache. APK SHA-256 `20285679548217f9fb0a4343fc324e4c6088d9854778210cdc192a223ad3ef97` passed ZIP and signature checks and matched the APK installed on the inactive, dozing Moto without clearing data. The app was not launched or exercised on the device.

The bounded sentence cache records whether the cached words came from forced alignment. A single inventory scan returns retained and alignment-qualified locations, deduplicating variants and leaving LRU order unchanged. Stopped-preload and playback snapshots expose an aligned-retained count; aligned-retained track segments use the existing word-timed color. The count is a cache inventory, may overlap session totals, and does not guarantee a future cache hit or acoustic accuracy. If multiple retained variants exist, a location qualifies when at least one has aligned words.

Ten cache tests and six timeline-run tests passed, including input and book/voice isolation, deduplication, LRU preservation, eviction, trim and priority. Device verification is still required for fresh and cached voices, stopped preloading, model changes, trimming, track rendering, and frame cost. Experimental feature combinations were not tested.
