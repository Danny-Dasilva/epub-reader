# Desktop queued-output stall handling

If a CPAL output stops consuming queued frames without reporting an error, the
previous desktop producer could block on a full PCM ring indefinitely; even a
shorter fully queued sentence could leave the drain loop waiting indefinitely.
The producer now publishes partially queued frame counts. A monitor times out
after two uninterrupted minutes of unpaused pending audio without content
callback progress and reports an output error. It resets for callback progress,
an empty queue, and pause/resume transitions. It does not time model loading or
slow inference while no audio is queued. A prolonged route interruption can end
playback; the monitor cannot preempt a platform or inference call that blocks.

The normal desktop test suite passed on Linux: 39 passed, 3 ignored. Focused
synthetic tests fill a real PCM ring without a consumer, exercise the pending
output monitor with simulated elapsed time, resume consumption, and check that
long pauses and pause/resume transitions reset the timeout. They do not inject a
real failed CPAL driver. A separate ignored Phonon native-output functional test
passed with an explicit private ALSA `type null` sink. The sink discards sound;
this is not evidence for audible output, physical hardware, Bluetooth routes,
timing accuracy, or power use.

Commands from `rust-mobile/apps/desktop`:

```sh
PKG_CONFIG_PATH=/tmp/narrator-pkgconfig LIBRARY_PATH=/tmp/narrator-desktop-link \
  cargo +1.97.1 test --locked --offline
ALSA_CONFIG_PATH=/tmp/narrator-null58.conf NARRATOR_DESKTOP_NULL_SMOKE=1 \
NARRATOR_PHONON_MODEL=/absolute/path/to/phonon-31m-en \
PKG_CONFIG_PATH=/tmp/narrator-pkgconfig LIBRARY_PATH=/tmp/narrator-desktop-link \
  cargo +1.97.1 test --locked --offline \
  audio::tests::phonon_runs_through_native_output_on_explicit_test_device -- --ignored --exact
```

The private null configuration contained `pcm.!default { type null }`. Desktop
`audio.rs` and `main.rs` SHA-256 values after testing were respectively
`36a7101651e02cd9d0e43da7a02b98b9a6bb8ce7a6a79f20f290227cd814f662` and
`e0168e25b82c33a018661ba0d53e2b71036a5782cb0f0b0c02e4758452730af9`.
The model was the same pinned local Phonon Q8 asset used in prior reports.
