# First Binder85 attempt: incomplete retained evidence

The test runner reported success and wrote [result.txt](result.txt), but its final log dump overwrote the earlier Binder death marker after 383 guest voice-data hashes were collected. The saved log alone does not independently establish the reported in-flight death interleaving. The private emulator was cleaned up.

A separate [retry](../android-binder85-inflight-retry-2026-11-09/README.md) saves the death marker immediately before collecting voice-data hashes.
