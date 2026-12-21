# Web speech PCM validation

Both the default chapter stream and the experimental sentence-alignment path
now reject a generated PCM chunk containing NaN or infinity before any of that
chunk is copied into Web Audio or supplied to CTC. If an earlier valid chunk
was already scheduled, or buffered for sentence alignment, the existing error
path presents that valid prefix before reporting the failure; it does not
invent word timing for a partial sentence. Playback cancellation can still
stop that drain. This addresses malformed model output and does not establish
speech quality or acoustic timing.

From `rust-mobile/` the following targeted checks passed:

```sh
node --test --test-reporter spec apps/web/test-aligned-playback.mjs apps/web/test-speech-controls.mjs apps/web/test-audio-clock.mjs apps/web/test-sleep.mjs apps/web/test-chapter-gate.mjs
BENCH_CHROMIUM_PATH=/path/to/chromium node apps/web/test-offline.mjs
```

Tests cover NaN and both infinities, invalid first and later chunks, the
oversized-sentence streaming fallback, finite-prefix preservation, output
error timing after the queued prefix drains, and existing clock/sleep/control
behavior. The offline test used a local HTTP server and disposable Chromium
context. The shell cache version changed from v33 to v34 so an installed
client that receives and activates the updated service worker can fetch the
new JavaScript and subsequently reload offline. The test establishes offline
reload with the current shell, not an upgrade from a previously installed v33
worker or behavior while the user is already offline.

The finiteness check scans each nonempty chunk synchronously once on the browser
thread. A 3,000-iteration Node microcheck of 12,000-frame zero-filled chunks
on one shared Linux x86-64 host averaged about 0.012 ms per call after warmup;
this is not a mobile measurement or a bound for larger model chunks. No phone,
real-model playback, audible quality or battery test was performed.
