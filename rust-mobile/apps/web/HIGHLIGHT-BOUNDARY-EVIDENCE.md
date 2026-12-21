# Delayed sentence highlight callbacks

Queued sentence callbacks sample the Web Audio clock asynchronously. A
delayed callback for an earlier sentence could clear a newer sentence's active
highlight: a deterministic test first painted A, then B, then resumed A's
previously suspended callback and observed a stale clear. The player now
fences callbacks by their presented sentence index, so an older callback cannot
replace or clear a newer sentence's highlight. The service-worker cache was
advanced to v44 for this fix and subsequently to v45 for the frontend update.

The regression test `node apps/web/test-aligned-boundary-race.mjs` failed on
the prior player and passes with the fix. It controls callback ordering and
the simulated audio clock; it does not claim perceptual smoothness or accurate
acoustic timing. Existing speech-control, aligned-playback, Leokani-timing,
sleep, browser highlighting, real-model Leokani reader, and offline shell tests
also passed. The real-model browser test uses a fake output device.
