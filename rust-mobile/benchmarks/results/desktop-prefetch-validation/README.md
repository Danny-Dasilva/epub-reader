# Desktop bounded prefetch validation

The desktop voice pipeline now stages generated audio independently of the output ring. The stage has an 8 MiB audio-and-metadata budget and a 32-item channel; an individual oversized chunk may pass alone. Current inference allocations, resampling, the output ring and platform buffers are additional. The timeline distinguishes complete staged sentences from complete sentences submitted to the output ring.

On the local Linux host, the desktop test suite passed 109 tests (7 integration tests ignored by default). Six real-model voice pipeline checks passed separately, including long chunk ordering and paused playback. A seventh real-model check confirmed that paused output can prepare multiple sentences ahead, presents no audio while paused, and releases the pipeline on cancellation.

The screenshots show a 120-sentence fixture running with Leokani under Xvfb and an ALSA null output. `play-4.png` shows 16 complete sentences prepared ahead, while no complete sentences were queued to the output ring. `after-seek.png` shows playback near sentence 99 after seeking and a newly prepared range. These captures predate the final wording change from “queued ahead” to “fully queued”; the behavior is the same. The accompanying scripts document the local capture procedure and depend on locally installed models and tools.

The null output does not establish audible transition quality, highlight timing accuracy, or mobile performance. The Android device was not connected during this validation.
