# Experimental cached-prefix digital capture

A private Android 35 x86_64 emulator with ARM translation played a synthetic three-sentence Sky fixture. Two sentences were cached when playback started and the third was still being prepared. The [trace](events.log) records adjacent output offsets for the first two sentences; the third cache lookup occurred about 18.6 seconds after first output. The sampled crash buffer was empty.

QEMU captured [mono 24 kHz output](capture.wav). Running `python3 compare.py` aligns local synthesized references against the capture and produces [these results](comparison.json). The best matches for the first and second references meet at the same frame, but the first match has only 0.40 correlation (the second is 0.9996). The third match has 0.50 correlation. Those weak matches and emulator capture timing make the acoustic boundaries inconclusive; the reference offsets alone do not establish smooth or gapless playback. The trace also shows that the third sentence was not ready promptly in this run. This is not a physical-device or listening test, and does not validate word highlighting.

A [200 ms window comparison](window-comparison.json), reproducible with `python3 compare_windows.py`, narrows the mismatch: windows from 0.6 to 1.2 seconds into the first reference agree on its inferred start with correlations of at least 0.9938, and the tested windows of the second agree on a start exactly one first-reference length later. Earlier windows of the first sentence do not agree on an offset and have weaker matches; the third sentence also has unstable early windows before later windows settle. This is evidence of a mismatch in the captured startup portions, not proof of its cause or of an audible defect. QEMU's captured stream did not cover idle time at wall-clock rate in this run, so the separation before the third match is not a reliable elapsed-time gap. More output-route and listening tests are needed before enabling the experiment by default.

The standard APK was restored and verified. The early-cache path remains opt-in.

The [50 ms startup analysis](startup-windows.json), reproducible with
`python3 analyze_startup.py`, compares capture and reference at the starts
established by the stable later windows above. At 200–250 ms, the first and
third captured sentences contain signal energy while fixed-offset correlation
is negative; the second sentence's 250 ms window correlates at about 1.0.
The first sentence's 550 ms window also correlates at about 1.0. Thus the
weak full-sentence matches cannot be explained simply as missing or silent
initial audio. Correlation depends on sample alignment and waveform phase;
this measurement does not identify whether the mismatch came from synthesis,
playback, resampling, or emulator capture, and does not establish audible
quality. A synchronized on-device output/reference capture remains needed.
