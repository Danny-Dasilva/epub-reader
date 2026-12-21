# Desktop playback-speed probe

This is an offline feasibility probe, not an implementation of playback speed. It uses the host's `libsonic.so.0` (`libsonic0 0.2.0-13build2`, SHA-256 `06b5ca069c3dc8f6d37247d24e0634b29ce175e6200e3c1807f63c78e241a38c`) with 20 ms mono input writes and a single flush at the end. The host is Linux x86-64; timings are not Android measurements.

The [synthetic tone run](synthetic.json) used six tones separated by 80 ms gaps. The [speech-marker run](speech-markers.json) injected short high-frequency markers at model-derived word starts in [this synthesized sentence](source.wav), using [its model timing output](source.json). Across 0.5×, 1×, 1.25×, 1.5× and 2×, first output appeared after 20–40 ms of input; the largest detected marker deviation from uniform rate scaling was 7.5 ms in this one speech sample. Detection uses 2.5 ms hops and searches only near the expected position.

The markers change the signal and may affect Sonic's processing; the model timings are not human-verified word boundaries. This experiment does not prove audible quality, real word alignment, continuous changes of speed, chunk transitions, pause/resume, hardware latency, or packaging and licensing for other platforms. The processing figures include host-side FFI and buffering and are not a device benchmark. A broader unmodified-speech comparison and an explicit source-to-output timing strategy are required before exposing playback speed.

The [unmodified-speech alignment](unmodified.json) and three [additional scored samples](corpus/) compare source and stretched audio using band-constrained spectral dynamic time warping. Across their available model-derived word starts and the same five rates, the largest estimated deviation from uniform scaling was 12.5 ms. The algorithm searches within 350 ms of the expected rate, uses 25 ms windows and 10 ms hops, and can favor the assumed mapping; it is not independent word-boundary ground truth. Tests confirm a diagonal mapping for identical audio and detect a known inserted 200 ms silence. One scored sample contains only five mapped words; two other generated samples have no timings from this capture tool and are included without alignment reports. These omissions do not establish the production reader's timing coverage. The corpus is one synthetic voice, not a listening or acoustic-accuracy test.

The source was synthesized with `context-speak` (SHA-256 `29fbedc1e0139ecf253673d3827556de274241d91efc7bcc4395f0c11a7811ef`), `leokani-aligned.onnx` (`de0646aade03b80a60d0d78a8d948ba03f0d975b17e8fe73331a955fe3d9fdec`), `config.json` (`9457d15f82bb7f183b56ae96c62daa4635d03e7122a11d623f06a7681a387cff`), and the local eSpeak library (`fbf2c8ceb0e954b3c55b5651d003069ee3d3dedae53fddb0bc4c4ac9ee6f6277`). The generated WAV hash is recorded in the speech report.

To rerun from the repository root:

```sh
/usr/bin/python3 rust-mobile/benchmarks/desktop-speed-sonic/probe.py
/usr/bin/python3 rust-mobile/benchmarks/desktop-speed-sonic/speech_probe.py rust-mobile/benchmarks/results/desktop-sonic-probe/source.wav rust-mobile/benchmarks/results/desktop-sonic-probe/source.json
OPENBLAS_NUM_THREADS=1 /usr/bin/python3 rust-mobile/benchmarks/desktop-speed-sonic/unmodified_probe.py rust-mobile/benchmarks/results/desktop-sonic-probe/source.wav rust-mobile/benchmarks/results/desktop-sonic-probe/source.json
```

## Continuous-rate wrapper check

The experimental desktop wrapper now allows a rate change without flushing its
Sonic stream. On the same host library, its ignored integration tests passed
for 1× → 2× → 0.5× synthetic 440 Hz tone, checking the total output duration
and aggregate frequency, plus input validation and behavior after finishing.
The complete desktop suite with `experimental-desktop-stretch` passed 215 tests
with 16 ignored; running the four Sonic library tests explicitly also passed.

In an additional single 440 Hz diagnostic using 20 ms writes at 2× → 0.5× → 1×,
24,000 input frames were supplied at each rate. Drained output totals at the
three setter boundaries were 11,663, 59,623, and 84,317 frames. These totals
reflect buffering and are not independently verified source/output frame
correspondences. The changes may affect earlier buffered input. Neither test
uses real speech or proves accuracy at transition points, audio quality, pause,
cancellation, hardware latency, or packaging. The wrapper remains opt-in and
is not connected to reader playback or its highlighting clock.
