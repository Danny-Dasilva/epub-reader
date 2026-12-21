# Native browser pitch and clock probe

This is a feasibility experiment, not a production playback backend. From
`rust-mobile`, run `BENCH_CHROMIUM_PATH=/path/to/chrome node benchmarks/results/web-native-pitch/probe.mjs`.
The local Playwright server and browser need loopback access. The script writes
`result.json` and checks pitch and approximate duration, including a live rate
change.

It generates a two-second WAV with a 440 Hz tone followed by 660 Hz, plays it
through an `HTMLAudioElement` and captures its Web Audio output at 24 kHz. In
headless Linux Chromium 145, output retained both frequencies at 0.5×, 1×,
1.5× and 2× and when switching from 1× to 2× during playback. The 2× control
with `preservesPitch = false` measured approximately 870 and 1310 Hz. This
confirms that this browser's media path can preserve the synthetic tones; it
does not establish the quality of speech or behavior on Android and other
browsers.

For a rough clock comparison, the probe locates the tone change in 40 ms
capture windows and compares its Web Audio packet time with the nearest
20 ms observation of `audio.currentTime`. At the source's 1.000 s marker,
the latest run observed positions of 0.990, 1.056, 1.085 and 1.135 source
seconds at 0.5×, 1×, 1.5× and 2× respectively; after the live rate change it
observed 1.106 s. The nearest observations were within 7 ms of the detected
packet times. The 135 ms difference at 2× is in source time, not 135 ms of
wall-clock audio. These are approximate graph-level measurements, affected by
windowing, callback timing and buffering; they are not calibrated audible
latency measurements or a correction table.

The current reader schedules PCM with Web Audio, keeping queued sentences and
word timing on its existing clock; its playback-rate control changes pitch.
Moving to media elements would also require a reliable presentation clock,
seamless queued sentence transitions, cancellation, sleep and background
behavior, and device testing. This probe does not validate those requirements
and does not change the reader.
